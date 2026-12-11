//! The git CLI as nmax runs it (Decision 32's own-repo lookup).

use std::path::Path;
use std::process::{Command, Stdio};

/// Variables that point git at a repository, index or extra config other
/// than the one `dir` lies in. git exports some of them to hooks (`GIT_DIR`
/// is absolute in a linked worktree), so a gate run from a hook would
/// otherwise ask about, or write to, another repository.
pub const LOCATING_VARS: [&str; 11] = [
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

/// How to start git in a directory: [`system_git`] in production; tests
/// pass one that also isolates git from the user's and the system's config.
pub type GitCommand = fn(&Path) -> Command;

/// `git` in `dir`, with the user's and the system's config (so their
/// `insteadOf` rules apply), none of [`LOCATING_VARS`], messages in English
/// (`LC_ALL=C`) and stdin closed.
pub fn system_git(dir: &Path) -> Command {
    let mut c = Command::new("git");
    c.current_dir(dir).stdin(Stdio::null()).env("LC_ALL", "C");
    for v in LOCATING_VARS {
        c.env_remove(v);
    }
    c
}
