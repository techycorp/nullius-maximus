//! The `check` command end to end, on throwaway repos.

use std::fs;
use std::path::Path;

use assert_cmd::Command;
use predicates::prelude::*;
use predicates::str::contains;
use tempfile::TempDir;

const GOOD: &str = r#"
fake_globs = ["tests/fakes/*.py"]

[[fake]]
path = "tests/fakes/google.py"
vendor = "google-maps"

[[fake.claim]]
behaviour = "no match answers ZERO_RESULTS"
verified_by = "tests/vendor/test_google.py::test_zero"

[[fake.claim]]
behaviour = "quota exhaustion answers OVER_QUERY_LIMIT"
unverified = "cannot exhaust the real quota"
"#;

fn write(root: &Path, path: &str, contents: &str) {
    let full = root.join(path);
    fs::create_dir_all(full.parent().unwrap()).unwrap();
    fs::write(full, contents).unwrap();
}

fn repo(manifest: &str) -> TempDir {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "vendor-claims.toml", manifest);
    write(dir.path(), "tests/fakes/google.py", "");
    write(dir.path(), "tests/fakes/__init__.py", "");
    write(
        dir.path(),
        "tests/vendor/test_google.py",
        "def test_zero():\n    pass\n",
    );
    dir
}

fn check() -> Command {
    let mut cmd = Command::cargo_bin("nmax").unwrap();
    cmd.arg("check");
    cmd
}

#[test]
fn passes_a_good_repo_and_prints_the_summary() {
    let dir = repo(GOOD);
    check()
        .current_dir(dir.path())
        .assert()
        .success()
        .stdout("vendor-claims: 1 fakes, 2 claims, 0 observed, 1 unverified\n")
        .stderr("");
}

#[test]
fn checks_the_repo_given_by_root() {
    let dir = repo(GOOD);
    check()
        .arg("--root")
        .arg(dir.path())
        .assert()
        .success()
        .stdout(contains("1 fakes, 2 claims"));
}

#[test]
fn reads_the_manifest_given_by_manifest() {
    let dir = repo("");
    write(dir.path(), "elsewhere/claims.toml", GOOD);
    check()
        .arg("--root")
        .arg(dir.path())
        .arg("--manifest")
        .arg(dir.path().join("elsewhere/claims.toml"))
        .assert()
        .success()
        .stdout(contains("1 fakes, 2 claims"));
}

#[test]
fn fails_with_each_problem_on_stderr_and_still_prints_the_summary() {
    let dir = repo(&GOOD.replace("test_zero\"", "test_quota\""));
    write(dir.path(), "tests/fakes/toy_geo.py", "");
    check()
        .current_dir(dir.path())
        .assert()
        .code(1)
        .stdout("vendor-claims: 1 fakes, 2 claims, 0 observed, 1 unverified\n")
        .stderr(
            "vendor-claims: tests/fakes/toy_geo.py: matches fake_globs but is not listed\n\
             vendor-claims: tests/fakes/google.py: claim 'no match answers ZERO_RESULTS': \
             'tests/vendor/test_google.py::test_quota': no test named 'test_quota' in tests/vendor/test_google.py\n",
        );
}

#[test]
fn fails_without_a_summary_when_the_manifest_is_missing() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().canonicalize().unwrap();
    check()
        .current_dir(&root)
        .assert()
        .code(1)
        .stdout("")
        .stderr(format!(
            "vendor-claims: {} not found\n",
            root.join("vendor-claims.toml").display()
        ));
}

#[test]
fn fails_without_a_summary_when_the_manifest_is_not_toml() {
    let dir = repo("fake_globs = [");
    check()
        .current_dir(dir.path())
        .assert()
        .code(1)
        .stdout("")
        .stderr(
            predicate::str::starts_with("vendor-claims: ").and(contains("vendor-claims.toml: ")),
        );
}

#[test]
fn refuses_an_unknown_command() {
    Command::cargo_bin("nmax")
        .unwrap()
        .arg("nope")
        .assert()
        .code(2);
}
