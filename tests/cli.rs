//! The `nmax` command line: the retired `check` command is unknown.

use assert_cmd::Command;
use predicates::str::contains;

#[test]
fn check_is_an_unknown_command() {
    Command::cargo_bin("nmax")
        .unwrap()
        .arg("check")
        .assert()
        .code(2)
        .stderr(contains("unrecognized subcommand 'check'"));
}
