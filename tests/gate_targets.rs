//! A gate never builds into a target dir another worktree has used: every
//! gate recipe builds in its own worktree's target dirs, cargo's and
//! rb_sys's defaults. A target dir shared across worktrees was seen to link
//! another worktree's artifacts (AGENTS.md, "One target dir per worktree").
//! Checks the whole justfile's text, cargo's resolved target and build dirs
//! for each workspace the gates build (which takes in every
//! `.cargo/config.toml` cargo reads), and runs the scripts the top-level
//! gates source in two worktrees of a throwaway repo.

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

const GATES: [&str; 16] = [
    "check",
    "check-all",
    "gate",
    "gate-always",
    "gate-repo-tests",
    "gate-node-rust",
    "gate-python-rust",
    "gate-rust",
    "ts-check",
    "py-check",
    "rb-check",
    "slow",
    "slow-rust",
    "slow-node",
    "slow-python",
    "slow-ruby",
];

/// What would point a build at a target dir other than the worktree's own.
const TARGET_WIRING: [&str; 11] = [
    "target-dir",
    "target_dir",
    "build-dir",
    "root_target",
    "rb_target",
    "rb_ext_target",
    "CARGO_TARGET_DIR",
    "CARGO_BUILD_TARGET_DIR",
    "CARGO_BUILD_BUILD_DIR",
    "RB_SYS_CARGO_TARGET_DIR",
    "gate-track",
];

fn show(recipe: &str) -> String {
    let o = Command::new("just")
        .arg("--justfile")
        .arg(root().join("justfile"))
        .args(["--show", recipe])
        .output()
        .unwrap();
    assert!(o.status.success(), "just --show {recipe}: {o:?}");
    String::from_utf8(o.stdout).unwrap()
}

/// The whole justfile, so a top-level `export`, `set` or assignment counts
/// as much as a recipe's own lines.
#[test]
fn the_justfile_points_no_build_at_another_target_dir() {
    let text = std::fs::read_to_string(root().join("justfile")).unwrap();
    for recipe in GATES {
        let shown = show(recipe);
        for line in shown
            .lines()
            .filter(|l| l.starts_with("    ") && !l.trim().is_empty())
        {
            // `just --show` writes an interpolation as `{{ x }}`.
            let line = line.replace("{{ ", "{{").replace(" }}", "}}");
            assert!(
                text.lines().any(|l| l == line),
                "{recipe}'s {line:?} isn't in the justfile read"
            );
        }
    }
    for wiring in TARGET_WIRING {
        let hits: Vec<&str> = text.lines().filter(|l| l.contains(wiring)).collect();
        assert!(hits.is_empty(), "the justfile has {wiring}: {hits:?}");
    }
}

/// The JSON string value of `name` in `json` (cargo metadata's paths).
fn field<'a>(json: &'a str, name: &str) -> &'a str {
    let key = format!("\"{name}\":\"");
    let start = json
        .find(&key)
        .unwrap_or_else(|| panic!("no {name} in {json}"))
        + key.len();
    let len = json[start..].find('"').unwrap();
    &json[start..start + len]
}

/// Each dir a gate runs cargo in (the root workspace, the napi and Python bindings,
/// `bindings/ruby/`'s workspace and the extension), with its workspace's root. Cargo
/// resolves the dirs from every config it reads (`.cargo/config.toml` in the
/// dir and its parents, and `$CARGO_HOME`'s), so a `target-dir` or
/// `build-dir` in any of them shows here. The variables cargo would also
/// read are removed: this checks the repo, not the shell running the test.
#[test]
fn cargo_builds_each_workspace_in_its_own_target_dir() {
    for (dir, workspace) in [
        ("", ""),
        ("bindings/node", ""),
        ("bindings/python", ""),
        ("bindings/ruby", "bindings/ruby"),
        ("bindings/ruby/ext/nmax", "bindings/ruby"),
    ] {
        let o = Command::new("cargo")
            .args([
                "metadata",
                "--format-version",
                "1",
                "--no-deps",
                "--offline",
            ])
            .current_dir(root().join(dir))
            .env_remove("CARGO_TARGET_DIR")
            .env_remove("CARGO_BUILD_TARGET_DIR")
            .env_remove("CARGO_BUILD_BUILD_DIR")
            .output()
            .unwrap();
        assert!(o.status.success(), "cargo metadata in {dir:?}: {o:?}");
        let json = String::from_utf8(o.stdout).unwrap();
        let own = root().join(workspace);
        assert_eq!(Path::new(field(&json, "workspace_root")), own, "{dir:?}");
        for name in ["target_directory", "build_directory"] {
            assert_eq!(
                Path::new(field(&json, name)),
                own.join("target"),
                "{name} in {dir:?}"
            );
        }
    }
}

fn git(dir: &Path, args: &[&str]) {
    let o = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.invalid")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.invalid")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_COMMON_DIR")
        .output()
        .unwrap();
    assert!(o.status.success(), "git {args:?}: {o:?}");
}

/// A throwaway repo, and a second worktree of it on another branch.
fn worktrees() -> (PathBuf, PathBuf) {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join("gate-targets");
    let _ = std::fs::remove_dir_all(&d);
    let a = d.join("a");
    std::fs::create_dir_all(&a).unwrap();
    git(&a, &["init", "-q", "-b", "topic-x"]);
    std::fs::write(a.join("f.txt"), "f\n").unwrap();
    git(&a, &["add", "."]);
    git(&a, &["commit", "-q", "-m", "test: fixture"]);
    let b = d.join("b");
    git(
        &a,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "topic-y",
            b.to_str().unwrap(),
        ],
    );
    (a, b)
}

/// The `source` lines of `recipe`, with the justfile's dir filled in.
fn sources(recipe: &str) -> String {
    let text = show(recipe);
    let lines: Vec<String> = text
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("source "))
        .map(|l| {
            l.replace("{{ justfile_directory() }}", root().to_str().unwrap())
                .replace("{{justfile_directory()}}", root().to_str().unwrap())
        })
        .collect();
    assert!(!lines.is_empty(), "{recipe} sources nothing:\n{text}");
    lines.join("\n")
}

/// What `recipe`'s sourced scripts leave a build in `dir`: the variables that
/// would point it at a target dir.
fn preamble(recipe: &str, dir: &Path) -> String {
    let script = format!(
        "set -euo pipefail\n{}\nprintf '%s|%s|%s|%s|%s\\n' \"${{NMAX_TRACK_TARGET-}}\" \"${{CARGO_TARGET_DIR-}}\" \"${{CARGO_BUILD_TARGET_DIR-}}\" \"${{RB_SYS_CARGO_TARGET_DIR-}}\" \"${{root_target[*]-}}\"\n",
        sources(recipe)
    );
    let o = Command::new("bash")
        .arg("-c")
        .arg(script)
        .current_dir(dir)
        .env_remove("NMAX_TRACK_TARGET")
        .env_remove("CARGO_TARGET_DIR")
        .env_remove("CARGO_BUILD_TARGET_DIR")
        .env_remove("RB_SYS_CARGO_TARGET_DIR")
        .env_remove("NMAX_GATE_FORCE")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_COMMON_DIR")
        .output()
        .unwrap();
    assert!(o.status.success(), "{recipe} in {}: {o:?}", dir.display());
    String::from_utf8(o.stdout).unwrap()
}

#[test]
fn two_worktrees_get_no_shared_target_dir() {
    let (a, b) = worktrees();
    for recipe in ["gate", "slow"] {
        for dir in [&a, &b] {
            assert_eq!(
                preamble(recipe, dir),
                "||||\n",
                "{recipe} in {}",
                dir.display()
            );
        }
    }
}
