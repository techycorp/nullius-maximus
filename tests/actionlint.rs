//! `scripts/actionlint`, the gate's workflow lint: actionlint (mise.toml's
//! pin) with its shellcheck and pyflakes integrations off, since neither tool
//! is approved for the repo. With no file arguments it lints every workflow
//! under .github/workflows; `just check` runs it that way. What it relies on
//! about actionlint itself (the off switch, the empty-dir refusal) is in
//! tests/claim_actionlint.rs.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// A fresh temp dir for one test, removed when dropped.
struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Temp {
        let dir =
            std::env::temp_dir().join(format!("nmax-actionlint-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Temp(dir)
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn script<S: AsRef<OsStr>>(args: &[S]) -> Output {
    Command::new(root().join("scripts/actionlint"))
        .args(args)
        .output()
        .unwrap()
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
    let dir = Temp::new("valid");
    let file = dir.write("valid.yml", VALID);
    let out = script(&[&file]);
    assert!(out.status.success(), "{}", text(&out));
}

#[test]
fn an_undefined_needs_is_reported_by_actionlint() {
    let dir = Temp::new("needs");
    let file = dir.write("needs.yml", &VALID.replace("needs: a", "needs: nope"));
    let out = script(&[&file]);
    assert!(!out.status.success(), "{}", text(&out));
    let said = text(&out);
    assert!(
        said.contains("needs job \"nope\" which does not exist in this workflow")
            && said.contains("[job-needs]"),
        "{said}"
    );
}

#[test]
fn with_no_file_arguments_it_lints_every_workflow_in_the_repo() {
    let mut workflows: Vec<String> = std::fs::read_dir(root().join(".github/workflows"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".yml") || n.ends_with(".yaml"))
        .collect();
    workflows.sort();
    assert!(!workflows.is_empty(), "no workflows to lint");
    let out = script(&["-verbose"]);
    assert!(out.status.success(), "{}", text(&out));
    let said = text(&out);
    assert!(
        said.contains(&format!("Linting {} files", workflows.len())),
        "{said}"
    );
    for name in &workflows {
        assert!(
            said.contains(&format!("Linting .github/workflows/{name}")),
            "{name} not linted: {said}"
        );
    }
}
