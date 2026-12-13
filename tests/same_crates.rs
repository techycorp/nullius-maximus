//! `scripts/release/same-crates`: each crate the manifest lists, packaged
//! again into a directory, has the sha256 artifact-check recorded for it,
//! and the manifest's crates are expected.txt's.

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

/// expected.txt listing the two crates and the npm package `crates()` names.
const EXPECTED: &str =
    "crates nmax-core {version}\ncrates nullius-maximus {version}\nnpm @techycorp/nmax {version}\n";

/// A manifest of `artifacts`, a packaged directory holding `files`, and
/// `EXPECTED` as expected.txt.
fn setup(artifacts: &[serde_json::Value], files: &[(&str, &str)]) -> tempfile::TempDir {
    let manifest =
        serde_json::json!({ "version": "0.6.0", "commit": COMMIT, "artifacts": artifacts });
    setup_raw(&manifest.to_string(), EXPECTED, files)
}

fn setup_raw(manifest: &str, expected: &str, files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("manifest.json"), manifest).unwrap();
    std::fs::write(dir.path().join("expected.txt"), expected).unwrap();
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
            .arg(dir.join("package"))
            .arg("--expected")
            .arg(dir.join("expected.txt")),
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
fn a_manifest_whose_crates_are_not_expected_txts_is_refused() {
    let expected = format!("{EXPECTED}crates nmax-html {{version}}\n")
        .replace("crates nullius-maximus {version}\n", "");
    let manifest =
        serde_json::json!({ "version": "0.6.0", "commit": COMMIT, "artifacts": crates() });
    let dir = setup_raw(
        &manifest.to_string(),
        &expected,
        &[(CORE, CORE_BYTES), (ROOT_CRATE, ROOT_BYTES)],
    );
    let out = same_crates(dir.path());
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    for line in [
        "expected.txt lists nmax-html-0.6.0.crate, which the manifest lacks",
        &format!("the manifest lists {ROOT_CRATE}, which expected.txt doesn't"),
    ] {
        assert!(text(&out).contains(line), "no {line:?} in {}", text(&out));
    }
}

#[test]
fn a_manifest_that_is_not_json_is_a_named_problem() {
    let dir = setup_raw("{", EXPECTED, &[(CORE, CORE_BYTES)]);
    let out = same_crates(dir.path());
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert!(
        text(&out).contains("manifest.json: not JSON"),
        "{}",
        text(&out)
    );
}

#[test]
fn a_manifest_without_version_or_artifacts_is_a_named_problem() {
    let dir = setup_raw("{\"version\": \"0.6.0\"}", EXPECTED, &[(CORE, CORE_BYTES)]);
    let out = same_crates(dir.path());
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert!(
        text(&out).contains("manifest.json: no version or artifacts"),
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
