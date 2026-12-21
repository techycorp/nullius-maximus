//! The gate times its steps (`scripts/gate-steps.sh`): each step the gate
//! runs, and each sub-step a recipe times, prints `gate-time: <name> <N> s`
//! when it ends; the gate then prints a summary of every step, a recipe's
//! sub-steps indented under it, and the total. A failing step prints its time
//! and the summary up to it, and the gate exits with its code; a gate the memo
//! skips shows each step as skipped. Times vary, so the tests hold their
//! format, not their values.
//!
//! Each test runs the real `gate` recipe in a throwaway repo
//! (`--working-directory`, so the memo is that repo's), with a stand-in `just`
//! first on PATH for the recipes the gate runs: it times sub-steps through
//! the real `scripts/gate-steps.sh`, as the justfile's suite recipes do, and
//! fails the recipe named in `STUB_FAIL` with the code in `STUB_CODE`.

mod common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// The `just` on the test's own PATH.
fn real_just() -> PathBuf {
    std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|d| d.join("just"))
        .find(|p| p.is_file())
        .expect("just on PATH")
}

fn git(repo: &Path, args: &[&str]) -> String {
    let o = common::output_within(
        Command::new("git")
            .args(args)
            .current_dir(repo)
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@example.invalid")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@example.invalid")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .env_remove("GIT_COMMON_DIR"),
    );
    assert!(o.status.success(), "git {args:?}: {o:?}");
    String::from_utf8(o.stdout).unwrap().trim().to_owned()
}

/// A temp dir holding `repo/` (one commit) and `bin/just`, the stand-in:
/// `gate-always` times two sub-steps, `fmt` and `lint`; `rb-check` one,
/// `rspec`; `gate-repo-tests` none. Each run appends the recipe to `calls`.
fn fixture(test: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("gate-times-{test}"));
    let _ = std::fs::remove_dir_all(&d);
    let repo = d.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "fixture"]);
    std::fs::write(repo.join("a.txt"), "a\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-q", "-m", "test: fixture"]);
    common::write_exec(
        &d.join("bin/just"),
        &format!(
            r#"#!/usr/bin/env bash
set -euo pipefail
echo "$1" >>'{calls}'
source '{lib}' "$1"
fail() {{ [[ ${{STUB_FAIL:-}} == "$1" ]] && return "$STUB_CODE"; return 0; }}
case $1 in
gate-always)
    gate_step fmt true
    gate_step lint true
    ;;
gate-repo-tests)
    fail gate-repo-tests || exit
    ;;
rb-check)
    gate_step rspec fail rb-check/rspec
    ;;
esac
gate_steps_summary
"#,
            calls = d.join("calls").display(),
            lib = root().join("scripts/gate-steps.sh").display(),
        ),
    );
    d
}

/// `just gate ruby` in `d`'s repo: the plan is gate-always, gate-repo-tests,
/// rb-check. `fail` names the stand-in's recipe or sub-step to fail and its
/// code.
fn gate(d: &Path, fail: Option<(&str, i32)>, force: bool) -> Output {
    let path = std::env::join_paths(
        std::iter::once(d.join("bin"))
            .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
    )
    .unwrap();
    let mut cmd = Command::new(real_just());
    cmd.arg("--justfile")
        .arg(root().join("justfile"))
        .arg("--working-directory")
        .arg(d.join("repo"))
        .args(["gate", "ruby"])
        .env("PATH", path)
        .env_remove("NMAX_GATE_TIMES")
        .env_remove("NMAX_GATE_DRY_RUN")
        .env_remove("NMAX_GATE_FORCE")
        .env_remove("STUB_FAIL")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_COMMON_DIR");
    if force {
        cmd.env("NMAX_GATE_FORCE", "1");
    }
    if let Some((step, code)) = fail {
        cmd.env("STUB_FAIL", step)
            .env("STUB_CODE", code.to_string());
    }
    common::output_within(&mut cmd)
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// Whether some line of `err` is `gate-time: <name> <N> s<rest>`, N a
/// whole number of seconds.
fn has_time_line(err: &str, name: &str, rest: &str) -> bool {
    err.lines().any(|l| {
        l.strip_prefix(&format!("gate-time: {name} "))
            .and_then(|l| l.strip_suffix(&format!(" s{rest}")))
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    })
}

/// The summary's rows after its `gate-time: summary` line, each as its time
/// (`N s` turned into `<n> s`, or `skipped`) and the rest of the row.
fn summary(err: &str) -> Vec<(String, String)> {
    let lines: Vec<&str> = err.lines().collect();
    let Some(at) = lines.iter().position(|l| *l == "gate-time: summary") else {
        return Vec::new();
    };
    lines[at + 1..]
        .iter()
        .filter_map(|l| l.strip_prefix("gate-time: "))
        .map(|row| {
            assert!(row.len() > 11 && &row[9..11] == "  ", "row {row:?}");
            let time = row[..9].trim_start();
            let time = match time.strip_suffix(" s") {
                Some(n) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => {
                    "<n> s".to_owned()
                }
                _ => time.to_owned(),
            };
            (time, row[11..].to_owned())
        })
        .collect()
}

fn rows(want: &[(&str, &str)]) -> Vec<(String, String)> {
    want.iter()
        .map(|(t, r)| ((*t).to_owned(), (*r).to_owned()))
        .collect()
}

fn calls(d: &Path) -> String {
    std::fs::read_to_string(d.join("calls")).unwrap_or_default()
}

/// Each suite recipe with several commands times them as its sub-steps:
/// it sources the timer under its own name and ends with the summary, which
/// prints only when the recipe runs alone.
#[test]
fn the_suite_recipes_time_their_sub_steps() {
    for recipe in [
        "gate-always",
        "gate-node-rust",
        "gate-python-rust",
        "gate-rust",
        "ts-check",
        "py-check",
        "rb-check",
        "slow-rust",
        "slow-node",
        "slow-python",
        "slow-ruby",
    ] {
        let o = common::output_within(
            Command::new("just")
                .arg("--justfile")
                .arg(root().join("justfile"))
                .args(["--show", recipe]),
        );
        assert!(o.status.success(), "just --show {recipe}: {o:?}");
        let text = String::from_utf8(o.stdout).unwrap();
        let lines: Vec<&str> = text.lines().map(str::trim).collect();
        assert!(
            lines.iter().any(|l| l.starts_with("source ")
                && l.ends_with(&format!("/scripts/gate-steps.sh\" {recipe}"))),
            "{recipe} doesn't source the timer under its name:\n{text}"
        );
        assert!(
            lines.iter().filter(|l| l.starts_with("gate_step ")).count() >= 2,
            "{recipe} times fewer than two sub-steps:\n{text}"
        );
        assert_eq!(
            lines.iter().rfind(|l| !l.is_empty()),
            Some(&"gate_steps_summary"),
            "{recipe}:\n{text}"
        );
    }
}

#[test]
fn each_step_prints_its_time_and_the_summary_lists_every_step_and_the_total() {
    let d = fixture("pass");
    let o = gate(&d, None, true);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    let e = err(&o);
    for name in [
        "gate-always/fmt",
        "gate-always/lint",
        "gate-always",
        "gate-repo-tests",
        "rb-check/rspec",
        "rb-check",
    ] {
        assert!(has_time_line(&e, name, ""), "no time line for {name}:\n{e}");
    }
    assert_eq!(
        summary(&e),
        rows(&[
            ("<n> s", "gate-always"),
            ("<n> s", "  gate-always/fmt"),
            ("<n> s", "  gate-always/lint"),
            ("<n> s", "gate-repo-tests"),
            ("<n> s", "rb-check"),
            ("<n> s", "  rb-check/rspec"),
            ("<n> s", "total"),
        ]),
        "{e}"
    );
}

#[test]
fn a_failing_step_prints_its_time_and_the_summary_and_keeps_its_exit_code() {
    // A recipe failing, and a recipe's sub-step failing two processes down.
    let d = fixture("fail-recipe");
    let o = gate(&d, Some(("gate-repo-tests", 7)), true);
    let e = err(&o);
    assert_eq!(o.status.code(), Some(7), "{e}");
    assert!(
        has_time_line(&e, "gate-repo-tests", ", failed (exit 7)"),
        "{e}"
    );
    assert_eq!(
        summary(&e),
        rows(&[
            ("<n> s", "gate-always"),
            ("<n> s", "  gate-always/fmt"),
            ("<n> s", "  gate-always/lint"),
            ("<n> s", "gate-repo-tests  FAILED (exit 7)"),
            ("<n> s", "total"),
        ]),
        "{e}"
    );
    assert_eq!(calls(&d), "gate-always\ngate-repo-tests\n", "{e}");

    let d = fixture("fail-sub-step");
    let o = gate(&d, Some(("rb-check/rspec", 5)), true);
    let e = err(&o);
    assert_eq!(o.status.code(), Some(5), "{e}");
    assert!(
        has_time_line(&e, "rb-check/rspec", ", failed (exit 5)"),
        "{e}"
    );
    assert!(has_time_line(&e, "rb-check", ", failed (exit 5)"), "{e}");
    assert_eq!(
        summary(&e),
        rows(&[
            ("<n> s", "gate-always"),
            ("<n> s", "  gate-always/fmt"),
            ("<n> s", "  gate-always/lint"),
            ("<n> s", "gate-repo-tests"),
            ("<n> s", "rb-check  FAILED (exit 5)"),
            ("<n> s", "  rb-check/rspec  FAILED (exit 5)"),
            ("<n> s", "total"),
        ]),
        "{e}"
    );
}

#[test]
fn a_gate_the_memo_skips_shows_each_step_as_skipped() {
    let d = fixture("memo");
    let repo = d.join("repo");
    let common_dir = git(
        &repo,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    );
    let tree = git(&repo, &["rev-parse", "HEAD^{tree}"]);
    std::fs::write(
        Path::new(&common_dir).join("nmax-gate-green"),
        format!("gate always ruby {tree}\n"),
    )
    .unwrap();
    let o = gate(&d, None, false);
    let e = err(&o);
    assert_eq!(o.status.code(), Some(0), "{e}");
    assert_eq!(calls(&d), "", "{e}");
    for name in ["gate-always", "gate-repo-tests", "rb-check"] {
        assert!(
            e.lines()
                .any(|l| l == format!("gate-time: {name} skipped (gate memo)")),
            "{e}"
        );
    }
    assert_eq!(
        summary(&e),
        rows(&[
            ("skipped", "gate-always"),
            ("skipped", "gate-repo-tests"),
            ("skipped", "rb-check"),
            ("<n> s", "total"),
        ]),
        "{e}"
    );
}
