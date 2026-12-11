//! Compiles the commit this crate is built from into `_core.version()`
//! (NMAX_BUILD_COMMIT). git runs as every other git call nmax makes
//! (`nmax_source::git::system_git`: none of its locating variables). No
//! fallback: a build outside a git checkout fails here; the install route's
//! claim (tests/claims/test_claim_uv_git_ssh.py, clause B) is that uv's
//! checkout is one.

use std::path::{Path, PathBuf};

use nmax_source::git::system_git;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = system_git(dir)
        .args(args)
        .output()
        .unwrap_or_else(|e| panic!("nmax-py's build can't run git {args:?}: {e}"));
    assert!(
        out.status.success(),
        "nmax-py's build needs a git checkout: git {args:?} in {} failed: {}",
        dir.display(),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout)
        .expect("git's output is UTF-8")
        .trim()
        .to_owned()
}

fn main() {
    let crate_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let commit = git(&crate_dir, &["rev-parse", "HEAD"]);
    // A linked worktree's HEAD and index are in its git dir; refs are shared.
    let git_dir = crate_dir.join(git(&crate_dir, &["rev-parse", "--git-dir"]));
    let common_dir = crate_dir.join(git(&crate_dir, &["rev-parse", "--git-common-dir"]));
    for watched in [
        git_dir.join("HEAD"),
        git_dir.join("index"),
        common_dir.join("refs"),
        common_dir.join("packed-refs"),
    ] {
        println!("cargo:rerun-if-changed={}", watched.display());
    }
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rustc-env=NMAX_BUILD_COMMIT={commit}");
}
