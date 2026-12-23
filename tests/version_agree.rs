//! `scripts/version-check V [root]`: every place that states nmax's version
//! states V (P2's plan, 2.1): the root workspace's version and each member's,
//! the Ruby extension's own version, every path dependency's `=V` (none on a
//! crate that is never published), both lockfiles' entries for those crates (each of which must be there),
//! Gemfile.lock's entry for the gem, the npm package, `Nmax::VERSION` and a
//! CHANGELOG section. Runs on a small fixture tree laid out like the repo, one
//! fault per case, so each kind of drift is seen to be named.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const V: &str = "0.6.0";

const GOOD: &[(&str, &str)] = &[
    (
        "Cargo.toml",
        r#"[workspace]
members = ["crates/a", "crates/b", "crates/support"]
exclude = ["bindings/ruby"]

[workspace.package]
version = "0.6.0"

[package]
name = "root"
version.workspace = true

[workspace.dependencies]
b = { version = "=0.6.0", path = "crates/b" }
support = { path = "crates/support" }

[dependencies]
a = { version = "=0.6.0", path = "crates/a" }
regex = "1.0.0"
"#,
    ),
    (
        "crates/a/Cargo.toml",
        r#"[package]
name = "a"
version.workspace = true

[dependencies]
b = { version = "=0.6.0", path = "../b" }

[target.'cfg(unix)'.dev-dependencies]
b = { version = "=0.6.0", path = "../b" }
"#,
    ),
    (
        "crates/b/Cargo.toml",
        r#"[package]
name = "b"
version.workspace = true

[dev-dependencies]
a = { version = "=0.6.0", path = "../a" }
support.workspace = true
"#,
    ),
    (
        "crates/support/Cargo.toml",
        r#"[package]
name = "support"
version.workspace = true
publish = false
"#,
    ),
    (
        "bindings/ruby/Cargo.toml",
        r#"[workspace]
members = ["ext/nmax"]

[workspace.dependencies]
b = { version = "=0.6.0", path = "../../crates/b" }
"#,
    ),
    (
        "bindings/ruby/ext/nmax/Cargo.toml",
        r#"[package]
name = "ext"
version = "0.6.0"

[dependencies]
a = { version = "=0.6.0", path = "../../../../crates/a" }
b.workspace = true
"#,
    ),
    (
        "Cargo.lock",
        r#"version = 4

[[package]]
name = "a"
version = "0.6.0"

[[package]]
name = "b"
version = "0.6.0"

[[package]]
name = "regex"
version = "1.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"

[[package]]
name = "root"
version = "0.6.0"

[[package]]
name = "support"
version = "0.6.0"
"#,
    ),
    (
        "bindings/ruby/Cargo.lock",
        r#"version = 4

[[package]]
name = "a"
version = "0.6.0"

[[package]]
name = "b"
version = "0.6.0"

[[package]]
name = "ext"
version = "0.6.0"
"#,
    ),
    (
        "bindings/ruby/Gemfile.lock",
        "PATH\n  remote: .\n  specs:\n    techycorp-nmax (0.6.0)\n",
    ),
    (
        "bindings/node/package.json",
        "{\n  \"name\": \"fixture\",\n  \"version\": \"0.6.0\"\n}\n",
    ),
    (
        "bindings/node/npm/darwin-arm64/package.json",
        "{\n  \"name\": \"fixture-darwin-arm64\",\n  \"version\": \"0.6.0\"\n}\n",
    ),
    (
        "bindings/node/npm/linux-x64-gnu/package.json",
        "{\n  \"name\": \"fixture-linux-x64-gnu\",\n  \"version\": \"0.6.0\"\n}\n",
    ),
    (
        "bindings/ruby/lib/nmax/version.rb",
        "module Nmax\n  VERSION = \"0.6.0\"\nend\n",
    ),
    (
        "CHANGELOG.md",
        "# Changelog\n\n## [Unreleased]\n\n## [0.6.0] - 2026-12-11\n\n- first release\n",
    ),
];

/// The good tree in its own directory, with `(file, from, to)` replacements
/// applied; each `from` must occur in its file.
fn fixture(name: &str, faults: &[(&str, &str, &str)]) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("version-agree-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in GOOD {
        let faulted = faults.iter().filter(|(f, _, _)| f == file).fold(
            text.to_string(),
            |t, (_, from, to)| {
                assert!(t.contains(from), "{file} lacks {from:?}");
                t.replacen(from, to, 1)
            },
        );
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, faulted).unwrap();
    }
    dir
}

fn check(dir: &Path) -> Output {
    Command::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/version-check"))
        .arg(V)
        .arg(dir)
        .output()
        .unwrap()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// The check refuses the tree with exactly `named` on stderr.
fn refused(name: &str, faults: &[(&str, &str, &str)], named: &str) {
    let out = check(&fixture(name, faults));
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert_eq!(stderr(&out), format!("{named}\n"));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "");
}

#[test]
fn version_check_must_pass_a_tree_that_states_v_everywhere() {
    let out = check(&fixture("good", &[]));
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "version-check: ok (0.6.0 in 23 places)\n"
    );
    assert_eq!(stderr(&out), "");
}

#[test]
fn version_check_must_name_the_workspace_version() {
    refused(
        "workspace",
        &[("Cargo.toml", "version = \"0.6.0\"", "version = \"0.5.0\"")],
        "version-check: Cargo.toml: workspace.package.version is 0.5.0, not 0.6.0",
    );
}

#[test]
fn version_check_must_name_a_member_at_another_version() {
    refused(
        "member",
        &[(
            "crates/b/Cargo.toml",
            "version.workspace = true",
            "version = \"0.5.0\"",
        )],
        "version-check: crates/b/Cargo.toml: package.version is 0.5.0, not 0.6.0",
    );
}

#[test]
fn version_check_must_name_the_ruby_extension_s_own_version() {
    refused(
        "ext",
        &[(
            "bindings/ruby/ext/nmax/Cargo.toml",
            "version = \"0.6.0\"",
            "version = \"0.5.0\"",
        )],
        "version-check: bindings/ruby/ext/nmax/Cargo.toml: package.version is 0.5.0, not 0.6.0",
    );
}

#[test]
fn version_check_must_name_a_path_dependency_not_pinned_to_exactly_v() {
    refused(
        "path-dep",
        &[(
            "crates/a/Cargo.toml",
            "version = \"=0.6.0\"",
            "version = \"0.5.0\"",
        )],
        "version-check: crates/a/Cargo.toml: dependencies.b is \"0.5.0\", not \"=0.6.0\"",
    );
}

#[test]
fn version_check_must_name_a_path_dependency_at_v_without_the_exact_pin() {
    refused(
        "caret",
        &[(
            "crates/b/Cargo.toml",
            "version = \"=0.6.0\"",
            "version = \"0.6.0\"",
        )],
        "version-check: crates/b/Cargo.toml: dev-dependencies.a is \"0.6.0\", not \"=0.6.0\"",
    );
}

#[test]
fn version_check_must_name_a_stale_lock_entry() {
    refused(
        "lock",
        &[(
            "bindings/ruby/Cargo.lock",
            "name = \"ext\"\nversion = \"0.6.0\"",
            "name = \"ext\"\nversion = \"0.5.0\"",
        )],
        "version-check: bindings/ruby/Cargo.lock: ext is 0.5.0, not 0.6.0",
    );
}

#[test]
fn version_check_must_name_the_npm_package() {
    refused(
        "npm",
        &[("bindings/node/package.json", "\"0.6.0\"", "\"0.5.0\"")],
        "version-check: bindings/node/package.json: version is 0.5.0, not 0.6.0",
    );
}

#[test]
fn version_check_must_name_a_platform_package() {
    refused(
        "npm-platform",
        &[(
            "bindings/node/npm/linux-x64-gnu/package.json",
            "\"0.6.0\"",
            "\"0.5.0\"",
        )],
        "version-check: bindings/node/npm/linux-x64-gnu/package.json: version is 0.5.0, not 0.6.0",
    );
}

#[test]
fn version_check_must_refuse_a_tree_without_platform_packages() {
    let dir = fixture("npm-none", &[]);
    std::fs::remove_dir_all(dir.join("bindings/node/npm")).unwrap();
    let out = check(&dir);
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert_eq!(
        stderr(&out),
        "version-check: bindings/node/npm: no platform packages\n"
    );
}

#[test]
fn version_check_must_name_nmax_version_in_ruby() {
    refused(
        "gem",
        &[(
            "bindings/ruby/lib/nmax/version.rb",
            "\"0.6.0\"",
            "\"0.1.0\"",
        )],
        "version-check: bindings/ruby/lib/nmax/version.rb: VERSION is 0.1.0, not 0.6.0",
    );
}

#[test]
fn version_check_must_name_a_missing_changelog_section() {
    refused(
        "changelog",
        &[(
            "CHANGELOG.md",
            "## [0.6.0] - 2026-12-11",
            "## [0.5.0] - 2026-12-11",
        )],
        "version-check: CHANGELOG.md: no \"## [0.6.0]\" section",
    );
}

#[test]
fn version_check_must_name_a_workspace_dependency_not_pinned_to_exactly_v() {
    refused(
        "workspace-dep",
        &[(
            "Cargo.toml",
            "b = { version = \"=0.6.0\"",
            "b = { version = \"0.5.0\"",
        )],
        "version-check: Cargo.toml: workspace.dependencies.b is \"0.5.0\", not \"=0.6.0\"",
    );
}

/// The Ruby workspace is apart from the root's, so its extension takes its
/// pins from a table of its own.
#[test]
fn version_check_must_name_a_ruby_workspace_dependency_not_pinned_to_exactly_v() {
    refused(
        "ruby-workspace-dep",
        &[(
            "bindings/ruby/Cargo.toml",
            "b = { version = \"=0.6.0\"",
            "b = { version = \"0.5.0\"",
        )],
        "version-check: bindings/ruby/Cargo.toml: workspace.dependencies.b is \"0.5.0\", not \"=0.6.0\"",
    );
}

/// cargo drops a dev-dependency given by path alone from what it publishes;
/// with a version it would look for the unpublished crate on crates.io.
#[test]
fn version_check_must_name_a_version_on_a_path_dependency_that_is_never_published() {
    refused(
        "unpublished-dep",
        &[(
            "Cargo.toml",
            "support = { path",
            "support = { version = \"=0.6.0\", path",
        )],
        "version-check: Cargo.toml: workspace.dependencies.support is \"=0.6.0\", but must have no version: \
         crates/support is never published",
    );
}

#[test]
fn version_check_must_name_a_target_specific_path_dependency_by_its_table() {
    refused(
        "target-dep",
        &[(
            "crates/a/Cargo.toml",
            "dev-dependencies]\nb = { version = \"=0.6.0\"",
            "dev-dependencies]\nb = { version = \"0.5.0\"",
        )],
        "version-check: crates/a/Cargo.toml: target.cfg(unix).dev-dependencies.b is \"0.5.0\", \
         not \"=0.6.0\"",
    );
}

#[test]
fn version_check_must_name_a_crate_its_lock_lacks() {
    refused(
        "lock-lacks",
        &[(
            "Cargo.lock",
            "[[package]]\nname = \"b\"\nversion = \"0.6.0\"\n\n",
            "",
        )],
        "version-check: Cargo.lock: no entry for b",
    );
}

#[test]
fn version_check_must_refuse_an_empty_members_list() {
    refused(
        "no-members",
        &[(
            "Cargo.toml",
            "members = [\"crates/a\", \"crates/b\", \"crates/support\"]",
            "members = []",
        )],
        "version-check: Cargo.toml: workspace.members is empty",
    );
}

#[test]
fn version_check_must_name_the_gem_s_own_gemfile_lock_entry() {
    refused(
        "gemfile-lock",
        &[("bindings/ruby/Gemfile.lock", "(0.6.0)", "(0.5.0)")],
        "version-check: bindings/ruby/Gemfile.lock: techycorp-nmax is 0.5.0, not 0.6.0",
    );
}
