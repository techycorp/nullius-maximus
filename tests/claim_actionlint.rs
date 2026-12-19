// Claim:    actionlint 1.7.12 (1) given `-shellcheck= -pyflakes=`, as scripts/actionlint gives
//           them, runs neither the `shellcheck` nor the `pyflakes` first on PATH while linting a
//           workflow with a bash step and a python step; and (2) run with no file arguments at
//           the root of a git repo whose .github/workflows is empty, (2a) exits 3 and (2b) says
//           "no YAML file was found".
// Scope:    actionlint 1.7.12 from mise.toml's pin (mise's aqua backend). (1) runs through
//           scripts/actionlint, as the gate does; (2) runs the same binary (`mise which
//           actionlint` from the repo root) with the same two flags in a throwaway repo, since
//           the script always lints this repo. The `shellcheck` and `pyflakes` on PATH are
//           stand-ins of our own that leave a mark when run; the real tools aren't installed
//           where the gate runs. Every red below seen on the dev Mac (darwin-arm64, macOS 15),
//           2026-12-12; green there and on CI's ubuntu-24.04, ubuntu-24.04-arm and macos-latest
//           in the runs cited in this file's commit message.
// Relied on by: scripts/actionlint, the gate's workflow lint (`just check`): it must lint
//           without shellcheck or pyflakes (neither is approved for the repo), and with no
//           workflows to lint it must fail, not pass.
// Fails if: (1) actionlint ignores the empty values and runs the tools PATH holds: both
//           stand-ins leave their marks, failing the marks assertion (seen red with the
//           script's two flags removed: left ["pyflakes", "shellcheck"], right []). (2a) an
//           empty workflows dir passes: the exit-code assertion fails (seen red with one valid
//           workflow in the dir: exit 0). (2b) it exits 3 for another reason than the empty dir:
//           the message assertion fails alone (seen red with the dir outside any git repo: exit
//           3, "no project was found in any parent directories"). Not modelled: a shellcheck or
//           pyflakes path set in .github/actionlint.yaml (the repo has none), and actionlint
//           looking the tools up somewhere other than PATH (the control shows it uses PATH).
// Control:  (1) plain actionlint, without the two flags, in the same setup, runs both stand-ins
//           (both marks), so the stand-ins are reachable and a mark can appear. (2) the same
//           binary and flags, with one valid workflow in the dir, exits 0, so the setup can pass.
//
// Supporting source: actionlint's docs/usage.md at v1.7.12
// (914e7df21a07ef503a81201c76d2b11c789d3fca), its line break joined to a space: "`-shellcheck`
// and `-pyflakes` specifies file paths of executables. Setting empty string to them disables
// `shellcheck` and `pyflakes` rules." Its exit-status table: "`3`    | The command failed due to
// some fatal error".

mod common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use common::{output_within, write_exec};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// A fresh temp dir for one test, removed when dropped.
struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Temp {
        let dir = std::env::temp_dir().join(format!(
            "nmax-claim-actionlint-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Temp(dir)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn write(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    path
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

/// The pinned actionlint, as mise resolves it from the repo root; fails naming the cause.
fn actionlint() -> PathBuf {
    let child = common::spawn(
        Command::new("mise")
            .args(["which", "actionlint"])
            .current_dir(root())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
    )
    .expect("mise on PATH (mise.toml pins actionlint)");
    let out = common::bounded_output(child, std::time::Duration::from_secs(120));
    assert!(
        out.status.success(),
        "mise which actionlint: {}",
        text(&out)
    );
    let path = PathBuf::from(String::from_utf8(out.stdout).unwrap().trim());
    assert!(path.is_file(), "no {}", path.display());
    path
}

/// Stand-in `shellcheck` and `pyflakes` in `<dir>/bin`, each touching its mark in `<dir>/marks`,
/// and a workflow with a bash step and a python step. Returns (bin, marks, workflow).
fn tripwires(dir: &Path) -> (PathBuf, PathBuf, PathBuf) {
    let bin = dir.join("bin");
    let marks = dir.join("marks");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&marks).unwrap();
    for tool in ["shellcheck", "pyflakes"] {
        write_exec(
            &bin.join(tool),
            &format!(
                "#!/bin/sh\ntouch '{}'\ncat > /dev/null\nexit 0\n",
                marks.join(tool).display()
            ),
        );
    }
    let workflow = write(
        dir,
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
fn control_plain_actionlint_runs_shellcheck_and_pyflakes_from_path() {
    let dir = Temp::new("control");
    let (bin, marks, workflow) = tripwires(&dir.0);
    let out = output_within(
        Command::new(actionlint())
            .arg(&workflow)
            .current_dir(root())
            .env("PATH", prefixed_path(&bin)),
    );
    assert_eq!(marked(&marks), ["pyflakes", "shellcheck"], "{}", text(&out));
}

#[test]
fn with_empty_shellcheck_and_pyflakes_actionlint_runs_neither() {
    let dir = Temp::new("off");
    let (bin, marks, workflow) = tripwires(&dir.0);
    let out = output_within(
        Command::new(root().join("scripts/actionlint"))
            .arg(&workflow)
            .env("PATH", prefixed_path(&bin)),
    );
    assert_eq!(marked(&marks), Vec::<String>::new(), "{}", text(&out));
}

/// A git repo in `dir` with an empty .github/workflows; returns that dir.
fn repo_with_workflows_dir(dir: &Path) -> PathBuf {
    let git = output_within(Command::new("git").args(["init", "-q"]).current_dir(dir));
    assert!(git.status.success(), "git init: {}", text(&git));
    let workflows = dir.join(".github/workflows");
    std::fs::create_dir_all(&workflows).unwrap();
    workflows
}

fn lint_repo(dir: &Path) -> Output {
    output_within(
        Command::new(actionlint())
            .args(["-shellcheck=", "-pyflakes="])
            .current_dir(dir),
    )
}

#[test]
fn control_a_repo_with_one_valid_workflow_passes() {
    let dir = Temp::new("one");
    let workflows = repo_with_workflows_dir(&dir.0);
    write(
        &workflows,
        "ok.yml",
        "on: push\njobs:\n  a:\n    runs-on: ubuntu-24.04\n    steps:\n      - run: echo a\n",
    );
    let out = lint_repo(&dir.0);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
}

#[test]
fn an_empty_workflows_dir_exits_3_saying_no_yaml_file_was_found() {
    let dir = Temp::new("empty");
    repo_with_workflows_dir(&dir.0);
    let out = lint_repo(&dir.0);
    assert_eq!(out.status.code(), Some(3), "{}", text(&out));
    let said = text(&out);
    assert!(said.contains("no YAML file was found"), "{said}");
}
