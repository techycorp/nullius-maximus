//! `.github/workflows/slow-tiers.yml` (ADR 0008, fast local gate; AGENTS.md,
//! "CI and the gate's suites"): what the fast gate leaves out, on
//! GitHub-hosted runners, weekly and by hand, never on a push, a pull
//! request or the merge queue, so it blocks nothing. Each suite's slow
//! recipe runs on x86_64 Linux, and the real tier on Linux without the
//! Python claim that needs SSH to GitHub. The one macOS job runs the whole
//! gate, which ci.yml runs on Linux only, and slow-ruby for the arm64-darwin
//! gem. The Linux jobs' setup is ci.yml's
//! check job's, line for line but the scope conditions and the cargo cache's
//! `save-if`, so it restores the gate's caches and never saves a cargo
//! cache of its own. The Lean model's two recipes run on Linux with nothing
//! but just and Lean's own release tarball, checked by sha256, at
//! `spec/lean/lean-toolchain`'s version. Read as text, line by line.

mod common;
mod workflow;

use std::path::Path;
use std::process::Command;

use workflow::{block, children, field, include, lines, steps};

fn text() -> String {
    workflow::read("slow-tiers.yml")
}

/// The check job's condition on the scope.
const SCOPED: &str = "needs.scope.outputs.suites != ''";

/// A step's lines without the scope condition.
fn bare(step: &[&str]) -> Vec<String> {
    step.iter()
        .filter(|l| l.trim_start().strip_prefix("if: ") != Some(SCOPED))
        .map(|l| (*l).to_owned())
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

/// Each job's runners, from its matrix: `(os, <the second key's value>)`,
/// the second empty for the real job, which has none.
fn runners(job: &[&str], keys: &[&str]) -> Vec<(String, String)> {
    include(job)
        .iter()
        .map(|item| {
            let got: Vec<&str> = item.iter().map(|(k, _)| *k).collect();
            assert_eq!(got, keys, "{item:?}");
            let second = item.get(1).map_or("", |(_, v)| v);
            (item[0].1.to_owned(), second.to_owned())
        })
        .collect()
}

/// What `just --dry-run <args>` prints: the recipe's commands.
fn dry(args: &[&str]) -> String {
    let o = common::output_within(
        Command::new("just")
            .arg("--justfile")
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("justfile"))
            .arg("--dry-run")
            .args(args),
    );
    assert!(o.status.success(), "{args:?}: {o:?}");
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// Each suite's slow recipe on x86_64 Linux, one job each; the real tier on
/// Linux; the Lean model's two recipes on Linux, one job each.
#[test]
fn each_job_runs_its_recipe() {
    let text = text();
    let ls = lines(&text);
    assert_eq!(children(&ls, "jobs", 0), ["slow", "macos", "real", "lean"]);
    let slow = block(&ls, "slow", 2);
    let pairs = |v: &[(&str, &str)]| -> Vec<(String, String)> {
        v.iter()
            .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
            .collect()
    };
    assert_eq!(
        runners(&slow, &["os", "suite"]),
        pairs(&[
            ("ubuntu-24.04", "rust"),
            ("ubuntu-24.04", "node"),
            ("ubuntu-24.04", "python"),
            ("ubuntu-24.04", "ruby"),
        ])
    );
    assert!(
        slow.contains(&"    name: slow (${{ matrix.suite }}, ${{ matrix.os }})"),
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
    assert_eq!(runners(&real, &["os"]), pairs(&[("ubuntu-24.04", "")]));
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
    let lean = block(&ls, "lean", 2);
    assert_eq!(
        runners(&lean, &["os", "recipe"]),
        pairs(&[("ubuntu-24.04", "spec"), ("ubuntu-24.04", "mutants")])
    );
    assert!(
        lean.contains(&"    name: lean (${{ matrix.recipe }})"),
        "{lean:?}"
    );
    assert_eq!(
        steps(&lean).last().unwrap(),
        &[
            "      - name: Lean model",
            "        run: just ${{ matrix.recipe }}"
        ]
    );
    for (recipe, script) in [
        ("spec", "scripts/spec-check"),
        ("mutants", "scripts/spec-mutants"),
    ] {
        assert_eq!(dry(&[recipe]).trim(), script);
    }
    for job in [&slow, &real, &lean] {
        assert!(job.contains(&"    runs-on: ${{ matrix.os }}"), "{job:?}");
        assert!(job.contains(&"    timeout-minutes: 60"), "{job:?}");
        assert!(
            block(job, "strategy", 4).contains(&"      fail-fast: false"),
            "{job:?}"
        );
        assert_eq!(children(job, "strategy", 4).len(), 2, "{job:?}");
        assert_eq!(
            children(&block(job, "strategy", 4), "matrix", 6),
            ["include"]
        );
    }
}

/// The one macOS job: the whole gate, every suite whatever changed (ci.yml
/// runs it on Linux only), then slow-ruby, for the arm64-darwin gem. Its
/// setup is the slow job's, but for rustup's own installer, Ruby 3.1.7's
/// compiler flag, and no cargo cache: cache-warm.yml warms none for macOS.
#[test]
fn the_macos_job_runs_the_whole_gate_and_the_darwin_gem() {
    let text = text();
    let ls = lines(&text);
    assert_eq!(text.matches("runs-on: macos").count(), 1);
    let job = block(&ls, "macos", 2);
    assert!(job.contains(&"    runs-on: macos-latest"), "{job:?}");
    assert!(job.contains(&"    timeout-minutes: 60"), "{job:?}");
    assert!(!job.iter().any(|l| l.starts_with("    if:")), "{job:?}");
    let all = steps(&job);
    assert_eq!(
        all[all.len() - 2..],
        [
            vec!["      - name: Gate", "        run: just check-all"],
            vec!["      - name: Slow tier", "        run: just slow-ruby"],
        ]
    );
    assert_eq!(
        dry(&["check-all"]).trim(),
        "just gate rust node python ruby"
    );
    let mut want = setup(&block(&ls, "slow", 2));
    want.pop().expect("the cargo cache");
    let mut got: Vec<Vec<String>> = all[..all.len() - 2]
        .iter()
        .map(|s| s.iter().map(|l| (*l).to_owned()).collect())
        .collect();
    let rustup = got.remove(1);
    assert_eq!(rustup[0], "      - name: rustup");
    for step in &mut got {
        step.retain(|l| {
            l != "          CFLAGS=-Wno-default-const-init-field-unsafe mise install ruby@3.1.7"
        });
    }
    assert_eq!(got, want);
}

/// The Lean job is the checkout, just, Lean and the recipe: no Rust, mise,
/// Rubies or cache. Lean is its own release tarball, its sha256 checked
/// before it is unpacked, at the version `spec/lean/lean-toolchain` pins, so
/// bumping either alone fails here (a bump that leaves the old sum fails the
/// job's own check).
#[test]
fn the_lean_job_installs_the_pinned_lean_and_nothing_else() {
    let text = text();
    let ls = lines(&text);
    let jobs = children(&ls, "jobs", 0);
    assert!(jobs.iter().any(|j| j == "lean"), "no lean job: {jobs:?}");
    let lean = block(&ls, "lean", 2);
    let slow = block(&ls, "slow", 2);
    let (all, slow) = (steps(&lean), steps(&slow));
    assert_eq!(all.len(), 4, "{all:?}");
    for (step, action) in [
        (&all[0], "actions/checkout@"),
        (&all[1], "extractions/setup-just@"),
    ] {
        assert!(
            field(step, "uses").is_some_and(|u| u.starts_with(action)),
            "{step:?}"
        );
        assert!(slow.contains(step), "not the slow job's: {step:?}");
    }
    let install = &all[2];
    let version = field(install, "LEAN_VERSION").expect("a Lean version");
    let toolchain = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("spec/lean/lean-toolchain"),
    )
    .unwrap();
    assert_eq!(
        format!("leanprover/lean4:v{version}"),
        toolchain.trim_end(),
        "the workflow's Lean isn't spec/lean/lean-toolchain's"
    );
    let sum = field(install, "LEAN_SHA256").expect("a Lean sha256");
    assert!(
        sum.len() == 64 && sum.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')),
        "{sum}"
    );
    let env = format!("          LEAN_VERSION: {version}");
    let sha = format!("          LEAN_SHA256: {sum}");
    assert_eq!(
        install,
        &[
            "      - name: Lean",
            "        env:",
            env.as_str(),
            sha.as_str(),
            "        run: |",
            r#"          tarball="$RUNNER_TEMP/lean.tar.zst""#,
            r#"          curl --proto '=https' --tlsv1.2 -fsSL -o "$tarball" \"#,
            r#"            "https://github.com/leanprover/lean4/releases/download/v$LEAN_VERSION/lean-$LEAN_VERSION-linux.tar.zst""#,
            r#"          echo "$LEAN_SHA256  $tarball" | sha256sum -c -"#,
            r#"          mkdir "$RUNNER_TEMP/lean""#,
            r#"          tar --zstd -xf "$tarball" -C "$RUNNER_TEMP/lean" --strip-components=1"#,
            r#"          rm "$tarball""#,
            r#"          echo "$RUNNER_TEMP/lean/bin" >> "$GITHUB_PATH""#,
            r#"          "$RUNNER_TEMP/lean/bin/lean" --version"#,
        ]
    );
    for step in &all {
        assert_eq!(field(step, "if"), None, "{step:?}");
    }
}

/// Every step up to the cargo cache is ci.yml's check job's, but the scope
/// conditions, the setup-mise action included: the same keys, so both
/// caches restore. The cargo cache never saves here.
#[test]
fn its_setup_is_the_check_jobs_and_saves_no_cargo_cache() {
    let ci = workflow::read("ci.yml");
    let ci_ls = lines(&ci);
    let check = block(&ci_ls, "check", 2);
    let want = setup(&check);
    assert!(want.len() >= 7, "{want:?}");
    let text = text();
    let ls = lines(&text);
    for name in ["slow", "real"] {
        let job = block(&ls, name, 2);
        assert_eq!(setup(&job), want, "{name}");
        let cache = steps(&job).into_iter().find(|s| is_cargo_cache(s)).unwrap();
        assert_eq!(field(&cache, "save-if"), Some("false"), "{name}");
        // The only condition: the mise data guard.
        for s in steps(&job) {
            let cond = field(&s, "if");
            match field(&s, "name") {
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
