//! `scripts/gate-memo.sh`: `just gate` skips when the same suites already
//! passed on this exact tree; its key names them (`gate always python`,
//! `gate always rust node python ruby`). The memo is
//! `<git common dir>/nmax-gate-green`, so every worktree of the repo shares
//! it. A dirty tree (`git status --porcelain` not empty) never skips and never
//! records; a run records only when it passed and the tree is still clean and
//! the same at its end. Each test runs a bash "recipe" in a throwaway repo and counts its runs in an ignored file.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn git(repo: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(repo)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.invalid")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.invalid")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_COMMON_DIR")
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

/// A temp dir holding `repo/` (one commit: `a.txt`, and a `.gitignore`
/// ignoring `runs`) and the recipes beside it.
fn fixture(test: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("gate-memo-{test}"));
    let _ = std::fs::remove_dir_all(&d);
    let repo = d.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "fixture"]);
    std::fs::write(repo.join("a.txt"), "a\n").unwrap();
    std::fs::write(repo.join(".gitignore"), "runs\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-q", "-m", "test: fixture"]);
    d
}

/// Runs recipe `recipe` in `repo`: the memo, then `body`, then a run counted
/// in `runs`, then the record. `body` runs before the count; a failing body
/// ends the run there.
fn gate(d: &Path, repo: &Path, recipe: &str, body: &str, force: bool) -> Output {
    let script = d.join(format!("{recipe}.sh"));
    std::fs::write(
        &script,
        format!(
            "set -euo pipefail\nsource '{}' '{recipe}'\n{body}\necho {recipe} >>runs\ngate_memo_record\n",
            root().join("scripts/gate-memo.sh").display()
        ),
    )
    .unwrap();
    let mut cmd = Command::new("bash");
    cmd.arg(&script)
        .current_dir(repo)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.invalid")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.invalid")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("NMAX_GATE_FORCE");
    if force {
        cmd.env("NMAX_GATE_FORCE", "1");
    }
    cmd.output().unwrap()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// How many runs `repo` counted.
fn runs(repo: &Path) -> usize {
    std::fs::read_to_string(repo.join("runs"))
        .map(|s| s.lines().count())
        .unwrap_or(0)
}

fn tree(repo: &Path) -> String {
    git(repo, &["rev-parse", "HEAD^{tree}"])
}

fn assert_ran(o: &Output, repo: &Path, n: usize) {
    assert_eq!(o.status.code(), Some(0), "{}", err(o));
    assert_eq!(runs(repo), n, "{}", err(o));
}

fn assert_skipped(o: &Output, repo: &Path, recipe: &str, n: usize) {
    assert_eq!(o.status.code(), Some(0), "{}", err(o));
    assert_eq!(runs(repo), n, "{}", err(o));
    assert!(
        err(o).contains(&format!(
            "gate-memo: {recipe} already passed on tree {}; skipped",
            tree(repo)
        )),
        "{}",
        err(o)
    );
}

#[test]
fn a_tree_that_passed_skips() {
    let d = fixture("skips");
    let repo = d.join("repo");
    let first = gate(&d, &repo, "check", "", false);
    assert_ran(&first, &repo, 1);
    assert!(
        err(&first).contains(&format!(
            "gate-memo: check recorded as passed on tree {}",
            tree(&repo)
        )),
        "{}",
        err(&first)
    );
    assert_skipped(&gate(&d, &repo, "check", "", false), &repo, "check", 1);
}

#[test]
fn a_one_byte_change_reruns() {
    let d = fixture("one-byte");
    let repo = d.join("repo");
    assert_ran(&gate(&d, &repo, "check", "", false), &repo, 1);
    std::fs::write(repo.join("a.txt"), "b\n").unwrap();
    git(&repo, &["commit", "-q", "-am", "test: one byte"]);
    assert_ran(&gate(&d, &repo, "check", "", false), &repo, 2);
}

#[test]
fn a_dirty_tree_runs_and_does_not_record() {
    let d = fixture("dirty");
    let repo = d.join("repo");
    // A tracked change, then an untracked file: each runs and records nothing,
    // so the clean tree, the same HEAD tree, still runs once they're gone.
    std::fs::write(repo.join("a.txt"), "b\n").unwrap();
    let o = gate(&d, &repo, "check", "", false);
    assert_ran(&o, &repo, 1);
    assert!(
        err(&o).contains("gate-memo: the tree is dirty; check runs and won't be recorded"),
        "{}",
        err(&o)
    );
    assert_ran(&gate(&d, &repo, "check", "", false), &repo, 2);
    std::fs::write(repo.join("a.txt"), "a\n").unwrap();
    std::fs::write(repo.join("new.txt"), "n\n").unwrap();
    assert_ran(&gate(&d, &repo, "check", "", false), &repo, 3);
    std::fs::remove_file(repo.join("new.txt")).unwrap();
    assert_ran(&gate(&d, &repo, "check", "", false), &repo, 4);
}

#[test]
fn a_failed_run_does_not_record() {
    let d = fixture("failed");
    let repo = d.join("repo");
    let o = gate(&d, &repo, "check", "exit 3", false);
    assert_eq!(o.status.code(), Some(3), "{}", err(&o));
    assert_ran(&gate(&d, &repo, "check", "", false), &repo, 1);
}

#[test]
fn a_tree_dirtied_or_moved_during_the_run_is_not_recorded() {
    let d = fixture("moved");
    let repo = d.join("repo");
    let o = gate(&d, &repo, "check", "echo x >made-during-run", false);
    assert_ran(&o, &repo, 1);
    assert!(
        err(&o).contains("gate-memo: the tree changed during the run; check not recorded"),
        "{}",
        err(&o)
    );
    std::fs::remove_file(repo.join("made-during-run")).unwrap();
    let before = tree(&repo);
    let o = gate(
        &d,
        &repo,
        "check",
        "echo c >a.txt && git commit -q -am 'test: moved'",
        false,
    );
    assert_ran(&o, &repo, 2);
    assert!(
        err(&o).contains("gate-memo: the tree changed during the run; check not recorded"),
        "{}",
        err(&o)
    );
    git(&repo, &["reset", "-q", "--hard", "HEAD~1"]);
    assert_eq!(tree(&repo), before);
    assert_ran(&gate(&d, &repo, "check", "", false), &repo, 3);
}

#[test]
fn a_green_suite_set_does_not_skip_a_larger_one() {
    let d = fixture("per-recipe");
    let repo = d.join("repo");
    let py = "gate always python";
    assert_ran(&gate(&d, &repo, py, "", false), &repo, 1);
    assert_ran(
        &gate(&d, &repo, "gate always python ruby", "", false),
        &repo,
        2,
    );
    assert_skipped(&gate(&d, &repo, py, "", false), &repo, py, 2);
}

#[test]
fn another_worktree_of_the_same_tree_skips() {
    let d = fixture("worktrees");
    let repo = d.join("repo");
    assert_ran(&gate(&d, &repo, "gate always ruby", "", false), &repo, 1);
    let other = d.join("other");
    git(
        &repo,
        &["worktree", "add", "-q", "--detach", other.to_str().unwrap()],
    );
    assert_skipped(
        &gate(&d, &other, "gate always ruby", "", false),
        &other,
        "gate always ruby",
        0,
    );
}

#[test]
fn force_runs_a_tree_that_passed() {
    let d = fixture("force");
    let repo = d.join("repo");
    assert_ran(&gate(&d, &repo, "check", "", false), &repo, 1);
    assert_ran(&gate(&d, &repo, "check", "", true), &repo, 2);
}

#[test]
fn an_untracked_file_is_dirty_even_when_status_hides_untracked_files() {
    let d = fixture("show-untracked-no");
    let repo = d.join("repo");
    git(&repo, &["config", "status.showUntrackedFiles", "no"]);
    assert_ran(&gate(&d, &repo, "check", "", false), &repo, 1);
    std::fs::write(repo.join("new.txt"), "n\n").unwrap();
    let o = gate(&d, &repo, "check", "", false);
    assert_ran(&o, &repo, 2);
    assert!(
        err(&o).contains("gate-memo: the tree is dirty; check runs and won't be recorded"),
        "{}",
        err(&o)
    );
}

#[test]
fn a_forced_rerun_of_a_passed_tree_adds_no_second_memo_line() {
    let d = fixture("dedupe");
    let repo = d.join("repo");
    assert_ran(&gate(&d, &repo, "check", "", false), &repo, 1);
    assert_ran(&gate(&d, &repo, "check", "", true), &repo, 2);
    let common = git(
        &repo,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    );
    let memo = std::fs::read_to_string(Path::new(&common).join("nmax-gate-green")).unwrap();
    assert_eq!(memo, format!("check {}\n", tree(&repo)));
}
