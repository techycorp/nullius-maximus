//! The justfile's gate recipes choose what to run: `just gate <suites>` runs
//! the always-run checks and the named suites' recipes, `just check` runs
//! exactly the suites `scripts/gate-scope` returns, and `just check-all` runs
//! every suite. AGENTS.md, "CI and the gate's suites". Each test runs the
//! recipes with `NMAX_GATE_DRY_RUN=1`, which prints the plan (`gate: just
//! <recipe>` per recipe, in order) and runs none of it; `NMAX_GATE_SCOPE`
//! puts a stand-in of our own in place of `scripts/gate-scope`.

mod common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn just(args: &[&str], scope: Option<&Path>) -> Output {
    let mut cmd = Command::new("just");
    cmd.arg("--justfile")
        .arg(root().join("justfile"))
        .args(args)
        .current_dir(root())
        .env("NMAX_GATE_DRY_RUN", "1")
        .env_remove("NMAX_GATE_SCOPE");
    if let Some(s) = scope {
        cmd.env("NMAX_GATE_SCOPE", s);
    }
    common::output_within(&mut cmd)
}

/// The recipes the dry run says it would run, in order.
fn plan(o: &Output) -> Vec<String> {
    assert!(o.status.success(), "{o:?}");
    String::from_utf8_lossy(&o.stderr)
        .lines()
        .filter_map(|l| l.strip_prefix("gate: just "))
        .map(str::to_owned)
        .collect()
}

const ALWAYS: [&str; 2] = ["gate-always", "gate-repo-tests"];

#[test]
fn gate_runs_the_always_run_checks_and_each_named_suite() {
    let cases: [(&[&str], &[&str]); 9] = [
        (&[], &ALWAYS),
        // gate-scope's `always`: the always-run checks and no suite.
        (&["always"], &ALWAYS),
        (
            &["always", "ruby"],
            &["gate-always", "gate-repo-tests", "rb-check"],
        ),
        (&["ruby"], &["gate-always", "gate-repo-tests", "rb-check"]),
        (
            &["node"],
            &[
                "gate-always",
                "gate-repo-tests",
                "gate-node-rust",
                "ts-check",
            ],
        ),
        (
            &["python"],
            &[
                "gate-always",
                "gate-repo-tests",
                "gate-python-rust",
                "py-check",
            ],
        ),
        // The rust suite's workspace-wide clippy and tests cover the root
        // crate's tests and the node and python crates.
        (&["rust"], &["gate-always", "gate-rust"]),
        (
            &["ruby", "python"],
            &[
                "gate-always",
                "gate-repo-tests",
                "gate-python-rust",
                "py-check",
                "rb-check",
            ],
        ),
        (
            &["ruby", "node", "rust", "python"],
            &[
                "gate-always",
                "gate-rust",
                "ts-check",
                "py-check",
                "rb-check",
            ],
        ),
    ];
    for (suites, want) in cases {
        let mut args = vec!["gate"];
        args.extend_from_slice(suites);
        assert_eq!(plan(&just(&args, None)), want, "gate {suites:?}");
    }
}

#[test]
fn gate_refuses_an_unknown_suite() {
    let o = just(&["gate", "ruby", "go"], None);
    assert!(!o.status.success(), "{o:?}");
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("gate: unknown suite go"), "{err}");
    assert!(plan_lines(&o).is_empty(), "{err}");
}

fn plan_lines(o: &Output) -> Vec<String> {
    String::from_utf8_lossy(&o.stderr)
        .lines()
        .filter(|l| l.starts_with("gate: just "))
        .map(str::to_owned)
        .collect()
}

#[test]
fn check_all_runs_every_suite() {
    assert_eq!(
        plan(&just(&["check-all"], None)),
        [
            "gate-always",
            "gate-rust",
            "ts-check",
            "py-check",
            "rb-check"
        ]
    );
}

/// `just --show <recipe>`'s lines, trimmed.
fn shown(recipe: &str) -> Vec<String> {
    let o = common::output_within(
        Command::new("just")
            .arg("--justfile")
            .arg(root().join("justfile"))
            .args(["--show", recipe]),
    );
    assert!(o.status.success(), "just --show {recipe}: {o:?}");
    String::from_utf8(o.stdout)
        .unwrap()
        .lines()
        .map(|l| l.trim().to_owned())
        .collect()
}

/// The commands of the slow tier (ADR 0008, fast local gate):
/// the macros' compile-fail cases, the Linux targets' check, the vitest
/// suite under Bun, every Python test (the `child` modules included) under
/// the coverage gate, the other Rubies, and the gem builds.
const SLOW: [&str; 6] = [
    "just negative",
    "just linux-targets",
    "vitest.bun.config.ts",
    "pytest --cov",
    "scripts/other_rubies.rb",
    "scripts/build-gem.rb",
];

/// The fast gate: no recipe `just gate` plans runs a slow-tier command.
#[test]
fn the_gate_runs_no_slow_step() {
    for recipe in [
        "gate-always",
        "gate-repo-tests",
        "gate-node-rust",
        "gate-python-rust",
        "gate-rust",
        "ts-check",
        "py-check",
        "rb-check",
    ] {
        for line in shown(recipe) {
            for slow in SLOW {
                assert!(!line.contains(slow), "{recipe} runs {slow}: {line}");
            }
        }
    }
}

/// Each suite's slow recipe times its steps (`gate_step <name> ...`), in
/// this order, the cheap setup it needs on a fresh checkout included; the
/// arm64-darwin gem only on macOS.
#[test]
fn each_slow_recipe_runs_its_suites_slow_steps() {
    for (recipe, want) in [
        ("slow-rust", &["negative", "linux-targets"][..]),
        ("slow-node", &["install", "addon", "vitest-bun"][..]),
        ("slow-python", &["py-venv", "maturin", "pytest-cov"][..]),
        (
            "slow-ruby",
            &["other-rubies", "gem-fallback", "gem-darwin"][..],
        ),
    ] {
        let lines = shown(recipe);
        let steps: Vec<&str> = lines
            .iter()
            .filter_map(|l| l.split_once("gate_step ").map(|(_, rest)| rest))
            .map(|rest| rest.split(' ').next().unwrap())
            .collect();
        assert_eq!(steps, want, "{recipe}:\n{}", lines.join("\n"));
    }
    let ruby = shown("slow-ruby");
    let darwin = ruby
        .iter()
        .position(|l| l.contains("gate_step gem-darwin "))
        .unwrap();
    assert_eq!(
        ruby[darwin - 1],
        "if [ \"$(uname -s)\" = Darwin ]; then",
        "{ruby:?}"
    );
    // Every slow command is in exactly one slow recipe.
    for slow in SLOW {
        let n = ["slow-rust", "slow-node", "slow-python", "slow-ruby"]
            .iter()
            .filter(|r| shown(r).iter().any(|l| l.contains(slow)))
            .count();
        assert_eq!(n, 1, "{slow}");
    }
}

/// `just slow` runs the four suites' slow recipes, each timed, and prints
/// one summary.
#[test]
fn slow_runs_every_suites_slow_recipe() {
    let lines = shown("slow");
    let steps: Vec<&String> = lines
        .iter()
        .filter(|l| l.starts_with("gate_step "))
        .collect();
    assert_eq!(
        steps,
        [
            "gate_step slow-rust just slow-rust",
            "gate_step slow-node just slow-node",
            "gate_step slow-python just slow-python",
            "gate_step slow-ruby just slow-ruby",
        ]
    );
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("source ") && l.ends_with("/scripts/gate-steps.sh\"")),
        "{lines:?}"
    );
    assert_eq!(
        lines.iter().rfind(|l| !l.is_empty()).map(String::as_str),
        Some("gate_steps_summary")
    );
}

/// A stand-in `scripts/gate-scope` that records its arguments in `calls`
/// and prints `out`, or fails when `out` is None.
fn scope_stub(test: &str, out: Option<&str>) -> (PathBuf, PathBuf) {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("gate-suites-{test}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let calls = d.join("calls");
    let script = d.join("gate-scope");
    let body = match out {
        Some(s) => format!("echo {s}"),
        None => "echo 'stub: no base' >&2; exit 1".to_owned(),
    };
    common::write_exec(
        &script,
        &format!(
            "#!/usr/bin/env bash\necho \"args:$*\" >>'{}'\n{body}\n",
            calls.display()
        ),
    );
    (script, calls)
}

#[test]
fn check_runs_exactly_the_suites_the_mapping_returns() {
    let (script, calls) = scope_stub("python-ruby", Some("python ruby"));
    assert_eq!(
        plan(&just(&["check"], Some(&script))),
        [
            "gate-always",
            "gate-repo-tests",
            "gate-python-rust",
            "py-check",
            "rb-check"
        ]
    );
    // Called once, with no arguments: its default base, origin/master.
    assert_eq!(std::fs::read_to_string(&calls).unwrap(), "args:\n");

    let (script, _) = scope_stub("node", Some("node"));
    assert_eq!(
        plan(&just(&["check"], Some(&script))),
        [
            "gate-always",
            "gate-repo-tests",
            "gate-node-rust",
            "ts-check"
        ]
    );
}

/// A stand-in left set in a shell would replace the real scoping; `check`
/// says so whenever it is set, and not otherwise.
#[test]
fn check_warns_when_the_mapping_is_replaced() {
    let (script, _) = scope_stub("warn", Some("ruby"));
    let o = just(&["check"], Some(&script));
    assert!(o.status.success(), "{o:?}");
    let err = String::from_utf8_lossy(&o.stderr);
    let warning = format!(
        "gate: WARNING: NMAX_GATE_SCOPE={} replaces scripts/gate-scope",
        script.display()
    );
    let lines: Vec<&str> = err.lines().collect();
    let at: Vec<usize> = (0..lines.len()).filter(|&i| lines[i] == warning).collect();
    // Once before the run and once at its end, after the last plan line.
    assert_eq!(at.len(), 2, "{err}");
    let last_plan = lines
        .iter()
        .rposition(|l| l.starts_with("gate: just "))
        .expect("a plan");
    assert!(at[0] < last_plan && at[1] > last_plan, "{err}");
    let o = just(&["check"], None);
    assert!(!plan(&o).is_empty(), "{o:?}");
    assert!(
        !String::from_utf8_lossy(&o.stderr).contains("NMAX_GATE_SCOPE"),
        "{o:?}"
    );
}

/// On a failing run too, which is when the output is long: the warning
/// repeats after the failure, whether the mapping or the gate failed.
#[test]
fn check_repeats_the_warning_when_it_fails() {
    for (test, out, failure) in [
        ("warn-scope-fails", None, "stub: no base"),
        (
            "warn-gate-fails",
            Some("nonsuite"),
            "error: recipe `gate` failed",
        ),
    ] {
        let (script, _) = scope_stub(test, out);
        let o = just(&["check"], Some(&script));
        assert!(!o.status.success(), "{test}: {o:?}");
        let err = String::from_utf8_lossy(&o.stderr);
        let warning = format!(
            "gate: WARNING: NMAX_GATE_SCOPE={} replaces scripts/gate-scope",
            script.display()
        );
        let lines: Vec<&str> = err.lines().collect();
        let at: Vec<usize> = (0..lines.len()).filter(|&i| lines[i] == warning).collect();
        assert_eq!(at.len(), 2, "{test}: {err}");
        let failed = lines
            .iter()
            .position(|l| l.starts_with(failure))
            .unwrap_or_else(|| panic!("{test}: no {failure:?} in {err}"));
        assert!(at[0] < failed && at[1] > failed, "{test}: {err}");
    }
}

#[test]
fn check_with_no_suite_runs_only_the_always_run_checks() {
    let (script, calls) = scope_stub("none", Some(""));
    assert_eq!(plan(&just(&["check"], Some(&script))), ALWAYS);
    assert_eq!(std::fs::read_to_string(&calls).unwrap(), "args:\n");
}

#[test]
fn check_with_always_runs_only_the_always_run_checks() {
    let (script, _) = scope_stub("always", Some("always"));
    assert_eq!(plan(&just(&["check"], Some(&script))), ALWAYS);
}

#[test]
fn check_fails_and_runs_nothing_when_the_mapping_fails() {
    let (script, calls) = scope_stub("fails", None);
    let o = just(&["check"], Some(&script));
    assert!(!o.status.success(), "{o:?}");
    assert_eq!(std::fs::read_to_string(&calls).unwrap(), "args:\n");
    assert!(plan_lines(&o).is_empty(), "{o:?}");
}
