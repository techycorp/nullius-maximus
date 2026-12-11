//! Temp directories and the git CLI, as nmax runs it (`nmax::git`) and
//! isolated from the user's and the system's git config, for the tests that
//! need a real repository.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// A fresh temp directory, removed on drop.
pub struct Temp(pub PathBuf);

impl Temp {
    /// A directory no one else made: creation fails if it exists (a
    /// leftover of an interrupted run), so try the next name.
    pub fn new() -> Self {
        static N: AtomicUsize = AtomicUsize::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos());
        loop {
            let p = std::env::temp_dir().join(format!(
                "nmax-git-{}-{nanos}-{}",
                std::process::id(),
                N.fetch_add(1, Ordering::SeqCst)
            ));
            match std::fs::create_dir(&p) {
                Ok(()) => return Self(p),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("temp dir {}: {e}", p.display()),
            }
        }
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `nmax::git::system_git` in `dir`, with the global config `global`
/// (`/dev/null`: none) and no system config; git looks for a repository
/// no higher than the temp directory.
pub fn command_with_global(dir: &Path, global: &Path) -> Command {
    let mut c = nmax::git::system_git(dir);
    c.env("GIT_CEILING_DIRECTORIES", std::env::temp_dir())
        .env("GIT_CONFIG_GLOBAL", global)
        .env("GIT_CONFIG_NOSYSTEM", "1");
    c
}

/// `nmax::git::system_git` in `dir`, isolated from the user's and the
/// system's config: a `nmax::git::GitCommand`.
pub fn command(dir: &Path) -> Command {
    command_with_global(dir, Path::new("/dev/null"))
}

/// Runs isolated git in `dir`.
pub fn run(dir: &Path, args: &[&str]) -> std::io::Result<Output> {
    command(dir).args(args).output()
}

/// Runs isolated git in `dir`, which must succeed.
pub fn git(dir: &Path, args: &[&str]) {
    let out = run(dir, args).expect("git runs");
    assert!(out.status.success(), "git {args:?}: {out:?}");
}
