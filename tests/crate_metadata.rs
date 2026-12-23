//! The seven crates published to crates.io carry what the registry shows and
//! needs (P2's plan, 2.2): publishing allowed, a description, the repository,
//! their own README; the bindings' crates, nmax-negative and nmax-test-support stay unpublished.
//! Read through `cargo metadata`, so what cargo itself resolves is checked.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

const REPOSITORY: &str = "https://github.com/techycorp/nullius-maximus";

const PUBLISHED: [&str; 7] = [
    "nmax-core",
    "nmax-html",
    "nmax-fetch",
    "nmax-source",
    "nmax-macros",
    "nmax",
    "nullius-maximus",
];

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// Each package of the workspace at `dir`, as `cargo metadata --no-deps` gives it.
fn packages(dir: &Path) -> Vec<serde_json::Value> {
    let out = common::output_within(
        Command::new("cargo")
            .args([
                "metadata",
                "--no-deps",
                "--format-version",
                "1",
                "--offline",
            ])
            .current_dir(dir),
    );
    assert!(
        out.status.success(),
        "cargo metadata: {}",
        common::text(&out)
    );
    let meta: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    meta["packages"].as_array().expect("packages").clone()
}

fn named<'a>(all: &'a [serde_json::Value], name: &str) -> &'a serde_json::Value {
    let found: Vec<_> = all.iter().filter(|p| p["name"] == name).collect();
    assert_eq!(found.len(), 1, "packages named {name}");
    found[0]
}

fn manifest_dir(p: &serde_json::Value) -> PathBuf {
    Path::new(p["manifest_path"].as_str().unwrap())
        .parent()
        .unwrap()
        .to_path_buf()
}

#[test]
fn each_published_crate_allows_publishing_and_states_its_description_repository_and_readme() {
    let all = packages(root());
    for name in PUBLISHED {
        let p = named(&all, name);
        assert_eq!(p["publish"], serde_json::Value::Null, "{name}: publish");
        let description = p["description"].as_str().unwrap_or_default();
        assert!(!description.trim().is_empty(), "{name}: no description");
        assert_eq!(p["repository"], REPOSITORY, "{name}: repository");
        // cargo metadata gives the readme as the manifest states it.
        assert_eq!(p["readme"], "README.md", "{name}: readme");
        assert!(
            manifest_dir(p).join("README.md").is_file(),
            "{name}: no README.md"
        );
    }
}

#[test]
fn the_bindings_crates_and_the_test_only_crates_stay_unpublished() {
    let all = packages(root());
    for name in ["nmax-negative", "nmax-test-support", "nmax-node", "nmax-py"] {
        assert_eq!(
            named(&all, name)["publish"],
            serde_json::json!([]),
            "{name}: publish"
        );
    }
    let ruby = packages(&root().join("bindings/ruby"));
    assert_eq!(ruby.len(), 2, "the Ruby workspace's packages");
    for p in &ruby {
        assert_eq!(
            p["publish"],
            serde_json::json!([]),
            "{}: publish",
            p["name"]
        );
    }
}
