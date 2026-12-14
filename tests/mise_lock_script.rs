//! `scripts/mise-lock`, `just mise-lock`'s script: writes mise.lock with the
//! workflows' mise in two passes (the runners' platforms, then their
//! variants), with the user's mise settings left out. `scripts/mise-pinned`
//! is a stand-in of our own here, logging its arguments and environment;
//! what mise writes is held by tests/mise_lock.rs.

mod common;

use std::path::Path;
use std::process::Command;

use common::{output_within, text, write_exec};

/// Runs a copy of the script beside a logging `scripts/mise-pinned`, with
/// mise settings in the environment; the log, one block per call.
fn run() -> (tempfile::TempDir, Vec<String>) {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().join("repo");
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/mise-lock");
    assert!(script.is_file(), "no scripts/mise-lock");
    write_exec(
        &repo.join("scripts/mise-lock"),
        &std::fs::read_to_string(&script).unwrap(),
    );
    let log = dir.path().join("log");
    write_exec(
        &repo.join("scripts/mise-pinned"),
        &format!(
            "#!/bin/sh\n{{\n  echo \"args=$*\"\n  echo \"pwd=$(pwd)\"\n  echo \"MISE_RUBY_COMPILE=${{MISE_RUBY_COMPILE-unset}}\"\n  echo \"MISE_ENV=${{MISE_ENV-unset}}\"\n  echo \"MISE_GLOBAL_CONFIG_FILE=${{MISE_GLOBAL_CONFIG_FILE-unset}}\"\n  echo \"MISE_CONFIG_DIR=${{MISE_CONFIG_DIR-unset}}\"\n  echo \"MISE_DATA_DIR=${{MISE_DATA_DIR-unset}}\"\n  echo \"MISE_CEILING_PATHS=${{MISE_CEILING_PATHS-unset}}\"\n  echo ---\n}} >> '{}'\n",
            log.display()
        ),
    );
    let home = dir.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let out = output_within(
        Command::new(repo.join("scripts/mise-lock"))
            .current_dir(dir.path())
            .env("HOME", &home)
            .env("MISE_RUBY_COMPILE", "1")
            .env("MISE_ENV", "x")
            .env("MISE_GLOBAL_CONFIG_FILE", home.join("mine.toml"))
            .env("MISE_DATA_DIR", home.join("data")),
    );
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let calls = std::fs::read_to_string(&log)
        .unwrap_or_default()
        .split("---\n")
        .filter(|c| !c.is_empty())
        .map(str::to_owned)
        .collect();
    (dir, calls)
}

fn value<'a>(call: &'a str, name: &str) -> &'a str {
    call.lines()
        .find_map(|l| l.strip_prefix(&format!("{name}=")))
        .unwrap_or_else(|| panic!("no {name} in {call}"))
}

#[test]
fn it_locks_the_runners_platforms_then_their_variants_from_the_repo_root() {
    let (dir, calls) = run();
    let args: Vec<&str> = calls.iter().map(|c| value(c, "args")).collect();
    assert_eq!(
        args,
        ["lock --platform linux-x64,linux-arm64,macos-arm64", "lock"]
    );
    let repo = dir.path().join("repo").canonicalize().unwrap();
    for c in &calls {
        let pwd = Path::new(value(c, "pwd")).canonicalize().unwrap();
        assert_eq!(pwd, repo);
    }
}

/// mise reads no config above the repo root (a worktree's main checkout
/// holds a mise.toml of its own): MISE_CEILING_PATHS is the root's parent.
#[test]
fn it_reads_no_mise_config_above_the_repo_root() {
    let (dir, calls) = run();
    assert_eq!(calls.len(), 2, "{calls:?}");
    for c in &calls {
        let ceiling = value(c, "MISE_CEILING_PATHS");
        assert_ne!(ceiling, "unset", "{c}");
        assert_eq!(
            Path::new(ceiling).canonicalize().ok(),
            dir.path().canonicalize().ok(),
            "{c}"
        );
    }
}

#[test]
fn it_leaves_the_users_mise_settings_out() {
    let (dir, calls) = run();
    assert_eq!(calls.len(), 2, "{calls:?}");
    let home = dir.path().join("home").canonicalize().unwrap();
    for c in &calls {
        assert_eq!(value(c, "MISE_RUBY_COMPILE"), "unset", "{c}");
        assert_eq!(value(c, "MISE_ENV"), "unset", "{c}");
        for name in [
            "MISE_GLOBAL_CONFIG_FILE",
            "MISE_CONFIG_DIR",
            "MISE_DATA_DIR",
        ] {
            let v = value(c, name);
            assert_ne!(v, "unset", "{name}");
            assert!(!Path::new(v).starts_with(&home), "{name}={v} is under HOME");
        }
        // The two passes share one fresh dir.
        assert!(
            Path::new(value(c, "MISE_GLOBAL_CONFIG_FILE"))
                .starts_with(Path::new(value(c, "MISE_CONFIG_DIR"))),
            "{c}"
        );
    }
}
