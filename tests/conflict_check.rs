//! `scripts/conflict-check`, run by `just check`: refuses a tracked text file
//! that holds a merge-conflict marker line (`<<<<<<< `, `||||||| `, a bare
//! `=======`, `>>>>>>> `), naming each `<file>:<line>`.

use std::path::Path;
use std::process::{Command, Output};

fn script() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/conflict-check")
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

/// A git repo holding `files`, each tracked.
fn repo(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .args(args)
            .current_dir(dir.path())
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {}", text(&out));
    };
    git(&["init", "-q"]);
    for (name, body) in files {
        std::fs::write(dir.path().join(name), body).unwrap();
        git(&["add", name]);
    }
    dir
}

fn check(dir: &Path) -> Output {
    Command::new(script()).current_dir(dir).output().unwrap()
}

#[test]
fn a_tracked_file_without_markers_passes() {
    let dir = repo(&[(
        "notes.md",
        "a\n================\n<<<< not seven\n==== x\n",
    )]);
    let out = check(dir.path());
    assert!(out.status.success(), "{}", text(&out));
}

#[test]
fn each_conflict_marker_line_is_refused_by_file_and_line() {
    let dir = repo(&[
        ("AGENTS.md", "ok\n>>>>>>> parent of bd06f82\n"),
        ("a.rs", "<<<<<<< HEAD\nx\n||||||| base\n=======\ny\n"),
    ]);
    let out = check(dir.path());
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    let stderr = String::from_utf8_lossy(&out.stderr);
    for at in ["AGENTS.md:2", "a.rs:1", "a.rs:3", "a.rs:4"] {
        assert!(stderr.contains(at), "stderr doesn't name {at}:\n{stderr}");
    }
}

#[test]
fn an_untracked_file_is_not_read() {
    let dir = repo(&[("kept.md", "fine\n")]);
    std::fs::write(dir.path().join("scratch.md"), "<<<<<<< HEAD\n").unwrap();
    let out = check(dir.path());
    assert!(out.status.success(), "{}", text(&out));
}
