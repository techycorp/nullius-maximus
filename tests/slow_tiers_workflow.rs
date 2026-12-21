//! `.github/workflows/slow-tiers.yml` (ADR 0008, fast local gate; AGENTS.md,
//! "CI and the gate's suites"): what the fast gate leaves out, on
//! GitHub-hosted runners, weekly and by hand, never on a push, a pull
//! request or the merge queue, so it blocks nothing. Each suite's slow
//! recipe runs on x86_64 Linux, slow-ruby once more on macOS for the
//! arm64-darwin gem (the one macOS job), and the real tier on Linux without
//! the Python claim that needs SSH to GitHub. Its setup is ci.yml's check
//! job's, line for line but the scope conditions and the cargo cache's
//! `save-if`, so it restores the gate's caches and never saves a cargo
//! cache of its own. Read as text, line by line.

mod common;
mod workflow;

use std::path::Path;
use std::process::Command;

use workflow::{block, children, field, include, lines, steps};

fn text() -> String {
    workflow::read("slow-tiers.yml")
}

/// The check job's condition on its share of the scope.
const SCOPED: &str = "needs.scope.outputs[matrix.share] != ''";

/// A step's lines without the scope condition: an `if:` that is only that
/// condition goes, one that ends in `&& ` and it keeps the rest.
fn bare(step: &[&str]) -> Vec<String> {
    step.iter()
        .filter_map(|l| {
            let Some((indent, cond)) = l.split_once("if: ") else {
                return Some((*l).to_owned());
            };
            if !indent.trim().is_empty() {
                return Some((*l).to_owned());
            }
            if cond == SCOPED {
                return None;
            }
            match cond.strip_suffix(&format!(" && {SCOPED}")) {
                Some(rest) => Some(format!("{indent}if: {rest}")),
                None => Some((*l).to_owned()),
            }
        })
        .collect()
}

fn is_cargo_cache(s: &[&str]) -> bool {
    field(s, "uses").is_some_and(|u| u.starts_with("Swatinem/rust-cache@"))
}

/// The job's steps up to and including its rust-cache step, without the
/// check job's `Scope` step, the scope condition and any `save-if` line.
fn setup(job: &[&str]) -> Vec<Vec<String>> {
    let all: Vec<Vec<&str>> = steps(job)
        .into_iter()
        .filter(|s| field(s, "name") != Some("Scope"))
        .collect();
    let end = all
        .iter()
        .position(|s| is_cargo_cache(s))
        .expect("a rust-cache step");
    all[..=end]
        .iter()
        .map(|s| {
            bare(s)
                .into_iter()
                .filter(|l| !l.trim_start().starts_with("save-if: "))
                .collect()
        })
        .collect()
}

/// Weekly (Sunday 03:23 UTC, off the hour) and by hand; nothing else.
#[test]
fn it_runs_weekly_and_by_hand_only() {
    let text = text();
    let ls = lines(&text);
    assert_eq!(children(&ls, "on", 0), ["schedule", "workflow_dispatch"]);
    let on = block(&ls, "on", 0);
    assert_eq!(
        block(&on, "schedule", 2),
        ["  schedule:", "    - cron: '23 3 * * 0'"]
    );
    assert_eq!(block(&on, "workflow_dispatch", 2), ["  workflow_dispatch:"]);
    // Comments aside, which say why.
    let code = ls.join("\n");
    for word in ["push", "pull_request", "merge_group"] {
        assert!(!code.contains(word), "the workflow names {word}");
    }
}

#[test]
fn it_reads_the_repo_and_nothing_more() {
    let text = text();
    let ls = lines(&text);
    assert_eq!(children(&ls, "permissions", 0), ["contents"]);
    assert!(ls.contains(&"  contents: read"), "{ls:?}");
    for word in [
        "secrets.",
        "write",
        "self-hosted",
        "CHECKS_RUNNER",
        "token",
        "continue-on-error",
        "shell:",
        "defaults:",
    ] {
        assert!(!ls.join("\n").contains(word), "the workflow names {word}");
    }
    workflow::assert_pinned(&text);
}

/// Each job's runners, from its matrix: `(os, suite)`, the suite empty for
/// the real job.
fn runners(job: &[&str], keys: &[&str]) -> Vec<(String, String)> {
    include(job)
        .iter()
        .map(|item| {
            let got: Vec<&str> = item.iter().map(|(k, _)| *k).collect();
            assert_eq!(got, keys, "{item:?}");
            let suite = item
                .iter()
                .find(|(k, _)| *k == "suite")
                .map_or("", |(_, v)| v);
            (item[0].1.to_owned(), suite.to_owned())
        })
        .collect()
}

/// Each suite's slow recipe on x86_64 Linux, one job each; slow-ruby once
/// on macOS, the only macOS job, for the arm64-darwin gem; the real tier on
/// Linux.
#[test]
fn each_job_runs_its_recipe() {
    let text = text();
    let ls = lines(&text);
    assert_eq!(children(&ls, "jobs", 0), ["slow", "real"]);
    let slow = block(&ls, "slow", 2);
    let pairs = |v: &[(&str, &str)]| -> Vec<(String, String)> {
        v.iter()
            .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
            .collect()
    };
    assert_eq!(
        runners(&slow, &["os", "mise_sha256", "suite"]),
        pairs(&[
            ("ubuntu-24.04", "rust"),
            ("ubuntu-24.04", "node"),
            ("ubuntu-24.04", "python"),
            ("ubuntu-24.04", "ruby"),
            ("macos-latest", "ruby"),
        ])
    );
    assert!(
        slow.contains(&"    name: slow (${{ matrix.suite }}, ${{ matrix.os }})"),
        "{slow:?}"
    );
    assert!(
        block(&slow, "strategy", 4).contains(&"      fail-fast: false"),
        "{slow:?}"
    );
    assert_eq!(
        steps(&slow).last().unwrap(),
        &[
            "      - name: Slow tier",
            "        run: just slow-${{ matrix.suite }}"
        ]
    );
    let real = block(&ls, "real", 2);
    assert_eq!(
        runners(&real, &["os", "mise_sha256"]),
        pairs(&[("ubuntu-24.04", "")])
    );
    let all = steps(&real);
    assert_eq!(
        all[all.len() - 2..],
        [
            vec![
                "      - name: Build for the real tier",
                "        run: just real-deps"
            ],
            vec![
                "      - name: Real tier",
                "        run: just real tests/claims/test_github.py"
            ],
        ]
    );
    for job in [&slow, &real] {
        assert!(job.contains(&"    runs-on: ${{ matrix.os }}"), "{job:?}");
        assert_eq!(children(job, "strategy", 4).len(), 2, "{job:?}");
        assert_eq!(
            children(&block(job, "strategy", 4), "matrix", 6),
            ["include"]
        );
    }
}

/// One macOS job in the whole workflow: macOS minutes cost ten times
/// Linux's, and only the arm64-darwin gem needs a Mac.
#[test]
fn it_has_one_macos_job() {
    let text = text();
    let ls = lines(&text);
    let mut macos = 0;
    for job in ["slow", "real"] {
        let job = block(&ls, job, 2);
        macos += include(&job)
            .iter()
            .filter(|item| item.iter().any(|(k, v)| *k == "os" && v.contains("macos")))
            .count();
        let runs_on = job
            .iter()
            .find_map(|l| l.strip_prefix("    runs-on: "))
            .expect("runs-on");
        assert_eq!(runs_on, "${{ matrix.os }}");
    }
    assert_eq!(macos, 1);
}

/// Every step up to the cargo cache is ci.yml's check job's, but the scope
/// conditions, with the same mise binary sum per runner: the same keys, so
/// both caches restore. The cargo cache never saves here.
#[test]
fn its_setup_is_the_check_jobs_and_saves_no_cargo_cache() {
    let ci = workflow::read("ci.yml");
    let ci_ls = lines(&ci);
    let check = block(&ci_ls, "check", 2);
    let want = setup(&check);
    assert!(want.len() >= 7, "{want:?}");
    let mut sums: Vec<(&str, &str)> = include(&check)
        .iter()
        .map(|item| (item[0].1, item[1].1))
        .collect();
    sums.dedup();
    let text = text();
    let ls = lines(&text);
    for name in ["slow", "real"] {
        let job = block(&ls, name, 2);
        assert_eq!(setup(&job), want, "{name}");
        let cache = steps(&job).into_iter().find(|s| is_cargo_cache(s)).unwrap();
        assert_eq!(field(&cache, "save-if"), Some("false"), "{name}");
        for item in include(&job) {
            let sum = sums
                .iter()
                .find(|(os, _)| *os == item[0].1)
                .unwrap_or_else(|| panic!("{name}: no {} in ci.yml", item[0].1));
            assert_eq!(item[1], ("mise_sha256", sum.1), "{name}");
        }
        // The only conditions: the macOS rustup and the mise data guard.
        for s in steps(&job) {
            let cond = field(&s, "if");
            match field(&s, "name") {
                Some("rustup (macOS)") => assert_eq!(cond, Some("runner.os == 'macOS'")),
                Some("Drop a failed run's mise data") => {
                    assert_eq!(cond, Some("failure() || cancelled()"))
                }
                _ => assert_eq!(cond, None, "{name}: {s:?}"),
            }
        }
    }
}

/// The Python claims the real job runs are `just real`'s but the install
/// route's (SSH to GitHub with the user's key, which a runner hasn't): a new
/// claim file fails here until it is placed. `just real <claims>` hands
/// them to `py-real`, which runs exactly them; with none, all of
/// tests/claims.
#[test]
fn the_real_job_runs_every_python_claim_but_the_ssh_one() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("bindings/python/tests/claims");
    let mut files: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.starts_with("test_") && n.ends_with(".py"))
        .collect();
    files.sort();
    assert_eq!(files, ["test_claim_uv_git_ssh.py", "test_github.py"]);
    let dry = |args: &[&str]| -> String {
        let o = common::output_within(
            Command::new("just")
                .arg("--justfile")
                .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("justfile"))
                .arg("--dry-run")
                .args(args),
        );
        assert!(o.status.success(), "{args:?}: {o:?}");
        String::from_utf8_lossy(&o.stderr).into_owned()
    };
    let real = dry(&["real", "tests/claims/test_github.py"]);
    assert!(
        real.lines()
            .any(|l| l.trim() == "just py-real tests/claims/test_github.py"),
        "{real}"
    );
    let all = dry(&["real"]);
    assert!(
        all.lines().any(|l| l.trim() == "just py-real tests/claims"),
        "{all}"
    );
    let py = dry(&["py-real", "tests/claims/test_github.py"]);
    assert!(
        py.lines().any(|l| l.trim()
            == "mise exec -- uv run --no-sync nmax-real-guard -- tests/claims/test_github.py -p no:randomly -rA"),
        "{py}"
    );
}
