//! scripts/release/release-trigger: whether a pull request's changed paths
//! run the release dry run, by release.yml's `on.pull_request.paths`
//! (docs/decisions/0005-release-dry-run-on-release-inputs.md). The matcher
//! takes only the pattern forms GitHub's docs quote (scripts/release/trigger.ts);
//! the last matching pattern decides.

mod common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::{output_within, text};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn trigger(workflow: &Path, paths: &[&str]) -> Output {
    output_within(
        Command::new(root().join("scripts/release/release-trigger"))
            .arg("--workflow")
            .arg(workflow)
            .arg("--paths")
            .args(paths),
    )
}

/// A workflow whose pull_request paths filter is `patterns`, in a temp dir.
fn workflow(patterns: &[&str]) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("release.yml");
    let list: String = patterns
        .iter()
        .map(|p| format!("      - \"{p}\"\n"))
        .collect();
    std::fs::write(
        &file,
        format!("on:\n  workflow_dispatch:\n  pull_request:\n    paths:\n{list}jobs:\n  a:\n    runs-on: ubuntu-24.04\n"),
    )
    .unwrap();
    (dir, file)
}

/// Every row whose verdict isn't the one expected, as `paths: got, want`.
fn mismatches(file: &Path, rows: &[(&[&str], &str)]) -> Vec<String> {
    rows.iter()
        .filter_map(|(paths, want)| {
            let out = trigger(file, paths);
            let got = String::from_utf8_lossy(&out.stdout).trim().to_string();
            (!out.status.success() || got != *want)
                .then(|| format!("{paths:?}: got {:?}, want {want}", text(&out)))
        })
        .collect()
}

const FIXTURE: &[&str] = &[
    "**",
    "!**.md",
    "CHANGELOG.md",
    "!docs/**",
    "!scripts/gate-scope",
    "!tests/**",
    "tests/keep.txt",
];

/// Each form, from GitHub's "Patterns to match file paths": `**` matches
/// any path, slashes and dot paths included; `!**.md` drops every `.md`
/// file; `!docs/**` everything under docs/; `!<path>` that one path, not
/// a path ending in it; a later pattern overrides an earlier one, either
/// way; a change set runs when any path in it is kept, and an empty one
/// doesn't.
#[test]
fn the_last_matching_pattern_decides_each_path() {
    let (_dir, file) = workflow(FIXTURE);
    let rows: &[(&[&str], &str)] = &[
        (&["src/lib.rs"], "run"),
        (&["all/the/files.txt"], "run"),
        (&[".github/workflows/release.yml"], "run"),
        (&["README.md"], "skip"),
        (&["bindings/node/README.md"], "skip"),
        (&["CHANGELOG.md"], "run"),
        (&["bindings/CHANGELOG.md"], "skip"),
        (&["docs/a/b.txt"], "skip"),
        (&["docsx/a.txt"], "run"),
        (&["scripts/gate-scope"], "skip"),
        (&["scripts/release/gate-scope"], "run"),
        (&["scripts/new-thing"], "run"),
        (&["tests/x.rs"], "skip"),
        (&["tests/keep.txt"], "run"),
        (&["docs/a.md", "scripts/gate-scope"], "skip"),
        (&["docs/a.md", "src/lib.rs"], "run"),
        (&[], "skip"),
    ];
    let bad = mismatches(&file, rows);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A pattern outside the quoted forms is refused, so the matcher can't
/// read it differently from GitHub: `*` anywhere but `**`, `?`, `[...]`,
/// `**/` and a positive directory pattern.
#[test]
fn a_pattern_outside_the_quoted_forms_is_refused() {
    for pattern in [
        "src/*.rs",
        "!scripts/*",
        "**/README.md",
        "!**/*.md",
        "a?b",
        "!x[ab]",
        "docs/**",
        "!src/**/x",
    ] {
        let (_dir, file) = workflow(&["**", pattern]);
        let out = trigger(&file, &["src/lib.rs"]);
        assert_eq!(out.status.code(), Some(2), "{pattern}: {}", text(&out));
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains(&format!("{pattern:?}")),
            "{pattern}: {stderr}"
        );
    }
}
