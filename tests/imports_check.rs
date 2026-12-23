//! `scripts/imports-check`, an always-run check (`just gate-always`): refuses
//! an import that climbs two levels or more in TypeScript, JavaScript, Ruby,
//! Rust or a Cargo.toml, naming each `<file>:<line>` (a Cargo.toml's entry by
//! its table). Python's relative imports are ruff's (TID252,
//! bindings/python/pyproject.toml).
//!
//! The deep imports planted here are built with `up` and `supers`, so this
//! file holds none.

mod common;

use std::path::Path;
use std::process::{Command, Output};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// The attribute's name, spelled apart: tests/write_spawn_guard.rs refuses it in
/// a test file, strings included.
const PATH: &str = "path";

/// `../` `n` times.
fn up(n: usize) -> String {
    "../".repeat(n)
}

/// `super::` `n` times.
fn supers(n: usize) -> String {
    "super::".repeat(n)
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
        write(d.path(), path, text);
    }
    git(d.path(), &["add", "-A"]);
    d
}

fn write(dir: &Path, path: &str, text: &str) {
    let p = dir.join(path);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn check(dir: &Path) -> Output {
    common::output_within(isolated(
        Command::new(root().join("scripts/imports-check")).current_dir(dir),
    ))
}

/// Each `(file, text, place)`, alone in a repo, is refused with one line
/// that starts by naming `place`.
fn each_is_refused(cases: &[(&str, String, &str)]) {
    let bad: Vec<String> = cases
        .iter()
        .filter_map(|(file, text, place)| {
            let d = repo(&[(file, text)]);
            let o = check(d.path());
            let err = String::from_utf8_lossy(&o.stderr).into_owned();
            let named = err.lines().count() == 1
                && err.starts_with(&format!("imports-check: {place}: climbs "));
            (o.status.code() != Some(1) || !named)
                .then(|| format!("{file}: {text:?}\n  gave {:?}: {err:?}", o.status.code()))
        })
        .collect();
    assert!(bad.is_empty(), "not refused:\n{}", bad.join("\n"));
}

/// Each `(file, text)`, alone in a repo, passes in silence.
fn each_passes(cases: &[(&str, String)]) {
    let bad: Vec<String> = cases
        .iter()
        .filter_map(|(file, text)| {
            let d = repo(&[(file, text)]);
            let o = check(d.path());
            (o.status.code() != Some(0) || !common::text(&o).is_empty())
                .then(|| format!("{file}: {text:?}\n  gave {}", common::text(&o)))
        })
        .collect();
    assert!(bad.is_empty(), "refused:\n{}", bad.join("\n"));
}

#[test]
fn a_deep_typescript_or_javascript_import_is_refused() {
    let (two, four) = (up(2), up(4));
    each_is_refused(&[
        (
            "a/b/x.ts",
            format!("\nimport {{ y }} from \"{two}y.js\";\n"),
            "a/b/x.ts:2",
        ),
        (
            "x.ts",
            format!("import type * as Y from '{four}y.ts';\n"),
            "x.ts:1",
        ),
        (
            "x.mts",
            format!("import {{\n  a,\n  b,\n}} from \"{two}y.js\";\n"),
            "x.mts:4",
        ),
        ("x.tsx", format!("import \"{two}y.js\";\n"), "x.tsx:1"),
        ("x.js", format!("export * from \"{two}y.js\";\n"), "x.js:1"),
        (
            "x.mjs",
            format!("const y = await import(\"{two}y.mjs\");\n"),
            "x.mjs:1",
        ),
        (
            "x.cjs",
            format!("const y = require(\"{two}y.cjs\");\n"),
            "x.cjs:1",
        ),
        ("x.ts", format!("vi.mock(\"{two}y.js\");\n"), "x.ts:1"),
        (
            "x.ts",
            format!("type Y = typeof import(`{two}y.js`);\n"),
            "x.ts:1",
        ),
        (
            "x.ts",
            format!("import y from \"./{two}y.js\";\n"),
            "x.ts:1",
        ),
        (
            "scripts/x",
            format!("#!/usr/bin/env bun\nimport y from \"{two}y.ts\";\n"),
            "scripts/x:2",
        ),
        (
            "scripts/x",
            format!("#!/usr/bin/env node\nimport y from \"{two}y.js\";\n"),
            "scripts/x:2",
        ),
    ]);
}

#[test]
fn a_deep_ruby_require_is_refused() {
    let two = up(2);
    each_is_refused(&[
        (
            "a/x.rb",
            format!("\nrequire_relative \"{two}lib/y\"\n"),
            "a/x.rb:2",
        ),
        (
            "x.rb",
            format!("  require_relative('{two}lib/y')\n"),
            "x.rb:1",
        ),
        (
            "x.rb",
            format!("require File.expand_path(\"{two}lib/y\", __dir__)\n"),
            "x.rb:1",
        ),
        (
            "x.rb",
            "load File.join(__dir__, \"..\", \"..\", \"y.rb\")\n".into(),
            "x.rb:1",
        ),
        (
            "x.gemspec",
            format!("require_relative \"{two}y\"\n"),
            "x.gemspec:1",
        ),
        (
            "Rakefile",
            format!("require_relative \"{two}y\"\n"),
            "Rakefile:1",
        ),
        (
            "exe/x",
            format!("#!/usr/bin/env ruby\nrequire_relative \"{two}y\"\n"),
            "exe/x:2",
        ),
    ]);
}

#[test]
fn a_deep_rust_path_is_refused() {
    let (two, supers) = (up(2), supers(2));
    let manifest = "env!(\"CARGO_MANIFEST_DIR\")";
    each_is_refused(&[
        ("x.rs", format!("\nuse {supers}y;\n"), "x.rs:2"),
        ("x.rs", format!("fn f() {{ {supers}y() }}\n"), "x.rs:1"),
        (
            "x.rs",
            "use super::{\n    a,\n    super::b,\n};\n".into(),
            "x.rs:1",
        ),
        (
            "x.rs",
            format!("#[{PATH} = \"{two}y.rs\"]\nmod y;\n"),
            "x.rs:1",
        ),
        (
            "x.rs",
            format!("#[cfg_attr(test, path = \"{two}y.rs\")]\nmod y;\n"),
            "x.rs:1",
        ),
        (
            "x.rs",
            format!("const Y: &str = include_str!(\"{two}y\");\n"),
            "x.rs:1",
        ),
        (
            "x.rs",
            format!("include!(\n    \"{two}y.rs\"\n);\n"),
            "x.rs:1",
        ),
        (
            "x.rs",
            format!("let y = include_str!(concat!({manifest}, \"/{two}y\"));\n"),
            "x.rs:1",
        ),
        (
            "x.rs",
            format!(
                "fn r() -> P {{\n    P::new({manifest}).join(\"{}..\")\n}}\n",
                up(1)
            ),
            "x.rs:2",
        ),
        (
            "x.rs",
            format!("let y = P::new({manifest}).join(\"..\").join(\"../y\");\n"),
            "x.rs:1",
        ),
    ]);
}

#[test]
fn a_deep_path_in_a_cargo_manifest_is_refused_by_its_table() {
    let two = up(2);
    each_is_refused(&[
        (
            "a/Cargo.toml",
            format!("[dependencies]\ny = {{ version = \"1\", path = \"{two}y\" }}\n"),
            "a/Cargo.toml: dependencies.y",
        ),
        (
            "Cargo.toml",
            format!("[dev-dependencies.y]\npath = \"{two}y\"\n"),
            "Cargo.toml: dev-dependencies.y",
        ),
        (
            "Cargo.toml",
            format!("[build-dependencies]\ny.path = \"{two}y\"\n"),
            "Cargo.toml: build-dependencies.y",
        ),
        (
            "Cargo.toml",
            format!("[target.'cfg(unix)'.dependencies]\ny.path = \"{two}y\"\n"),
            "Cargo.toml: target.cfg(unix).dependencies.y",
        ),
        (
            "Cargo.toml",
            format!("[lib]\npath = \"{two}y.rs\"\n"),
            "Cargo.toml: lib",
        ),
        (
            "Cargo.toml",
            format!("[[test]]\nname = \"t\"\npath = \"{two}y.rs\"\n"),
            "Cargo.toml: test.t",
        ),
    ]);
}

#[test]
fn an_import_of_at_most_one_level_or_by_name_passes() {
    each_passes(&[
        ("x.ts", "import a from \"../a.js\";\nimport b from \"./b.js\";\nimport c from \"#src/c.js\";\nimport d from \"d\";\nimport e from \"../e/../f.js\";\n".into()),
        ("x.rb", "require_relative \"../a\"\nrequire_relative \"b\"\nrequire \"nmax/c\"\n".into()),
        ("x.rs", format!("use super::*;\nuse super::a;\nuse super::{{b, c}};\nuse crate::d;\nuse super::e; use super::f;\nmod g;\n#[{PATH} = \"../h.rs\"]\nmod h;\nconst I: &str = include_str!(\"../i\");\n")),
        ("x.rs", "let y = P::new(env!(\"CARGO_MANIFEST_DIR\")).join(\"../y\");\n".into()),
        ("Cargo.toml", "[dependencies]\na = { version = \"1\", path = \"../a\" }\nb.workspace = true\nc = \"1\"\n[lib]\npath = \"src/l.rs\"\n".into()),
    ]);
}

/// bindings/node/ts/package.json's `#` names don't ship, so an npm user's
/// Node couldn't resolve one in the package's own code; the tests may use them.
#[test]
fn a_repo_only_alias_in_the_npm_packages_code_is_refused() {
    let import = "\nimport { y } from \"#src/y.js\";\n";
    each_passes(&[("bindings/node/ts/tests/x.test.ts", import.into())]);
    for file in ["bindings/node/ts/src/x.ts", "bindings/node/ts/dist/x.js"] {
        let d = repo(&[(file, import)]);
        let o = check(d.path());
        assert_eq!(o.status.code(), Some(1), "{file}: {}", common::text(&o));
        assert_eq!(
            String::from_utf8_lossy(&o.stderr),
            format!(
                "imports-check: {file}:2: ships, but imports #src/y.js, which only this repo resolves; use a relative path\n"
            )
        );
    }
}

/// `[workspace.dependencies]` gives a path crate the name its members use, as
/// package.json's `imports` does: it is where a path is declared, not an
/// import, and a workspace's root may sit deep in the repo (bindings/ruby).
#[test]
fn a_workspaces_dependency_table_may_hold_a_deep_path() {
    each_passes(&[(
        "bindings/ruby/Cargo.toml",
        format!(
            "[workspace.dependencies]\ny = {{ path = \"{}crates/y\" }}\n",
            up(2)
        ),
    )]);
}

/// Text that isn't an import: another file type, a Rust comment or string,
/// a path given to something other than an import.
#[test]
fn a_deep_path_that_imports_nothing_passes() {
    let two = up(2);
    each_passes(&[
        ("x.md", format!("import y from \"{two}y.js\";\n")),
        ("x.sh", format!("#!/bin/sh\n. \"{two}y\"\n")),
        (
            "x.rs",
            format!("// use {}y;\n/* #[{PATH} = \"{two}y.rs\"] */\n", supers(2)),
        ),
        (
            "x.rs",
            format!(
                "const X: &str = \"use {}y;\";\nconst Y: &str = r#\"#[{PATH} = \"{two}y.rs\"]\"#;\n",
                supers(2)
            ),
        ),
        (
            "x.ts",
            format!("const y = new URL(\"{two}y\", import.meta.url);\n"),
        ),
        (
            "x.rb",
            format!("Y = File.expand_path(\"{two}y\", __dir__)\n"),
        ),
    ]);
}

#[test]
fn every_deep_import_is_named_by_its_line_and_the_way_to_write_it() {
    let two = up(2);
    let d = repo(&[
        (
            "a.ts",
            &format!(
                "import x from \"{two}x.js\";\nimport y from \"{}y.js\";\n",
                up(3)
            ),
        ),
        ("b.rb", &format!("require_relative \"{two}x\"\n")),
    ]);
    let o = check(d.path());
    assert_eq!(o.status.code(), Some(1), "{}", common::text(&o));
    assert_eq!(
        String::from_utf8_lossy(&o.stderr),
        format!(
            "imports-check: a.ts:1: climbs 2 levels ({two}x.js); use a package.json `imports` alias (#src/...)\n\
             imports-check: a.ts:2: climbs 3 levels ({}y.js); use a package.json `imports` alias (#src/...)\n\
             imports-check: b.rb:1: climbs 2 levels ({two}x); require it by its name on the load path\n",
            up(3)
        )
    );
}

/// The gate runs before a commit, so a new file counts before `git add`; an
/// ignored one doesn't, nor does a tracked one that was deleted.
#[test]
fn the_working_tree_is_read_from_anywhere_in_it() {
    let deep = format!("import y from \"{}y.js\";\n", up(2));
    let d = repo(&[
        (".gitignore", "out/\n"),
        ("gone.ts", &deep),
        ("sub/ok.ts", ""),
    ]);
    std::fs::remove_file(d.path().join("gone.ts")).unwrap();
    write(d.path(), "out/built.ts", &deep);
    let o = check(&d.path().join("sub"));
    assert_eq!(o.status.code(), Some(0), "{}", common::text(&o));
    write(d.path(), "new.ts", &deep);
    let o = check(&d.path().join("sub"));
    assert_eq!(o.status.code(), Some(1), "{}", common::text(&o));
    assert!(common::text(&o).contains("imports-check: new.ts:1: "));
}

/// The shared binding map (bindings/shared/map.rs) is the one allowed deep
/// import, by file and target: another target in the same file is refused,
/// and so is an entry whose file no longer has it.
#[test]
fn an_allowed_import_is_allowed_by_file_and_target_and_only_while_it_is_there() {
    let file = "bindings/node/src/map.rs";
    let shared = format!("#[{PATH} = \"{}shared/map.rs\"]\nmod shared;\n", up(2));
    each_passes(&[(file, shared.clone())]);
    each_is_refused(&[
        (
            file,
            format!("{shared}#[{PATH} = \"{}other.rs\"]\nmod o;\n", up(2)),
            "bindings/node/src/map.rs:3",
        ),
        (
            "bindings/ruby/src/map.rs",
            shared,
            "bindings/ruby/src/map.rs:1",
        ),
    ]);
    let d = repo(&[(file, "mod shared;\n")]);
    let o = check(d.path());
    assert_eq!(o.status.code(), Some(1), "{}", common::text(&o));
    assert_eq!(
        String::from_utf8_lossy(&o.stderr),
        format!(
            "imports-check: {file} no longer imports {}shared/map.rs: drop it from ALLOWED\n",
            up(2)
        )
    );
}

#[test]
fn outside_a_repo_it_fails_rather_than_passing() {
    let d = tempfile::tempdir().unwrap();
    let o = common::output_within(
        isolated(Command::new(root().join("scripts/imports-check")).current_dir(d.path()))
            .env("GIT_CEILING_DIRECTORIES", d.path().parent().unwrap()),
    );
    assert_eq!(o.status.code(), Some(2), "{}", common::text(&o));
    assert!(common::text(&o).contains("imports-check: git ls-files failed"));
}

#[test]
fn a_manifest_that_is_not_toml_fails_rather_than_passing() {
    let d = repo(&[("Cargo.toml", "[dependencies\n")]);
    let o = check(d.path());
    assert_eq!(o.status.code(), Some(2), "{}", common::text(&o));
    assert!(common::text(&o).contains("imports-check: can't read Cargo.toml"));
}

#[test]
fn this_repo_passes() {
    let o = check(root());
    assert_eq!(o.status.code(), Some(0), "{}", common::text(&o));
    assert_eq!(common::text(&o), "");
}

/// `just gate-always`, the always-run checks every gate runs first, runs it,
/// as a timed step under mise.toml's Bun.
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
        recipe
            .lines()
            .any(|l| l.trim() == "gate_step imports-check mise exec -- scripts/imports-check"),
        "{recipe}"
    );
}
