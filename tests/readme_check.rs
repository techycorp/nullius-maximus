//! `scripts/readme-check`, an always-run check (`just gate-always` and CI's
//! `scope` job): refuses when a README that a tracked
//! [packaging file](../docs/glossary.md#packaging-file) names is missing
//! (`readme = "<path>"` in a Cargo.toml or pyproject.toml, a quoted
//! `README…` in a *.gemspec, each beside its packaging file, and a README
//! entry of the npm list, bindings/node/ts/package-files.txt, resolved from
//! bindings/node), naming each `<packaging file>: <path>`; exits 2 when a
//! tracked packaging file can't be read. A doc change runs no suite (ADR
//! 0004), so this keeps a docs-only change from dropping a README a package
//! ships.

mod common;

use std::path::Path;
use std::process::{Command, Output};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// `cmd` with no variable that points git at another repo, index or config,
/// as a git hook passes them down, and with neither the user's nor the
/// system's git config.
fn isolated(cmd: &mut Command) -> &mut Command {
    for v in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
        "GIT_OBJECT_DIRECTORY",
        "GIT_CONFIG",
        "GIT_CONFIG_PARAMETERS",
        "GIT_CONFIG_COUNT",
    ] {
        cmd.env_remove(v);
    }
    cmd.env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
}

fn git(dir: &Path, args: &[&str]) {
    let o = common::output_within(isolated(Command::new("git").args(args).current_dir(dir)));
    assert!(o.status.success(), "git {args:?}: {}", common::text(&o));
}

/// A git repo with `files` written and tracked.
fn repo(files: &[(&str, &str)]) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    git(d.path(), &["init", "-q"]);
    for (path, text) in files {
        let p = d.path().join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
        git(d.path(), &["add", path]);
    }
    d
}

fn check(dir: &Path) -> Output {
    common::output_within(isolated(
        Command::new(root().join("scripts/readme-check")).current_dir(dir),
    ))
}

const CARGO: &str = "[package]\nname = \"a\"\nreadme = \"README.md\"\n";
const CARGO_DOCS: &str = "[package]\nname = \"b\"\nreadme = \"docs/intro.md\"\n";
const PYPROJECT: &str = "[project]\nname = \"p\"\nreadme = \"README.md\"\n";
const GEMSPEC: &str = "Gem::Specification.new do |spec|\n  \
    spec.files = Dir[\"lib/**/*.rb\"] + [\"LICENSE\", \"README.md\"]\nend\n";

/// The npm package's committed file list: its paths are the package dir's,
/// bindings/node, as scripts/pack-check reads them.
const NPM_LIST: &str = "bindings/node/ts/package-files.txt";
const NPM_FILES: &str = "LICENSE\nREADME.md\nts/dist/index.js\n";

/// The packaging files every fixture below holds.
const PACKAGING_FILES: [(&str, &str); 5] = [
    ("Cargo.toml", CARGO),
    ("crates/b/Cargo.toml", CARGO_DOCS),
    ("py/pyproject.toml", PYPROJECT),
    ("rb/x.gemspec", GEMSPEC),
    (NPM_LIST, NPM_FILES),
];

#[test]
fn every_named_readme_present_passes() {
    let mut files = PACKAGING_FILES.to_vec();
    files.extend([
        ("README.md", "r\n"),
        ("crates/b/docs/intro.md", "r\n"),
        ("py/README.md", "r\n"),
        ("rb/README.md", "r\n"),
        ("bindings/node/README.md", "r\n"),
    ]);
    let d = repo(&files);
    let o = check(d.path());
    assert_eq!(o.status.code(), Some(0), "{}", common::text(&o));
    assert_eq!(common::text(&o), "");
}

#[test]
fn each_missing_readme_is_named_by_its_packaging_file() {
    let d = repo(&PACKAGING_FILES);
    let o = check(d.path());
    assert_eq!(o.status.code(), Some(1), "{}", common::text(&o));
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(
        err.lines().next(),
        Some("readme-check: a README a packaging file names is missing:"),
        "{err}"
    );
    for want in [
        "Cargo.toml: README.md",
        "crates/b/Cargo.toml: docs/intro.md",
        "py/pyproject.toml: README.md",
        "rb/x.gemspec: README.md",
        "bindings/node/ts/package-files.txt: README.md",
    ] {
        assert!(
            err.lines().any(|l| l.trim() == want),
            "stderr doesn't name {want}:\n{err}"
        );
    }
}

/// `--list` prints each README a packaging file names by its path from the repo
/// root, one a line, present or not, and checks nothing: workflow-check's
/// rule 19 reads it.
#[test]
fn list_prints_each_named_readme_by_its_repo_path() {
    let d = repo(&PACKAGING_FILES);
    let o = common::output_within(isolated(
        Command::new(root().join("scripts/readme-check"))
            .arg("--list")
            .current_dir(d.path()),
    ));
    assert_eq!(o.status.code(), Some(0), "{}", common::text(&o));
    let mut got: Vec<String> = String::from_utf8_lossy(&o.stdout)
        .lines()
        .map(str::to_string)
        .collect();
    got.sort();
    assert_eq!(
        got,
        [
            "README.md",
            "bindings/node/README.md",
            "crates/b/docs/intro.md",
            "py/README.md",
            "rb/README.md",
        ]
    );
    assert_eq!(String::from_utf8_lossy(&o.stderr), "");
}

/// A README counts only beside its own packaging file: the root's doesn't
/// stand in for a crate's.
#[test]
fn a_readme_is_looked_for_beside_its_packaging_file() {
    let d = repo(&[
        ("Cargo.toml", CARGO),
        ("README.md", "r\n"),
        ("crates/a/Cargo.toml", CARGO),
    ]);
    let o = check(d.path());
    assert_eq!(o.status.code(), Some(1), "{}", common::text(&o));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(
        err.lines()
            .any(|l| l.trim() == "crates/a/Cargo.toml: README.md"),
        "{err}"
    );
    assert!(
        !err.lines().any(|l| l.trim() == "Cargo.toml: README.md"),
        "{err}"
    );
}

/// The npm list's README is the package dir's, bindings/node/README.md, as
/// scripts/pack-check resolves the list: one beside the list doesn't count,
/// and only its README entries are checked.
#[test]
fn the_npm_lists_readme_is_the_package_dirs() {
    let d = repo(&[(NPM_LIST, NPM_FILES), ("bindings/node/ts/README.md", "r\n")]);
    let o = check(d.path());
    assert_eq!(o.status.code(), Some(1), "{}", common::text(&o));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(
        err.lines()
            .any(|l| l.trim() == "bindings/node/ts/package-files.txt: README.md"),
        "{err}"
    );
    assert!(
        !err.contains("LICENSE") && !err.contains("ts/dist"),
        "{err}"
    );
    let d = repo(&[(NPM_LIST, NPM_FILES), ("bindings/node/README.md", "r\n")]);
    let o = check(d.path());
    assert_eq!(o.status.code(), Some(0), "{}", common::text(&o));
}

/// Deleted from the working tree but still tracked (a change not yet
/// committed) counts as missing.
#[test]
fn a_readme_deleted_from_the_working_tree_is_missing() {
    let d = repo(&[("Cargo.toml", CARGO), ("README.md", "r\n")]);
    std::fs::remove_file(d.path().join("README.md")).unwrap();
    let o = check(d.path());
    assert_eq!(o.status.code(), Some(1), "{}", common::text(&o));
    assert!(
        common::text(&o).contains("Cargo.toml: README.md"),
        "{}",
        common::text(&o)
    );
}

/// A tracked packaging file deleted from the working tree, which the gate
/// checks, fails the check, naming it, rather than passing with nothing read.
#[test]
fn a_tracked_packaging_file_deleted_from_the_working_tree_fails() {
    for (gone, _) in PACKAGING_FILES {
        let d = repo(&PACKAGING_FILES);
        std::fs::remove_file(d.path().join(gone)).unwrap();
        let o = check(d.path());
        assert_eq!(o.status.code(), Some(2), "{gone}: {}", common::text(&o));
        let err = String::from_utf8_lossy(&o.stderr);
        let want = format!("readme-check: can't read {gone}");
        assert!(err.lines().any(|l| l == want), "{want}:\n{err}");
    }
}

/// A tracked packaging file that can't be read (here, a directory in the
/// working tree) fails the check, naming it.
#[test]
fn an_unreadable_tracked_packaging_file_fails() {
    let d = repo(&[("Cargo.toml", CARGO), ("README.md", "r\n")]);
    std::fs::remove_file(d.path().join("Cargo.toml")).unwrap();
    std::fs::create_dir(d.path().join("Cargo.toml")).unwrap();
    let o = check(d.path());
    assert_eq!(o.status.code(), Some(2), "{}", common::text(&o));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(
        err.lines()
            .any(|l| l == "readme-check: can't read Cargo.toml"),
        "{err}"
    );
}

/// Only tracked packaging files are read: cargo's own unpacked copies under
/// target/ and other untracked files are not the repo's.
#[test]
fn an_untracked_packaging_file_is_not_read() {
    let d = repo(&[("Cargo.toml", CARGO), ("README.md", "r\n")]);
    let stray = d.path().join("target/package/x/Cargo.toml");
    std::fs::create_dir_all(stray.parent().unwrap()).unwrap();
    std::fs::write(stray, CARGO).unwrap();
    let o = check(d.path());
    assert_eq!(o.status.code(), Some(0), "{}", common::text(&o));
}

#[test]
fn a_run_from_a_subdirectory_checks_the_whole_repo() {
    let d = repo(&[("Cargo.toml", CARGO), ("crates/b/Cargo.toml", CARGO_DOCS)]);
    let o = check(&d.path().join("crates/b"));
    assert_eq!(o.status.code(), Some(1), "{}", common::text(&o));
    let err = String::from_utf8_lossy(&o.stderr);
    for want in [
        "Cargo.toml: README.md",
        "crates/b/Cargo.toml: docs/intro.md",
    ] {
        assert!(err.lines().any(|l| l.trim() == want), "{want}:\n{err}");
    }
}

#[test]
fn outside_a_git_repo_it_fails_and_says_so() {
    let d = tempfile::tempdir().unwrap();
    let o = check(d.path());
    assert_eq!(o.status.code(), Some(2), "{}", common::text(&o));
    assert!(
        common::text(&o).contains("readme-check"),
        "{}",
        common::text(&o)
    );
}

/// A git that can't list the tracked files (here, a corrupt index) fails
/// the check instead of passing it with nothing read.
#[test]
fn a_git_failure_fails_the_check() {
    let d = repo(&[("Cargo.toml", CARGO)]);
    std::fs::write(d.path().join(".git/index"), "not an index").unwrap();
    let o = check(d.path());
    assert_eq!(o.status.code(), Some(2), "{}", common::text(&o));
    assert!(
        common::text(&o).contains("readme-check: git ls-files failed"),
        "{}",
        common::text(&o)
    );
}

/// Every tracked file of a kind the script reads (a Cargo.toml, a
/// pyproject.toml, a *.gemspec, the npm list) whose text mentions a README
/// (`readme`, any case), with its text.
fn readme_packaging_files() -> Vec<(String, String)> {
    let o = common::output_within(isolated(
        Command::new("git").args(["ls-files"]).current_dir(root()),
    ));
    assert!(o.status.success(), "git ls-files: {}", common::text(&o));
    String::from_utf8(o.stdout)
        .unwrap()
        .lines()
        .filter(|f| {
            let name = f.rsplit('/').next().unwrap();
            name == "Cargo.toml"
                || name == "pyproject.toml"
                || name.ends_with(".gemspec")
                || *f == NPM_LIST
        })
        .map(|f| {
            let text = std::fs::read_to_string(root().join(f)).unwrap();
            (f.to_owned(), text)
        })
        .filter(|(_, text)| text.to_lowercase().contains("readme"))
        .collect()
}

/// Each of this repo's packaging files that mentions a README, copied as it
/// is into a repo without the READMEs, is read: the script names a missing
/// README for every one, so a packaging file that drifts to a form the
/// script doesn't read fails here.
#[test]
fn every_repo_packaging_file_that_mentions_a_readme_is_read() {
    let packaging_files = readme_packaging_files();
    let names: Vec<&str> = packaging_files.iter().map(|(p, _)| p.as_str()).collect();
    for kind in [
        "Cargo.toml",
        "crates/nmax/Cargo.toml",
        "bindings/python/pyproject.toml",
        "bindings/ruby/nmax.gemspec",
        NPM_LIST,
    ] {
        assert!(names.contains(&kind), "{kind} not found: {names:?}");
    }
    let files: Vec<(&str, &str)> = packaging_files
        .iter()
        .map(|(p, t)| (p.as_str(), t.as_str()))
        .collect();
    let d = repo(&files);
    let o = check(d.path());
    assert_eq!(o.status.code(), Some(1), "{}", common::text(&o));
    let err = String::from_utf8_lossy(&o.stderr);
    for p in names {
        let read = format!("{p}: ");
        assert!(
            err.lines().any(|l| l.starts_with(&read)),
            "{p} wasn't read:\n{err}"
        );
    }
}

/// Every README this repo's packaging files name exists: with
/// `every_repo_packaging_file_that_mentions_a_readme_is_read`, each one is
/// checked.
#[test]
fn this_repo_passes() {
    let o = check(root());
    assert_eq!(o.status.code(), Some(0), "{}", common::text(&o));
    assert_eq!(common::text(&o), "");
}

/// `just gate-always`, the always-run checks every gate runs first, runs it,
/// as a timed step (`gate_step <name> scripts/readme-check`).
#[test]
fn the_always_run_checks_run_it() {
    let o = common::output_within(
        Command::new("just")
            .arg("--justfile")
            .arg(root().join("justfile"))
            .args(["--show", "gate-always"])
            .current_dir(root()),
    );
    assert!(o.status.success(), "{}", common::text(&o));
    let recipe = String::from_utf8_lossy(&o.stdout);
    assert!(
        recipe.lines().any(|l| {
            let words: Vec<&str> = l.split_whitespace().collect();
            matches!(words[..], ["gate_step", _, "scripts/readme-check"])
        }),
        "{recipe}"
    );
}
