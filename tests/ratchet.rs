//! The `ratchet` command end to end: the real binary running the real cargo
//! on a throwaway workspace whose tests are named as `nmax::assumption!`
//! names them (`<name>::nmax_assumption`).

use std::fs;
use std::path::Path;

use assert_cmd::Command;
use predicates::str::contains;
use tempfile::TempDir;

const MANIFEST: &str = r#"[package]
name = "ratchet-fixture"
version = "0.0.0"
edition = "2024"
publish = false

[workspace]

[features]
extra = []
"#;

/// Two assumptions, a third under `extra`, and a plain test.
const LIB: &str = r#"
#[cfg(test)]
mod quota {
    #[test]
    #[ignore = "an assumption"]
    fn nmax_assumption() {}
}
#[cfg(test)]
mod retry {
    #[test]
    #[ignore = "an assumption"]
    fn nmax_assumption() {}
}
#[cfg(all(test, feature = "extra"))]
mod third {
    #[test]
    #[ignore = "an assumption"]
    fn nmax_assumption() {}
}
#[test]
fn plain() {}
"#;

fn write(root: &Path, path: &str, contents: &str) {
    let full = root.join(path);
    fs::create_dir_all(full.parent().unwrap()).unwrap();
    fs::write(full, contents).unwrap();
}

/// The fixture workspace, with `nmax-assumptions` holding `count` if given.
fn workspace(lib: &str, count: Option<&str>) -> TempDir {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "Cargo.toml", MANIFEST);
    write(dir.path(), "src/lib.rs", lib);
    if let Some(c) = count {
        write(dir.path(), "nmax-assumptions", c);
    }
    dir
}

/// `nmax ratchet` run in the fixture workspace at `root`, building into the
/// workspace's own `target`: the fixtures share a package name and version, so
/// a target or build dir shared through an inherited `CARGO_TARGET_DIR`,
/// `CARGO_BUILD_BUILD_DIR` or cargo config would hand one fixture another's
/// test binary.
fn ratchet(root: &Path) -> Command {
    let mut cmd = Command::cargo_bin("nmax").unwrap();
    cmd.current_dir(root)
        .env("CARGO_TARGET_DIR", root.join("target"))
        .env("CARGO_BUILD_BUILD_DIR", root.join("target"))
        .arg("ratchet");
    cmd
}

#[test]
fn passes_when_the_count_file_at_the_workspace_root_matches() {
    let dir = workspace(LIB, Some("2\n"));
    ratchet(dir.path())
        .current_dir(dir.path().join("src"))
        .assert()
        .success()
        .stdout("nmax ratchet: ok (2 assumptions)\n");
}

#[test]
fn reads_the_file_given_by_file_and_passes_the_rest_to_cargo_test() {
    let dir = workspace(LIB, Some("2\n"));
    write(dir.path(), "elsewhere/count", "3\n");
    ratchet(dir.path())
        .arg("--file")
        .arg(dir.path().join("elsewhere/count"))
        .args(["--features", "extra"])
        .assert()
        .success()
        .stdout("nmax ratchet: ok (3 assumptions)\n");
}

#[test]
fn fails_naming_both_counts_when_they_differ() {
    let dir = workspace(LIB, Some("1\n"));
    ratchet(dir.path()).assert().code(1).stdout("").stderr(
        "nmax ratchet: 2 assumptions declared, nmax-assumptions says 1: set it to 2 in this \
         change (each assumption added raises it, each removed lowers it)\n",
    );
}

#[test]
fn a_missing_count_file_counts_zero() {
    let dir = workspace(LIB, None);
    ratchet(dir.path())
        .assert()
        .code(1)
        .stderr(contains("2 assumptions declared, nmax-assumptions says 0"));
}

#[test]
fn fails_with_cargo_s_error_when_the_listing_does_not_build() {
    let dir = workspace(LIB, Some("2\n"));
    ratchet(dir.path())
        .args(["--features", "no_such_feature"])
        .assert()
        .code(1)
        .stdout("")
        .stderr(contains("no_such_feature"))
        .stderr(contains(
            "nmax ratchet: cargo test --list failed (does the workspace build?)\n",
        ));
}

#[test]
fn fails_when_cargo_lists_no_test_at_all() {
    let dir = workspace("pub fn f() {}\n", Some("0\n"));
    ratchet(dir.path())
        .assert()
        .code(1)
        .stderr("nmax ratchet: cargo listed no test at all\n");
}

#[test]
fn fails_on_a_count_file_that_is_not_one_number() {
    let dir = workspace(LIB, Some("2 2\n"));
    ratchet(dir.path())
        .assert()
        .code(1)
        .stderr("nmax ratchet: nmax-assumptions must hold one number, not \"2 2\"\n");
}
