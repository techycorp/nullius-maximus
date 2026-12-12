//! `scripts/actionlint`, the gate's workflow lint: actionlint (mise.toml's
//! pin) with its shellcheck and pyflakes integrations off, since neither tool
//! is approved for the repo. With no arguments it lints every workflow under
//! .github/workflows; `just check` runs it that way.
//!
//! The integrations' off switch is a source claim, actionlint's docs/usage.md
//! at v1.7.12 (914e7df21a07ef503a81201c76d2b11c789d3fca): "`-shellcheck` and
//! `-pyflakes` specifies file paths of executables. Setting empty string to
//! them disables `shellcheck` and `pyflakes` rules." The tests below also
//! show it: a stand-in `shellcheck` and `pyflakes` first on PATH, each
//! leaving a mark when run, are run by plain actionlint and never by the
//! script. The stand-ins are tripwires of our own; they claim nothing about
//! the real tools.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// A fresh temp dir for one test.
fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nmax-actionlint-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    path
}

fn script(args: &[&Path], path_prefix: Option<&Path>) -> Output {
    let mut cmd = Command::new(root().join("scripts/actionlint"));
    cmd.args(args);
    if let Some(dir) = path_prefix {
        cmd.env("PATH", prefixed_path(dir));
    }
    cmd.output().unwrap()
}

fn prefixed_path(dir: &Path) -> String {
    format!(
        "{}:{}",
        dir.display(),
        std::env::var("PATH").unwrap_or_default()
    )
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

const VALID: &str = "\
on: push
permissions:
  contents: read
jobs:
  a:
    runs-on: ubuntu-24.04
    steps:
      - run: echo a
  b:
    needs: a
    runs-on: ubuntu-24.04
    steps:
      - run: echo b
";

#[test]
fn a_valid_workflow_passes() {
    let dir = temp("valid");
    let file = write(&dir, "valid.yml", VALID);
    let out = script(&[&file], None);
    assert!(out.status.success(), "{}", text(&out));
}

#[test]
fn an_undefined_needs_is_reported_by_actionlint() {
    let dir = temp("needs");
    let file = write(&dir, "needs.yml", &VALID.replace("needs: a", "needs: nope"));
    let out = script(&[&file], None);
    assert!(!out.status.success(), "{}", text(&out));
    let said = text(&out);
    assert!(
        said.contains("needs job \"nope\" which does not exist in this workflow")
            && said.contains("[job-needs]"),
        "{said}"
    );
}

/// A dir holding stand-in `shellcheck` and `pyflakes` that each touch a mark
/// file in `marks`, and a workflow with a bash step and a python step.
fn tripwires(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let dir = temp(name);
    let bin = dir.join("bin");
    let marks = dir.join("marks");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&marks).unwrap();
    for tool in ["shellcheck", "pyflakes"] {
        let path = write(
            &bin,
            tool,
            &format!(
                "#!/bin/sh\ntouch '{}'\ncat > /dev/null\nexit 0\n",
                marks.join(tool).display()
            ),
        );
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let workflow = write(
        &dir,
        "steps.yml",
        "\
on: push
permissions:
  contents: read
jobs:
  a:
    runs-on: ubuntu-24.04
    steps:
      - run: echo $HOME
        shell: bash
      - run: print(1)
        shell: python
",
    );
    (bin, marks, workflow)
}

fn marked(marks: &Path) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(marks)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    found.sort();
    found
}

#[test]
fn plain_actionlint_runs_shellcheck_and_pyflakes_from_path() {
    let (bin, marks, workflow) = tripwires("control");
    let out = Command::new("mise")
        .args(["exec", "--", "actionlint"])
        .arg(&workflow)
        .current_dir(root())
        .env("PATH", prefixed_path(&bin))
        .output()
        .unwrap();
    assert_eq!(marked(&marks), ["pyflakes", "shellcheck"], "{}", text(&out));
}

#[test]
fn the_script_runs_neither_shellcheck_nor_pyflakes() {
    let (bin, marks, workflow) = tripwires("off");
    let out = script(&[&workflow], Some(&bin));
    assert_eq!(marked(&marks), Vec::<String>::new(), "{}", text(&out));
    assert!(out.status.success(), "{}", text(&out));
}
