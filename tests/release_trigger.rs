//! scripts/release/release-trigger: whether a pull request's changed paths
//! run the release dry run, by release.yml's `on.pull_request.paths`
//! (docs/decisions/0005-release-dry-run-on-release-inputs.md). The matcher
//! takes only the pattern forms GitHub's docs quote (scripts/release/trigger.ts);
//! the last matching pattern decides.

mod common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::{output_within, text};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn trigger(workflow: &Path, paths: &[&str]) -> Output {
    output_within(
        Command::new(root().join("scripts/release/release-trigger"))
            .arg("--workflow")
            .arg(workflow)
            .arg("--paths")
            .args(paths),
    )
}

/// A workflow whose pull_request paths filter is `patterns`, in a temp dir.
fn workflow(patterns: &[&str]) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("release.yml");
    let list: String = patterns
        .iter()
        .map(|p| format!("      - \"{p}\"\n"))
        .collect();
    std::fs::write(
        &file,
        format!("on:\n  workflow_dispatch:\n  pull_request:\n    paths:\n{list}jobs:\n  a:\n    runs-on: ubuntu-24.04\n"),
    )
    .unwrap();
    (dir, file)
}

/// Every row whose verdict isn't the one expected, as `paths: got, want`.
fn mismatches(file: &Path, rows: &[(&[&str], &str)]) -> Vec<String> {
    rows.iter()
        .filter_map(|(paths, want)| {
            let out = trigger(file, paths);
            let got = String::from_utf8_lossy(&out.stdout).trim().to_string();
            (!out.status.success() || got != *want)
                .then(|| format!("{paths:?}: got {:?}, want {want}", text(&out)))
        })
        .collect()
}

const FIXTURE: &[&str] = &[
    "**",
    "!**.md",
    "CHANGELOG.md",
    "!docs/**",
    "!scripts/gate-scope",
    "!tests/**",
    "tests/keep.txt",
    "!bindings/**",
    "bindings/keep/**",
];

/// Each form, from GitHub's "Patterns to match file paths": `**` matches
/// any path, slashes and dot paths included; `!**.md` drops every `.md`
/// file; `!docs/**` everything under docs/, and `bindings/keep/**` keeps
/// everything under that dir again; `!<path>` drops that one path, not a
/// path ending in it; a later pattern overrides an earlier one, either
/// way; a change set runs when any path in it is kept, and an empty one
/// doesn't.
#[test]
fn the_last_matching_pattern_decides_each_path() {
    let (_dir, file) = workflow(FIXTURE);
    let rows: &[(&[&str], &str)] = &[
        (&["src/lib.rs"], "run"),
        (&["all/the/files.txt"], "run"),
        (&[".github/workflows/release.yml"], "run"),
        (&["README.md"], "skip"),
        (&["bindings/node/README.md"], "skip"),
        (&["CHANGELOG.md"], "run"),
        (&["bindings/CHANGELOG.md"], "skip"),
        (&["docs/a/b.txt"], "skip"),
        (&["docsx/a.txt"], "run"),
        (&["scripts/gate-scope"], "skip"),
        (&["scripts/release/gate-scope"], "run"),
        (&["scripts/new-thing"], "run"),
        (&["tests/x.rs"], "skip"),
        (&["tests/keep.txt"], "run"),
        (&["docs/a.md", "scripts/gate-scope"], "skip"),
        (&["docs/a.md", "src/lib.rs"], "run"),
        (&["bindings/node/src/lib.rs"], "skip"),
        (&["bindings/keep/a.rb"], "run"),
        (&["bindings/keepx/a.rb"], "skip"),
        (&[], "skip"),
    ];
    let bad = mismatches(&file, rows);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A path whose segments hold `[...]` and `*`, from GitHub's "Filter
/// pattern cheat sheet": `[]` "Matches one alphanumeric character listed in
/// the brackets or included in ranges", `*` "Matches zero or more
/// characters, but does not match the `/` character". So a class matches
/// one character it lists, `*` doesn't cross a slash, and the whole path
/// must match, from the root; negated or not.
#[test]
fn a_glob_path_matches_a_listed_character_and_a_star_within_one_segment() {
    let (_dir, file) = workflow(&["**", "!**.md", "pkg/[Ll][Ii]*.md", "!out/[a-c0-1]*"]);
    let rows: &[(&[&str], &str)] = &[
        (&["pkg/LICENSE.md"], "run"),
        (&["pkg/license.md"], "run"),
        (&["pkg/lI.md"], "run"),
        (&["pkg/LICENSE.x.md"], "run"),
        (&["pkg/XI.md"], "skip"),
        (&["pkg/i.md"], "skip"),
        (&["pkg/sub/LICENSE.md"], "skip"),
        (&["pkg/LI/x.md"], "skip"),
        (&["xpkg/LICENSE.md"], "skip"),
        (&["out/b.txt"], "skip"),
        (&["out/1"], "skip"),
        (&["out/B.txt"], "run"),
        (&["out/d.txt"], "run"),
        (&["out/a/x.txt"], "run"),
    ];
    let bad = mismatches(&file, rows);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

fn release_yml() -> PathBuf {
    root().join(".github/workflows/release.yml")
}

/// tests/fixtures/release-trigger/pushes.txt: each push's header
/// (`== <sha> #<pr> <branch> <run|skip>`) and its changed paths.
fn pushes() -> Vec<(String, String, Vec<String>)> {
    let text =
        std::fs::read_to_string(root().join("tests/fixtures/release-trigger/pushes.txt")).unwrap();
    let lines: Vec<&str> = text.lines().filter(|l| !l.starts_with('#')).collect();
    lines
        .split(|l| l.starts_with("== "))
        .skip(1)
        .zip(lines.iter().filter(|l| l.starts_with("== ")))
        .map(|(files, header)| {
            let want = header.rsplit(' ').next().unwrap().to_string();
            let files = files.iter().map(|f| f.to_string()).collect();
            (header.to_string(), want, files)
        })
        .collect()
}

/// The 17 pushes from 2408979 to 4c3ca88 (20:03Z 12-18 to 04:13Z 12-19
/// UTC), then #34's three later pushes and #36's one, as GitHub compared
/// each (the PR's whole three-dot diff): only #30, which changed the
/// release, runs the dry run; the doc, test and gate-script PRs don't, nor
/// #36, which changed only READMEs the packages name.
#[test]
fn of_the_replayed_pushes_only_those_changing_a_release_input_run_the_dry_run() {
    let pushes = pushes();
    assert_eq!(pushes.len(), 21, "{pushes:?}");
    let bad: Vec<String> = pushes
        .iter()
        .filter_map(|(header, want, files)| {
            let paths: Vec<&str> = files.iter().map(String::as_str).collect();
            let wrong = mismatches(&release_yml(), &[(&paths, want.as_str())]);
            (!wrong.is_empty()).then(|| format!("{header}: {}", wrong.join("; ")))
        })
        .collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// What the release reads runs the dry run, one changed path at a time: the
/// workflow, the packages' Cargo.toml, package.json and pyproject.toml, the
/// locks, the toolchain, every package's sources, the build and release
/// scripts, the version's changelog, any path the filter doesn't name (a new
/// script, a new top-level file), and Markdown in a dir whose files ship: the
/// crates (their Cargo.toml files exclude only tests/
/// and package-files.txt), the root crate's src/ (its `include`), the
/// wheel's python-source package, the npm package's ts/dist/ (its `files`),
/// the npm platform packages (npm packs a package root's README whatever
/// `files` says), the gem's exe/ (`Dir["exe/*"]`), and the npm package
/// root's copying, license and licence `.md` files in any letter case,
/// `<name>.<more>.md` too (npm packs a root's copying, license and licence
/// files whatever `files` says, matching case-insensitively).
#[test]
fn a_change_to_a_release_input_runs_the_dry_run() {
    let inputs = [
        ".github/workflows/release.yml",
        "CHANGELOG.md",
        "Cargo.toml",
        "Cargo.lock",
        "mise.toml",
        "mise.lock",
        "rust-toolchain.toml",
        "package-files.txt",
        "LICENSE",
        "THIRD-PARTY-NOTICES",
        "release/expected.txt",
        "src/lib.rs",
        "crates/nmax-core/src/lib.rs",
        "crates/nmax/Cargo.toml",
        "bindings/node/package.json",
        "bindings/node/src/lib.rs",
        "bindings/python/pyproject.toml",
        "bindings/ruby/lib/nmax/rspec.rb",
        "bindings/ruby/Rakefile",
        "bindings/ruby/ext/nmax/extconf.rb",
        "scripts/build-addon.mjs",
        "scripts/addon-build.mjs",
        "scripts/build-wheel",
        "scripts/npm-assemble.mjs",
        "scripts/path-check",
        "scripts/remap-rustflags",
        "scripts/version-check",
        "scripts/release/artifact-check",
        "scripts/release/trigger.ts",
        "scripts/new-thing",
        "new-top-level-file.txt",
        "crates/nmax-core/NOTES.md",
        "src/NOTES.md",
        "bindings/python/src/nmax/NOTES.md",
        "bindings/node/ts/dist/NOTES.md",
        "bindings/node/npm/linux-x64-gnu/README.md",
        "bindings/ruby/exe/NOTES.md",
        "bindings/node/LICENSE.md",
        "bindings/node/LICENCE.md",
        "bindings/node/COPYING.md",
        "bindings/node/license.md",
        "bindings/node/Licence.notes.md",
    ];
    let rows: Vec<(&[&str], &str)> = inputs
        .iter()
        .map(|p| (std::slice::from_ref(p), "run"))
        .collect();
    let bad = mismatches(&release_yml(), &rows);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The other workflows, which the release never reads, skip the dry run:
/// the gate's, the cache warm and the weekly slow tiers (ADR 0008, fast
/// local gate).
#[test]
fn a_change_to_another_workflow_skips_the_dry_run() {
    let rows: Vec<(&[&str], &str)> = [
        ".github/workflows/ci.yml",
        ".github/workflows/cache-warm.yml",
        ".github/workflows/slow-tiers.yml",
    ]
    .iter()
    .map(|p| (std::slice::from_ref(p), "skip"))
    .collect();
    let bad = mismatches(&release_yml(), &rows);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The import check, a gate-only script like its siblings, skips the dry run.
#[test]
fn a_change_to_the_import_check_skips_the_dry_run() {
    let bad = mismatches(&release_yml(), &[(&["scripts/imports-check"], "skip")]);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A README a packaging file names skips the dry run, in a dir whose
/// files ship too (ADR 0005): scripts/readme-check, run on every pull
/// request, refuses its removal, and its content changes no shipped file
/// list. Each one `scripts/readme-check --list` prints for this repo, so a
/// new package's README is dropped with it; a crate's other Markdown runs
/// (crates/nmax-core/NOTES.md, above).
#[test]
fn a_readme_a_package_names_skips_the_dry_run() {
    let out = output_within(
        Command::new(root().join("scripts/readme-check"))
            .arg("--list")
            .current_dir(root()),
    );
    assert!(out.status.success(), "{}", text(&out));
    let listed = String::from_utf8_lossy(&out.stdout).to_string();
    let readmes: Vec<&str> = listed.lines().collect();
    assert!(
        readmes.contains(&"crates/nmax-core/README.md"),
        "{readmes:?}"
    );
    let rows: Vec<(&[&str], &str)> = readmes
        .iter()
        .map(|p| (std::slice::from_ref(p), "skip"))
        .collect();
    let bad = mismatches(&release_yml(), &rows);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A pattern outside the quoted forms is refused, so the matcher can't
/// read it differently from GitHub: `*` at a segment's start or doubled
/// but as `**` or `<dir>/**`, `?`, a class of anything but letters, digits
/// and upward ranges, and `**/`. `[!]<dir>/**` is one of the forms, kept or
/// dropped, and so is a glob path (`x[ab]*`).
#[test]
fn a_pattern_outside_the_quoted_forms_is_refused() {
    for pattern in [
        "src/*.rs",
        "!scripts/*",
        "**/README.md",
        "!**/*.md",
        "a?b",
        "!x[^ab]",
        "x[a-]",
        "x[z-a]",
        "x[]",
        "x[a**",
        "x**y",
        "x[ab]/../y*",
        "docs/**/x",
        "!src/**/x",
        "*",
    ] {
        let (_dir, file) = workflow(&["**", pattern]);
        let out = trigger(&file, &["src/lib.rs"]);
        assert_eq!(out.status.code(), Some(2), "{pattern}: {}", text(&out));
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains(&format!("{pattern:?}")),
            "{pattern}: {stderr}"
        );
    }
}

#[track_caller]
fn assert_exits_2(out: &Output, says: &str) {
    assert_eq!(out.status.code(), Some(2), "{}", text(out));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains(says), "{stderr}");
}

fn run_with(args: &[&str]) -> Output {
    output_within(Command::new(root().join("scripts/release/release-trigger")).args(args))
}

/// Bad usage exits 2 and says how to call it: no `--paths`, or anything
/// before it but `--workflow <file>`.
#[test]
fn bad_usage_exits_2() {
    for args in [
        &[][..],
        &["src/lib.rs"][..],
        &["--workflow", "--paths", "src/lib.rs"][..],
        &["--flow", "x.yml", "--paths", "src/lib.rs"][..],
        &["--workflow", "x.yml", "y", "--paths", "src/lib.rs"][..],
    ] {
        assert_exits_2(&run_with(args), "usage: release-trigger");
    }
}

/// A file that isn't a workflow with a pull_request paths filter exits 2,
/// naming why: not YAML, or no `on.pull_request.paths`.
#[test]
fn a_file_without_a_pull_request_paths_filter_exits_2() {
    let dir = tempfile::tempdir().unwrap();
    let cases = [
        ("not-yaml.yml", "on: [unclosed\n", "can't read"),
        ("plain.txt", "just text\n", "needs a paths list"),
        (
            "no-paths.yml",
            "on:\n  pull_request:\n    branches: [master]\njobs: {}\n",
            "needs a paths list",
        ),
        (
            "push-paths.yml",
            "on:\n  push:\n    paths: [\"**\"]\njobs: {}\n",
            "needs a paths list",
        ),
    ];
    for (name, body, says) in cases {
        let file = dir.path().join(name);
        std::fs::write(&file, body).unwrap();
        assert_exits_2(&trigger(&file, &["src/lib.rs"]), says);
    }
}
