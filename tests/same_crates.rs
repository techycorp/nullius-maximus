//! `scripts/release/same-crates`: each crate the manifest lists, packaged
//! again into a directory, has the sha256 artifact-check recorded for it.

mod common;

use std::path::Path;
use std::process::{Command, Output};

use common::{output_within, text};

const CORE: &str = "nmax-core-0.6.0.crate";
const ROOT_CRATE: &str = "nullius-maximus-0.6.0.crate";
const CORE_BYTES: &str = "nmax-core crate bytes";
const ROOT_BYTES: &str = "nullius-maximus crate bytes";
const CORE_SHA: &str = "86e4aac2082befc9ca98b3f4cff92ad01dde2306a1c6607eae54b180dea87605";
const ROOT_SHA: &str = "0f6a57638f2cc8616423660118ea12351e390cf81a4618d2f25dc9c30386486e";
const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

fn entry(registry: &str, name: &str, file: &str, sha256: &str) -> serde_json::Value {
    serde_json::json!({
        "registry": registry, "name": name, "version": "0.6.0", "key": null,
        "file": file, "sha256": sha256,
    })
}

fn crates() -> Vec<serde_json::Value> {
    vec![
        entry("crates", "nmax-core", CORE, CORE_SHA),
        entry("crates", "nullius-maximus", ROOT_CRATE, ROOT_SHA),
        // Another registry's artifact, absent from the packaged directory.
        entry(
            "npm",
            "@techycorp/nmax",
            "techycorp-nmax-0.6.0.tgz",
            CORE_SHA,
        ),
    ]
}

/// A manifest of `artifacts` and a packaged directory holding `files`.
fn setup(artifacts: &[serde_json::Value], files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let manifest =
        serde_json::json!({ "version": "0.6.0", "commit": COMMIT, "artifacts": artifacts });
    std::fs::write(dir.path().join("manifest.json"), manifest.to_string()).unwrap();
    std::fs::create_dir(dir.path().join("package")).unwrap();
    for (file, bytes) in files {
        std::fs::write(dir.path().join("package").join(file), bytes).unwrap();
    }
    dir
}

fn same_crates(dir: &Path) -> Output {
    output_within(
        Command::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/release/same-crates"))
            .arg(dir.join("manifest.json"))
            .arg(dir.join("package")),
    )
}

#[test]
fn crates_packaged_with_the_checked_bytes_pass() {
    let dir = setup(&crates(), &[(CORE, CORE_BYTES), (ROOT_CRATE, ROOT_BYTES)]);
    let out = same_crates(dir.path());
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(
        text(&out).contains("same-crates: 2 crates have the checked sha256"),
        "{}",
        text(&out)
    );
}

#[test]
fn a_crate_packaged_with_other_bytes_is_refused() {
    let dir = setup(&crates(), &[(CORE, CORE_BYTES), (ROOT_CRATE, CORE_BYTES)]);
    let out = same_crates(dir.path());
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert!(
        text(&out).contains(&format!(
            "{ROOT_CRATE}: packaged with sha256 {CORE_SHA}, not the checked {ROOT_SHA}"
        )),
        "{}",
        text(&out)
    );
}

#[test]
fn a_crate_not_packaged_is_refused() {
    let dir = setup(&crates(), &[(CORE, CORE_BYTES)]);
    let out = same_crates(dir.path());
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert!(
        text(&out).contains(&format!("{ROOT_CRATE}: not packaged")),
        "{}",
        text(&out)
    );
}

#[test]
fn a_manifest_listing_no_crate_is_refused() {
    let dir = setup(&crates()[2..], &[(CORE, CORE_BYTES)]);
    let out = same_crates(dir.path());
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert!(
        text(&out).contains("the manifest lists no crate"),
        "{}",
        text(&out)
    );
}

#[test]
fn a_call_without_its_two_paths_is_a_usage_error() {
    let out = output_within(&mut Command::new(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/release/same-crates"),
    ));
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
    assert!(text(&out).contains("usage: same-crates"), "{}", text(&out));
}
