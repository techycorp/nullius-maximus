//! `scripts/notices-check`: a THIRD-PARTY-NOTICES file names exactly the
//! crates of its package's graph (P2's plan, 2.7): normal and build
//! dependencies, on every target, and no dev-dependency or dependency under
//! `cfg(any())` (true on no target; serde names serde_derive that way). The file is
//! cargo-about's output (`just notices`); the graph is `cargo tree`'s. Runs on
//! a fixture workspace of path crates, so the check is seen to name a crate
//! the file lacks, a crate the graph doesn't hold, an empty file, and text a
//! template escaped as HTML (handlebars' `{{text}}` writes `&quot;` for `"`).

mod common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// `a` depends on `b`, which build-depends on `d`, and on `g`, which depends
/// on `d` too; `d` depends on `h`, so cargo tree prints `d`'s second
/// appearance marked `(*)`, without its children; `a`
/// depends on `e` on Windows only, on `f` under `cfg(any())`, and
/// dev-depends on `c`.
const CRATES: &[(&str, &str)] = &[
    (
        "a",
        "[dependencies]\nb = { path = \"../b\" }\ng = { path = \"../g\" }\n\
         [target.'cfg(windows)'.dependencies]\ne = { path = \"../e\" }\n\
         [target.'cfg(any())'.dependencies]\nf = { path = \"../f\" }\n\
         [dev-dependencies]\nc = { path = \"../c\" }\n",
    ),
    ("b", "[build-dependencies]\nd = { path = \"../d\" }\n"),
    ("c", ""),
    ("d", "[dependencies]\nh = { path = \"../h\" }\n"),
    ("e", ""),
    ("f", ""),
    ("g", "[dependencies]\nd = { path = \"../d\" }\n"),
    ("h", ""),
];

const GOOD: &str = "Third-party software\n- a 0.1.0\n- b 0.1.0\n- d 0.1.0\n- e 0.1.0\n- g 0.1.0\n- h 0.1.0\n\"License\" means\n";

fn fixture(name: &str, notices: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("notices-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    for (krate, deps) in CRATES {
        let at = dir.join(krate);
        std::fs::create_dir_all(at.join("src")).unwrap();
        std::fs::write(
            at.join("Cargo.toml"),
            format!(
                "[package]\nname = \"{krate}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n{deps}"
            ),
        )
        .unwrap();
        std::fs::write(at.join("src/lib.rs"), "").unwrap();
    }
    std::fs::write(
        dir.join("Cargo.toml"),
        "[workspace]\nresolver = \"3\"\nmembers = [\"a\", \"b\", \"c\", \"d\", \"e\", \"f\", \"g\", \"h\"]\n",
    )
    .unwrap();
    std::fs::write(dir.join("THIRD-PARTY-NOTICES"), notices).unwrap();
    dir
}

fn check(dir: &Path) -> Output {
    common::output_within(
        Command::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/notices-check"))
            .arg(dir.join("a/Cargo.toml"))
            .arg("a")
            .arg(dir.join("THIRD-PARTY-NOTICES")),
    )
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn refused(name: &str, notices: &str, named: &str) {
    let out = check(&fixture(name, notices));
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert_eq!(stderr(&out), format!("{named}\n"));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "");
}

#[test]
fn notices_check_must_pass_a_file_naming_the_normal_build_and_every_target_dependency() {
    let out = check(&fixture("good", GOOD));
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "notices-check: ok (a: 6 crates, as THIRD-PARTY-NOTICES lists)\n"
    );
    assert_eq!(stderr(&out), "");
}

#[test]
fn notices_check_must_name_a_crate_of_the_graph_the_file_lacks() {
    refused(
        "lacks",
        &GOOD.replace("- d 0.1.0\n", ""),
        "notices-check: THIRD-PARTY-NOTICES lacks d 0.1.0, in a's graph",
    );
}

#[test]
fn notices_check_must_name_a_dev_dependency_the_file_lists() {
    refused(
        "dev",
        &format!("{GOOD}- c 0.1.0\n"),
        "notices-check: THIRD-PARTY-NOTICES lists c 0.1.0, which isn't in a's graph",
    );
}

#[test]
fn notices_check_must_refuse_a_file_that_names_no_crate() {
    refused(
        "empty",
        "Third-party software\n",
        "notices-check: THIRD-PARTY-NOTICES lists no crates",
    );
}

#[test]
fn notices_check_must_refuse_text_escaped_as_html() {
    refused(
        "escaped",
        &GOOD.replace("\"License\"", "&quot;License&quot;"),
        "notices-check: THIRD-PARTY-NOTICES holds HTML-escaped text (&quot;); \
         about.hbs must use {{{...}}}",
    );
}
