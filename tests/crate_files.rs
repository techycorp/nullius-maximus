//! `scripts/crate-files-check`: the files `cargo package --list` would put in
//! a crate's `.crate` must equal its committed list exactly (P2's plan, 2.2),
//! as `scripts/pack-check` does for the npm package. Runs on a small fixture
//! crate, so the check is seen to refuse a file the list lacks and a listed
//! file that wouldn't ship.

mod common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The fixture's files, as `cargo package --list` gives them outside git.
const LIST: &str = "Cargo.lock\nCargo.toml\nCargo.toml.orig\nsrc/lib.rs\n";

fn fixture(name: &str, extra: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("crate-files-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    // Its own [workspace], so cargo doesn't take it for a member of the repo's.
    std::fs::write(
        dir.join("Cargo.toml"),
        format!(
            "[package]\nname = \"fixture\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\
             license = \"MIT\"\ndescription = \"a fixture\"\n{extra}\n[workspace]\n"
        ),
    )
    .unwrap();
    std::fs::write(dir.join("src/lib.rs"), "pub fn a() {}\n").unwrap();
    std::fs::write(dir.join("tests/t.rs"), "#[test]\nfn t() {}\n").unwrap();
    std::fs::write(dir.join("package-files.txt"), LIST).unwrap();
    dir
}

fn check(dir: &Path) -> Output {
    common::output_within(
        Command::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/crate-files-check"))
            .arg(dir.join("Cargo.toml"))
            .arg(dir.join("package-files.txt")),
    )
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn crate_files_check_must_pass_when_the_listing_equals_the_list() {
    let out = check(&fixture(
        "equal",
        "exclude = [\"tests/\", \"package-files.txt\"]",
    ));
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "crate-files-check: ok (4 files, as package-files.txt lists)\n"
    );
    assert_eq!(stderr(&out), "");
}

#[test]
fn crate_files_check_must_refuse_a_file_the_list_lacks_naming_it() {
    let out = check(&fixture("widened", "exclude = [\"package-files.txt\"]"));
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert_eq!(
        stderr(&out),
        "crate-files-check: would publish tests/t.rs, which package-files.txt doesn't list\n"
    );
}

#[test]
fn crate_files_check_must_refuse_a_listed_file_that_would_not_ship_naming_it() {
    let out = check(&fixture("narrowed", "include = [\"Cargo.toml\"]"));
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert_eq!(
        stderr(&out),
        "crate-files-check: package-files.txt lists src/lib.rs, which wouldn't be published\n"
    );
}
