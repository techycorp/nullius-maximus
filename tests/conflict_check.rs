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

/// The variables that point git at another repo, index or config, as a git
/// hook passes them down: a copy of `LOCATING_VARS` in
/// crates/nmax-source/src/git.rs, held equal to it by
/// `the_locating_variables_are_nmax_sources`.
const LOCATING_VARS: [&str; 11] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_COMMON_DIR",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_NAMESPACE",
    "GIT_PREFIX",
    "GIT_CONFIG",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_COUNT",
];

/// `cmd` with none of `LOCATING_VARS`, so under a pre-commit hook its git
/// never writes to the hook's repo or index. The user's and the system's
/// config files still apply (setting GIT_CONFIG_GLOBAL here is refused by
/// this machine's safety hook): color.grep is overridden by the script's
/// --no-color, and a core.autocrlf with core.safecrlf setting would fail
/// `repo()`'s `git add`, loudly.
fn isolated(mut cmd: Command) -> Command {
    for v in LOCATING_VARS {
        cmd.env_remove(v);
    }
    cmd
}

#[test]
fn the_locating_variables_are_nmax_sources() {
    let source = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/nmax-source/src/git.rs"),
    )
    .unwrap();
    let start = source
        .find("pub const LOCATING_VARS")
        .expect("git.rs declares LOCATING_VARS");
    let list = &source[start..start + source[start..].find("];").unwrap()];
    let names: Vec<&str> = list.split('"').skip(1).step_by(2).collect();
    assert_eq!(names, LOCATING_VARS);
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
fn markers_are_named_in_plain_text_whatever_colour_git_is_set_to() {
    let dir = repo(&[("a.rs", "<<<<<<< HEAD\n")]);
    let out = isolated(Command::new(script()))
        .current_dir(dir.path())
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "color.grep")
        .env("GIT_CONFIG_VALUE_0", "always")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("a.rs:1:"), "{stderr:?}");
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

/// `cmd` run in `dir`, outside any repo, with grep.fallbackToNoIndex set
/// through the environment.
fn falling_back(cmd: Command, dir: &Path) -> Output {
    isolated(cmd)
        .current_dir(dir)
        .env("GIT_CEILING_DIRECTORIES", dir.parent().unwrap())
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "grep.fallbackToNoIndex")
        .env("GIT_CONFIG_VALUE_0", "true")
        .output()
        .unwrap()
}

#[test]
fn outside_a_repo_it_fails_even_when_git_grep_would_fall_back_to_no_index() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("x.md"), "<<<<<<< HEAD\n").unwrap();
    // Control: with the same setting, plain git grep searches the files.
    let mut grep = Command::new("git");
    grep.args(["grep", "-n", "^<<<<<<<"]);
    let found = falling_back(grep, dir.path());
    assert_eq!(found.status.code(), Some(0), "{}", text(&found));
    assert!(text(&found).contains("x.md:1:"), "{}", text(&found));
    let out = falling_back(Command::new(script()), dir.path());
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("conflict-check: git grep failed"),
        "{}",
        text(&out)
    );
}
