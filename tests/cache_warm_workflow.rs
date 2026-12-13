//! `.github/workflows/cache-warm.yml` (AGENTS.md, "CI and the gate's
//! suites"): with no CI run on master, a cache a PR saves is seen only by
//! that PR, so this job saves the gate's caches on master, where every PR
//! can restore them. It runs on a push to master only when a cache key's
//! input changes, runs no gate, and blocks nothing (no PR trigger, so no
//! check on any PR). Its caching steps are the `check` job's, line for
//! line, so the keys can't drift apart.
//!
//! The key inputs below are source claims from each action's README at the
//! commit ci.yml pins:
//! - Swatinem/rust-cache d1527c8f67ef9af357290475d4af4b0fab8f12e0 (v2.9.3),
//!   README.md: "a hash of all `Cargo.lock` / `Cargo.toml` files found
//!   anywhere in the repository (if present)."; "a hash of all
//!   `rust-toolchain` / `rust-toolchain.toml` files in the root of the
//!   repository (if present)."; "a hash of all `.cargo/config.toml` files
//!   in the root of the repository (if present)."
//! - jdx/mise-action 924e7c586e33d7d4bae9c14e26c5d22e2beb6e78 (v5.3.0),
//!   README.md: "`{{file_hash}}` - Hash of all mise configuration files";
//!   the file names are those of its own manual-cache example: "hashFiles('**/mise.toml',
//!   '**/.mise.toml', '**/mise.*.toml', '**/.mise.*.toml', '**/mise.lock',
//!   '**/.mise.lock', '**/mise.*.lock', '**/.tool-versions')".

mod workflow;

use std::path::Path;
use std::process::Command;
use workflow::{block, children, field, lines, steps};

const KEY_INPUTS: [&str; 13] = [
    "**/Cargo.lock",
    "**/Cargo.toml",
    "rust-toolchain",
    "rust-toolchain.toml",
    ".cargo/config.toml",
    "**/mise.toml",
    "**/.mise.toml",
    "**/mise.*.toml",
    "**/.mise.*.toml",
    "**/mise.lock",
    "**/.mise.lock",
    "**/mise.*.lock",
    "**/.tool-versions",
];

fn warm() -> String {
    workflow::read("cache-warm.yml")
}

/// The quoted items of the `paths:` list under `on.push`.
fn trigger_paths(text: &str) -> Vec<String> {
    let ls = lines(text);
    let on = block(&ls, "on", 0);
    let push = block(&on, "push", 2);
    block(&push, "paths", 4)[1..]
        .iter()
        .map(|l| {
            l.trim()
                .strip_prefix("- ")
                .unwrap_or_else(|| panic!("not a list item: {l}"))
                .trim_matches('\'')
                .to_owned()
        })
        .collect()
}

/// Whether `path` matches `glob`: `**/` is any directory prefix, none
/// included; `*` is any run of characters within one name.
fn matches(glob: &str, path: &str) -> bool {
    if let Some(rest) = glob.strip_prefix("**/") {
        let name = path.rsplit('/').next().unwrap();
        return name_matches(rest, name);
    }
    glob == path
}

fn name_matches(pat: &str, name: &str) -> bool {
    match pat.split_once('*') {
        None => pat == name,
        Some((pre, post)) => {
            name.len() >= pre.len() + post.len() && name.starts_with(pre) && name.ends_with(post)
        }
    }
}

#[test]
fn it_runs_only_on_a_push_to_master_that_changes_a_cache_key_input() {
    let text = warm();
    let ls = lines(&text);
    assert_eq!(children(&ls, "on", 0), ["push"]);
    let on = block(&ls, "on", 0);
    let push = block(&on, "push", 2);
    assert!(push.contains(&"    branches: [master]"), "{push:?}");
    let mut paths = trigger_paths(&text);
    paths.sort();
    let mut want = KEY_INPUTS.map(str::to_owned).to_vec();
    want.sort();
    assert_eq!(paths, want);
}

#[test]
fn every_tracked_file_hashed_into_a_cache_key_triggers_it() {
    let paths = trigger_paths(&warm());
    let o = Command::new("git")
        .args(["ls-files"])
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")))
        .output()
        .unwrap();
    assert!(o.status.success(), "{o:?}");
    let files = String::from_utf8(o.stdout).unwrap();
    let keyed: Vec<&str> = files
        .lines()
        .filter(|f| KEY_INPUTS.iter().any(|k| matches(k, f)))
        .collect();
    for f in [
        "Cargo.lock",
        "Cargo.toml",
        "bindings/ruby/Cargo.lock",
        "mise.toml",
    ] {
        assert!(keyed.contains(&f), "{f} isn't seen as keyed: {keyed:?}");
    }
    for f in keyed {
        assert!(
            paths.iter().any(|p| matches(p, f)),
            "{f} feeds a cache key but doesn't trigger the warm job"
        );
    }
}

/// The steps that decide what the caches hold and their keys: the
/// toolchains, mise and its Rubies, and the two caching actions.
fn cache_steps<'a>(job: &[&'a str]) -> Vec<Vec<&'a str>> {
    steps(job)
        .into_iter()
        .filter(|s| {
            matches!(
                field(s, "name"),
                Some("rustup (macOS)" | "Rust" | "Other Rubies")
            ) || field(s, "uses").is_some_and(|u| {
                [
                    "extractions/setup-just@",
                    "jdx/mise-action@",
                    "Swatinem/rust-cache@",
                ]
                .iter()
                .any(|a| u.starts_with(a))
            })
        })
        .map(|s| {
            s.into_iter()
                .filter(|l| !l.trim_start().starts_with("if:"))
                .collect()
        })
        .collect()
}

#[test]
fn its_caching_steps_are_the_check_jobs() {
    let ci = workflow::read("ci.yml");
    let ci_ls = lines(&ci);
    let check = block(&ci_ls, "check", 2);
    let text = warm();
    let ls = lines(&text);
    assert_eq!(children(&ls, "jobs", 0), ["warm"]);
    let job = block(&ls, "warm", 2);
    let want = cache_steps(&check);
    assert_eq!(want.len(), 6, "{want:?}");
    assert_eq!(cache_steps(&job), want);
    let os = "        os: [ubuntu-24.04, ubuntu-24.04-arm, macos-latest]";
    assert!(check.contains(&os) && job.contains(&os), "{job:?}");
    let shared = "          shared-key: gate";
    assert!(
        job.contains(&shared),
        "rust-cache's key isn't the job id's: {job:?}"
    );
}

#[test]
fn it_builds_and_runs_no_gate() {
    let text = warm();
    let ls = lines(&text);
    let job = block(&ls, "warm", 2);
    let last = steps(&job).pop().unwrap();
    assert_eq!(field(&last, "run"), Some("just cache-warm"), "{last:?}");
    for word in ["just gate", "just check", "just ts-check", "just rb-check"] {
        assert!(!text.contains(word), "it runs {word}");
    }
    let o = Command::new("just")
        .arg("--justfile")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("justfile"))
        .args(["--show", "cache-warm"])
        .output()
        .unwrap();
    assert!(o.status.success(), "{o:?}");
    let recipe = String::from_utf8(o.stdout).unwrap();
    for word in ["gate", "check", "test -", "clippy -- -D"] {
        assert!(!recipe.contains(&format!("just {word}")), "{recipe}");
    }
    assert!(recipe.contains("--no-run"), "{recipe}");
}

#[test]
fn it_reads_the_repo_and_nothing_more() {
    let text = warm();
    let ls = lines(&text);
    assert_eq!(children(&ls, "permissions", 0), ["contents"]);
    assert!(ls.contains(&"  contents: read"), "{ls:?}");
    for word in [
        "secrets.",
        "write",
        "self-hosted",
        "CHECKS_RUNNER",
        "pull_request",
    ] {
        assert!(!text.contains(word), "the workflow names {word}");
    }
    workflow::assert_pinned(&text);
}
