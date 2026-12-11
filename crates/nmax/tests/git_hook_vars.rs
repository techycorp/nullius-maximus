//! A gate run from a git hook inherits variables pointing git at the
//! hook's repository (`GIT_DIR`, absolute in a linked worktree; `GIT_INDEX_FILE`;
//! `GIT_CONFIG_PARAMETERS` from `git -c`). `nmax::git::system_git` drops
//! them, so git asks about the directory it is given and never writes to
//! the hook's repository. Its own test binary: it sets process-wide
//! variables, which no other test may see.

mod tempgit;

use tempgit::{Temp, git, run};

#[test]
fn hook_variables_neither_redirect_nor_write_to_another_repository() {
    let decoy = Temp::new();
    git(decoy.path(), &["init", "-q"]);
    let decoy_git = decoy.path().join(".git");
    let decoy_config = std::fs::read_to_string(decoy_git.join("config")).expect("decoy config");

    let t = Temp::new();
    // SAFETY: this binary's only test, set before any thread it starts.
    unsafe {
        std::env::set_var("GIT_DIR", &decoy_git);
        std::env::set_var("GIT_WORK_TREE", decoy.path());
        std::env::set_var("GIT_INDEX_FILE", decoy_git.join("index"));
        std::env::set_var(
            "GIT_CONFIG_PARAMETERS",
            "'remote.origin.url'='https://decoy.example/d/d.git'",
        );
    }
    git(t.path(), &["init", "-q"]);
    git(
        t.path(),
        &["remote", "add", "origin", "https://github.com/o/r.git"],
    );
    let out = run(t.path(), &["remote", "get-url", "--all", "origin"]).expect("git runs");
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        "https://github.com/o/r.git"
    );
    assert_eq!(
        std::fs::read_to_string(decoy_git.join("config")).expect("decoy config"),
        decoy_config,
        "the decoy repository's config was written"
    );
}
