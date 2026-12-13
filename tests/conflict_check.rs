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

/// `cmd` with no git config passed through the environment. The user's
/// files still apply; the script's repo guard makes the one setting known
/// to change its outcome (grep.fallbackToNoIndex, outside a repo) harmless.
fn isolated(mut cmd: Command) -> Command {
    cmd.env_remove("GIT_CONFIG_COUNT")
        .env_remove("GIT_CONFIG_PARAMETERS");
    cmd
}

/// A git repo holding `files`, each tracked.
fn repo(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let git = |args: &[&str]| {
        let out = isolated(Command::new("git"))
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
    isolated(Command::new(script()))
        .current_dir(dir)
        .output()
        .unwrap()
}

#[test]
fn a_tracked_file_without_markers_passes() {
    let dir = repo(&[("notes.md", "a\n================\n<<<< not seven\n==== x\n")]);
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
    // Control: the same file, once tracked, is refused.
    let add = isolated(Command::new("git"))
        .args(["add", "scratch.md"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(add.status.success(), "{}", text(&add));
    let out = check(dir.path());
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert!(String::from_utf8_lossy(&out.stderr).contains("scratch.md:1"));
}

#[test]
fn bare_markers_and_crlf_lines_are_refused() {
    let dir = repo(&[
        ("bare.txt", "<<<<<<<\nx\n>>>>>>>\n"),
        ("crlf.txt", "a\r\n=======\r\nb\r\n|||||||\r\n"),
    ]);
    let out = check(dir.path());
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    let stderr = String::from_utf8_lossy(&out.stderr);
    for at in ["bare.txt:1", "bare.txt:3", "crlf.txt:2", "crlf.txt:4"] {
        assert!(stderr.contains(at), "stderr doesn't name {at}:\n{stderr}");
    }
}

#[test]
fn a_binary_file_is_not_read() {
    let dir = repo(&[("blob.bin", "\0\n<<<<<<< HEAD\n\0")]);
    let out = check(dir.path());
    assert!(out.status.success(), "{}", text(&out));
}

#[test]
fn every_tracked_file_is_read_from_a_subdirectory() {
    let dir = repo(&[("top.md", "<<<<<<< HEAD\n")]);
    let sub = dir.path().join("sub");
    std::fs::create_dir(&sub).unwrap();
    let out = isolated(Command::new(script()))
        .current_dir(&sub)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert!(String::from_utf8_lossy(&out.stderr).contains("top.md:1"));
}

#[test]
fn outside_a_repo_it_fails_rather_than_passing() {
    let dir = tempfile::tempdir().unwrap();
    let out = isolated(Command::new(script()))
        .current_dir(dir.path())
        .env("GIT_CEILING_DIRECTORIES", dir.path().parent().unwrap())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("conflict-check: git grep failed"),
        "{}",
        text(&out)
    );
}

#[test]
fn outside_a_repo_it_fails_even_when_git_grep_would_fall_back_to_no_index() {
    let dir = tempfile::tempdir().unwrap();
    let mut cmd = isolated(Command::new(script()));
    let out = cmd
        .current_dir(dir.path())
        .env("GIT_CEILING_DIRECTORIES", dir.path().parent().unwrap())
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "grep.fallbackToNoIndex")
        .env("GIT_CONFIG_VALUE_0", "true")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("conflict-check: git grep failed"),
        "{}",
        text(&out)
    );
}
