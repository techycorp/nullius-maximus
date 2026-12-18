//! `scripts/gate-scope`: the changed paths in, the gate's suites out (`rust`,
//! `node`, `python`, `ruby`, in that order, space-separated on one line;
//! `always` for no suite but the always-run checks; an empty line for
//! nothing). Docs only means no suite; a binding's own files mean
//! its suite; a shared input or any path the mapping doesn't know means every
//! suite. With `--paths` it maps the paths given; with `--base <rev>` it maps
//! what changed from the merge base of `<rev>` and HEAD to the working tree,
//! untracked files included, renames as both paths. AGENTS.md, "CI and the
//! gate's suites", is the rule this checks.

mod common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const ALL: &str = "rust node python ruby";

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn run(dir: &Path, args: &[&str]) -> Output {
    common::output_within(
        Command::new(root().join("scripts/gate-scope"))
            .args(args)
            .current_dir(dir)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .env_remove("GIT_COMMON_DIR"),
    )
}

/// The suites `paths` map to.
fn scope(paths: &[&str]) -> String {
    let mut args = vec!["--paths"];
    args.extend_from_slice(paths);
    let o = run(root(), &args);
    assert!(o.status.success(), "gate-scope {paths:?}: {o:?}");
    let out = String::from_utf8(o.stdout).unwrap();
    assert!(out.ends_with('\n'), "no line: {out:?}");
    out.trim_end_matches('\n').to_owned()
}

#[test]
fn docs_only_gives_no_suite() {
    for paths in [
        &["docs/rust.md"][..],
        &["docs/decisions/0002-x.md", "docs/glossary.md"],
        &["AGENTS.md"],
        &["docs/building.md", "AGENTS.md", "docs/open-questions.md"],
    ] {
        assert_eq!(scope(paths), "", "{paths:?}");
    }
}

/// `always`: no suite, but the always-run checks must run (`just gate` with
/// no suite); CI runs the gate for it, unlike for none.
#[test]
fn a_file_only_the_always_run_checks_read_gives_always() {
    // scripts/version-check reads its "## [V]" section.
    assert_eq!(scope(&["CHANGELOG.md"]), "always");
    assert_eq!(
        scope(&["CHANGELOG.md", "docs/building.md", "AGENTS.md"]),
        "always"
    );
    // A suite runs the always-run checks anyway.
    assert_eq!(
        scope(&["CHANGELOG.md", "bindings/ruby/lib/nmax.rb"]),
        "ruby"
    );
    assert_eq!(scope(&["CHANGELOG.md", "Cargo.lock"]), ALL);
}

#[test]
fn no_change_gives_no_suite() {
    assert_eq!(scope(&[]), "");
}

#[test]
fn each_binding_gives_only_its_suite() {
    for (path, suite) in [
        ("bindings/node/ts/src/index.ts", "node"),
        ("bindings/node/package.json", "node"),
        ("bindings/node/src/lib.rs", "node"),
        ("bindings/python/src/nmax/_api.py", "python"),
        ("bindings/python/uv.lock", "python"),
        ("bindings/ruby/lib/nmax/runner.rb", "ruby"),
        ("bindings/ruby/Gemfile.lock", "ruby"),
        ("bindings/ruby/ext/nmax/src/lib.rs", "ruby"),
    ] {
        assert_eq!(scope(&[path]), suite, "{path}");
        assert_eq!(
            scope(&[path, "docs/ruby.md", "AGENTS.md"]),
            suite,
            "{path} with docs"
        );
    }
}

#[test]
fn the_root_crates_own_files_give_the_rust_suite() {
    for path in [
        "src/main.rs",
        "tests/cli.rs",
        "nmax-assumptions",
        "package-files.txt",
    ] {
        assert_eq!(scope(&[path]), "rust", "{path}");
    }
}

#[test]
fn each_shared_input_gives_every_suite() {
    for path in [
        "crates/nmax-core/src/lib.rs",
        "crates/nmax/README.md",
        "Cargo.toml",
        "Cargo.lock",
        "justfile",
        "scripts/gate-scope",
        "scripts/README.md",
        ".github/workflows/ci.yml",
        "mise.toml",
        "mise.lock",
        "release/expected.txt",
        "rust-toolchain.toml",
        // Read by the four README example tests and the root crate's package.
        "README.md",
        // A binding's dependency graph, which the notices check reads.
        "bindings/node/Cargo.toml",
        "bindings/ruby/Cargo.toml",
        "bindings/ruby/Cargo.lock",
        "bindings/ruby/ext/nmax/Cargo.toml",
        "bindings/python/THIRD-PARTY-NOTICES",
        "bindings/node/npm/linux-x64-gnu/THIRD-PARTY-NOTICES",
    ] {
        assert_eq!(scope(&[path]), ALL, "{path}");
        assert_eq!(scope(&["docs/rust.md", path]), ALL, "{path} with docs");
    }
}

#[test]
fn an_unknown_path_gives_every_suite() {
    for path in [
        "spec/lean/Nmax/Model.lean",
        "LICENSE",
        ".gitignore",
        "about.toml",
        "new-dir/file.txt",
        "notes.txt",
    ] {
        assert_eq!(scope(&[path]), ALL, "{path}");
    }
}

#[test]
fn mixed_changes_give_the_union_in_order() {
    assert_eq!(
        scope(&[
            "bindings/ruby/lib/nmax.rb",
            "docs/ruby.md",
            "bindings/python/src/nmax/_api.py"
        ]),
        "python ruby"
    );
    assert_eq!(
        scope(&[
            "bindings/ruby/lib/nmax.rb",
            "src/main.rs",
            "bindings/node/package.json"
        ]),
        "rust node ruby"
    );
    assert_eq!(
        scope(&["bindings/ruby/lib/nmax.rb", "crates/nmax/src/lib.rs"]),
        ALL
    );
}

#[test]
fn markdown_inside_a_code_dir_is_that_dirs_code() {
    assert_eq!(scope(&["bindings/ruby/README.md"]), "ruby");
    assert_eq!(scope(&["bindings/node/docs/notes.md"]), "node");
    assert_eq!(scope(&["bindings/python/README.md"]), "python");
    assert_eq!(scope(&["tests/README.md"]), "rust");
    assert_eq!(scope(&["crates/nmax-core/README.md"]), ALL);
    assert_eq!(scope(&["spec/lean/README.md"]), ALL);
}

#[test]
fn an_unknown_option_is_refused() {
    let o = run(root(), &["--bogus"]);
    assert_eq!(o.status.code(), Some(2), "{o:?}");
}

fn git(dir: &Path, args: &[&str]) -> String {
    let o = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.invalid")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.invalid")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_COMMON_DIR")
        .output()
        .unwrap();
    assert!(o.status.success(), "git {args:?}: {o:?}");
    String::from_utf8(o.stdout).unwrap().trim().to_owned()
}

fn write(repo: &Path, path: &str, text: &str) {
    let p = repo.join(path);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// A throwaway repo: `base` holds one file per area; `topic` is cut from it.
fn repo(test: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("gate-scope-{test}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    git(&d, &["init", "-q", "-b", "base"]);
    for path in [
        "docs/a.md",
        "bindings/ruby/lib/a.rb",
        "bindings/python/src/a.py",
        "bindings/node/ts/a.ts",
        "crates/core/src/lib.rs",
    ] {
        // Distinct content, so git's rename detection pairs only a moved file.
        write(&d, path, &format!("{path}\nline 2\nline 3\n"));
    }
    git(&d, &["add", "."]);
    git(&d, &["commit", "-q", "-m", "test: base"]);
    git(&d, &["switch", "-q", "-c", "topic"]);
    d
}

fn scope_of(repo: &Path) -> String {
    let o = run(repo, &["--base", "base"]);
    assert!(o.status.success(), "gate-scope --base base: {o:?}");
    String::from_utf8(o.stdout)
        .unwrap()
        .trim_end_matches('\n')
        .to_owned()
}

#[test]
fn a_clean_branch_with_no_change_gives_no_suite() {
    let r = repo("none");
    assert_eq!(scope_of(&r), "");
}

#[test]
fn committed_changes_count() {
    let r = repo("committed");
    write(&r, "bindings/ruby/lib/a.rb", "changed\n");
    git(&r, &["commit", "-qam", "test: ruby"]);
    assert_eq!(scope_of(&r), "ruby");
}

#[test]
fn a_rename_counts_both_paths() {
    let r = repo("rename");
    git(&r, &["mv", "bindings/ruby/lib/a.rb", "docs/a.rb.md"]);
    git(&r, &["commit", "-qm", "test: rename"]);
    let detected = git(&r, &["diff", "--name-status", "-M", "base", "HEAD"]);
    assert!(detected.starts_with('R'), "git saw no rename: {detected}");
    assert_eq!(scope_of(&r), "ruby");
}

#[test]
fn a_deletion_counts() {
    let r = repo("delete");
    git(&r, &["rm", "-q", "bindings/python/src/a.py"]);
    git(&r, &["commit", "-qm", "test: delete"]);
    assert_eq!(scope_of(&r), "python");
}

#[test]
fn uncommitted_and_untracked_changes_count() {
    let r = repo("dirty");
    write(&r, "bindings/node/ts/a.ts", "unstaged\n");
    assert_eq!(scope_of(&r), "node");
    git(&r, &["checkout", "--", "."]);
    write(&r, "bindings/ruby/lib/new.rb", "untracked\n");
    assert_eq!(scope_of(&r), "ruby");
    write(&r, "bindings/python/src/a.py", "staged\n");
    git(&r, &["add", "bindings/python/src/a.py"]);
    assert_eq!(scope_of(&r), "python ruby");
}

#[test]
fn changes_on_the_base_after_the_merge_base_do_not_count() {
    let r = repo("moved");
    write(&r, "docs/a.md", "topic's doc\n");
    git(&r, &["commit", "-qam", "test: docs"]);
    git(&r, &["switch", "-q", "base"]);
    write(&r, "crates/core/src/lib.rs", "base moved\n");
    git(&r, &["commit", "-qam", "test: core"]);
    git(&r, &["switch", "-q", "topic"]);
    assert_eq!(scope_of(&r), "");
}

/// With no `--base` (local `just check`), a missing origin/master runs
/// everything with a warning; an explicit `--base` (CI) still fails.
#[test]
fn a_missing_origin_master_runs_everything_with_a_warning() {
    let r = repo("no-origin");
    let o = run(&r, &[]);
    assert!(o.status.success(), "{o:?}");
    assert_eq!(String::from_utf8_lossy(&o.stdout), format!("{ALL}\n"));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(
        err.contains("origin/master") && err.contains("every suite"),
        "{err}"
    );
}

#[test]
fn a_missing_base_fails_and_says_so() {
    let r = repo("no-base");
    let o = run(&r, &["--base", "origin/nowhere"]);
    assert_eq!(o.status.code(), Some(1), "{o:?}");
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("origin/nowhere"), "{err}");
    // An explicit --base never falls back, origin/master included.
    let o = run(&r, &["--base", "origin/master"]);
    assert_eq!(o.status.code(), Some(1), "{o:?}");
}

/// Git's own reason for a missing merge base reaches stderr.
#[test]
fn gits_reason_for_no_merge_base_is_shown() {
    let r = repo("git-reason");
    let o = run(&r, &["--base", "nowhere"]);
    assert_eq!(o.status.code(), Some(1), "{o:?}");
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(
        err.contains("fatal: Not a valid object name nowhere"),
        "{err}"
    );
}

/// A repo whose `origin` is a real (bare) remote with `master`, on a branch
/// `topic` cut from it with one committed ruby change.
fn with_origin(test: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("gate-scope-{test}"));
    let _ = std::fs::remove_dir_all(&d);
    let r = d.join("repo");
    std::fs::create_dir_all(&r).unwrap();
    git(&r, &["init", "-q", "-b", "master"]);
    for path in ["bindings/ruby/lib/a.rb", "bindings/python/src/a.py"] {
        write(&r, path, &format!("{path}\n"));
    }
    git(&r, &["add", "."]);
    git(&r, &["commit", "-q", "-m", "test: base"]);
    let origin = d.join("origin.git");
    git(
        &d,
        &["clone", "-q", "--bare", "repo", origin.to_str().unwrap()],
    );
    git(&r, &["remote", "add", "origin", origin.to_str().unwrap()]);
    git(&r, &["fetch", "-q", "origin"]);
    git(&r, &["switch", "-q", "-c", "topic"]);
    write(&r, "bindings/ruby/lib/a.rb", "changed\n");
    git(&r, &["commit", "-qam", "test: ruby"]);
    r
}

/// The control for the fallback: with origin/master there, the no-option
/// run gives exactly the change's suite and says nothing.
#[test]
fn with_origin_master_the_default_run_gives_the_changes_suite() {
    let r = with_origin("origin");
    let o = run(&r, &[]);
    assert!(o.status.success(), "{o:?}");
    assert_eq!(String::from_utf8_lossy(&o.stdout), "ruby\n");
    assert_eq!(String::from_utf8_lossy(&o.stderr), "");
}

/// A local branch named `origin/master` doesn't stand in for the remote's.
#[test]
fn a_local_branch_named_origin_master_is_not_the_base() {
    let r = with_origin("shadow");
    git(&r, &["branch", "origin/master", "HEAD"]);
    let o = run(&r, &[]);
    assert!(o.status.success(), "{o:?}");
    assert_eq!(String::from_utf8_lossy(&o.stdout), "ruby\n");
    // Not even git's "refname is ambiguous" warning.
    assert_eq!(String::from_utf8_lossy(&o.stderr), "");
}

/// With no remote-tracking origin/master, a branch, tag or other ref whose
/// name merely spells it out isn't taken for it: every suite runs, with
/// the warning.
#[test]
fn a_ref_that_only_spells_out_origin_master_is_not_the_base() {
    for (i, lookalike) in [
        &["branch", "refs/remotes/origin/master", "HEAD"][..],
        &["tag", "refs/remotes/origin/master", "HEAD"],
        &["update-ref", "refs/refs/remotes/origin/master", "HEAD"],
    ]
    .into_iter()
    .enumerate()
    {
        let r = repo(&format!("lookalike-{i}"));
        write(&r, "bindings/ruby/lib/a.rb", "changed\n");
        git(&r, &["commit", "-qam", "test: ruby"]);
        git(&r, lookalike);
        let o = run(&r, &[]);
        assert!(o.status.success(), "{lookalike:?}: {o:?}");
        assert_eq!(
            String::from_utf8_lossy(&o.stdout),
            format!("{ALL}\n"),
            "{lookalike:?}"
        );
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(err.contains("every suite runs"), "{lookalike:?}: {err}");
    }
}

/// From a subdirectory, the whole repo's changes count, untracked files
/// outside that directory and a `diff.relative` config included.
#[test]
fn a_run_from_a_subdirectory_sees_the_whole_repo() {
    let r = with_origin("subdir");
    // A committed change outside the directory it runs from, too.
    write(&r, "bindings/node/ts/a.ts", "committed\n");
    git(&r, &["add", "."]);
    git(&r, &["commit", "-qm", "test: node"]);
    write(&r, "bindings/python/src/new.py", "untracked\n");
    let o = common::output_within(
        Command::new(root().join("scripts/gate-scope"))
            .current_dir(r.join("bindings/ruby"))
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .env_remove("GIT_COMMON_DIR")
            .env("GIT_CONFIG_COUNT", "1")
            .env("GIT_CONFIG_KEY_0", "diff.relative")
            .env("GIT_CONFIG_VALUE_0", "true"),
    );
    assert!(o.status.success(), "{o:?}");
    assert_eq!(String::from_utf8_lossy(&o.stdout), "node python ruby\n");
}

/// The docs a suite's code reads give that suite: the python suite's
/// example tests compare their code with docs/python.md's.
#[test]
fn a_doc_a_suite_reads_gives_that_suite() {
    assert_eq!(scope(&["docs/python.md"]), "python");
    assert_eq!(scope(&["docs/python.md", "docs/rust.md"]), "python");
}

/// A doc gives only the suites whose tests read it: the python suite's
/// product example reads docs/product.md; node's and ruby's only name it.
#[test]
fn a_doc_gives_no_suite_that_only_names_it() {
    assert_eq!(scope(&["docs/product.md"]), "python");
}

/// What a file's code needs from a doc it names: a suite, `always` (any
/// gate: the root crate's tests and the always-run scripts) or `all`
/// (crates/, compiled into every binding, and the shared inputs).
fn reader_needs(path: &str) -> &'static str {
    match path {
        p if p.starts_with("bindings/node/") => "node",
        p if p.starts_with("bindings/python/") => "python",
        p if p.starts_with("bindings/ruby/") => "ruby",
        p if p.starts_with("src/") => "rust",
        "package-files.txt" | "nmax-assumptions" => "rust",
        p if p.starts_with("tests/") => "always",
        "scripts/version-check" | "scripts/actionlint" => "always",
        _ => "all",
    }
}

/// The files the guard scans: every tracked file but the docs, the *.md
/// files, and the mapping and its own test, which name docs as data.
fn is_reader(path: &str) -> bool {
    !path.starts_with("docs/")
        && !path.ends_with(".md")
        && path != "scripts/gate-scope"
        && path != "tests/gate_scope.rs"
}

/// Whether `line` of file `path`, whose first line is `first`, names
/// `name` as a whole file name (not inside a longer one), outside a comment
/// line.
fn names(path: &str, first: &str, line: &str, name: &str) -> bool {
    let t = line.trim_start();
    let file = path.rsplit('/').next().unwrap();
    let js_shebang =
        first.starts_with("#!") && first.split(['/', ' ']).any(|w| w == "bun" || w == "node");
    let c_like = [".rs", ".ts", ".js", ".mjs", ".cjs"]
        .iter()
        .any(|e| file.ends_with(e))
        || (!file.contains('.') && js_shebang);
    let hash = [".py", ".rb", ".sh", ".toml", ".yml", ".yaml"]
        .iter()
        .any(|e| file.ends_with(e))
        || (!file.contains('.') && !js_shebang);
    if (c_like && ["//", "*", "/*"].iter().any(|c| t.starts_with(c)))
        || (hash && t.starts_with('#'))
    {
        return false;
    }
    line.match_indices(name).any(|(i, _)| {
        !line[..i]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    })
}

#[test]
fn the_guard_scans_what_could_read_a_doc() {
    for path in [
        "bindings/python/tests/x.py",
        "crates/nmax/src/lib.rs",
        "tests/cli.rs",
        "scripts/version-check",
        "src/main.rs",
        "justfile",
        ".github/workflows/ci.yml",
        "release/expected.txt",
        "spec/lean/Nmax.lean",
        "Cargo.toml",
        "package-files.txt",
        "nmax-assumptions",
        "mise.toml",
        "LICENSE",
    ] {
        assert!(is_reader(path), "{path}");
    }
    for path in [
        "docs/python.md",
        "docs/decisions/x.txt",
        "README.md",
        "bindings/ruby/README.md",
        "scripts/gate-scope",
        "tests/gate_scope.rs",
    ] {
        assert!(!is_reader(path), "{path}");
    }
    // crates/ is compiled into every binding; the shared inputs feed all.
    for path in [
        "crates/nmax-core/src/lib.rs",
        "justfile",
        ".github/workflows/ci.yml",
        "release/expected.txt",
        "spec/lean/Nmax.lean",
        "Cargo.toml",
        "mise.toml",
        "about.hbs",
    ] {
        assert_eq!(reader_needs(path), "all", "{path}");
    }
    // The root crate's own lists, checked by the rust suite.
    for path in ["package-files.txt", "nmax-assumptions"] {
        assert_eq!(reader_needs(path), "rust", "{path}");
    }
}

#[test]
fn a_comment_is_a_comment_only_in_its_own_language() {
    let rs_doc = "#![doc = include_str!(\"../README.md\")]";
    assert!(names("crates/x/src/lib.rs", "", rs_doc, "README.md"));
    assert!(names(
        "bindings/node/ts/x.ts",
        "",
        "const p = \"docs/product.md\";",
        "product.md"
    ));
    assert!(!names(
        "crates/x/src/lib.rs",
        "",
        "// see docs/python.md",
        "python.md"
    ));
    assert!(!names(
        "bindings/node/ts/x.ts",
        "",
        " * docs/product.md",
        "product.md"
    ));
    assert!(!names(
        "bindings/python/x.py",
        "",
        "# docs/python.md",
        "python.md"
    ));
    assert!(!names(
        "bindings/ruby/x.rb",
        "",
        "  # docs/ruby.md",
        "ruby.md"
    ));
    assert!(!names(
        "scripts/x",
        "#!/usr/bin/env bash",
        "# docs/rust.md",
        "rust.md"
    ));
    // An extensionless script's language is its shebang's: `//` is a
    // comment under bun or node, not under bash.
    for js in ["#!/usr/bin/env bun", "#!/usr/bin/env node"] {
        assert!(
            !names("scripts/x", js, "// docs/rust.md", "rust.md"),
            "{js}"
        );
        assert!(
            !names("scripts/x", js, " * docs/rust.md", "rust.md"),
            "{js}"
        );
        assert!(
            names("scripts/x", js, "read(\"docs/rust.md\")", "rust.md"),
            "{js}"
        );
    }
    assert!(names(
        "scripts/x",
        "#!/usr/bin/env bash",
        "// docs/rust.md",
        "rust.md"
    ));
    assert!(!names(
        "crates/x/src/lib.rs",
        "",
        "let p = \"xpython.md\";",
        "python.md"
    ));
}

/// The suites, in order, that readers with these needs take; `always` when
/// they need no suite but some need the always-run checks; empty for none.
fn suites_needed(needs: &[&str]) -> String {
    let all = needs.contains(&"all");
    let mut out: Vec<&str> = ["rust", "node", "python", "ruby"]
        .into_iter()
        .filter(|s| all || needs.contains(s))
        .collect();
    if out.is_empty() && needs.contains(&"always") {
        out.push("always");
    }
    out.join(" ")
}

#[test]
fn readers_needs_combine_as_the_mapping_does() {
    assert_eq!(suites_needed(&[]), "");
    assert_eq!(suites_needed(&["always"]), "always");
    assert_eq!(suites_needed(&["always", "ruby"]), "ruby");
    assert_eq!(suites_needed(&["ruby", "python", "ruby"]), "python ruby");
    assert_eq!(suites_needed(&["node", "all"]), ALL);
}

/// Files that name a doc outside a comment without reading it, as
/// (doc, file): the guard counts every other naming as a read.
const NAMED_NOT_READ: &[(&str, &str)] = &[
    // A test's name and a toy claim's context, "product.md §5's example".
    (
        "docs/product.md",
        "bindings/node/ts/tests/integration/product-example.test.ts",
    ),
    (
        "docs/product.md",
        "bindings/ruby/spec/integration/product_example_spec.rb",
    ),
    (
        "docs/product.md",
        "bindings/ruby/spec/support/product_example.rb",
    ),
];

/// Every doc (docs/** or a root *.md) maps to exactly what the tracked
/// files that read it need, and to nothing when none does, so a new test
/// reading a doc can't be skipped by its scope and a doc edit runs no
/// suite that doesn't read it. A file that names a doc by its literal file
/// name outside a comment reads it, unless `NAMED_NOT_READ` says otherwise.
/// Every tracked file but the docs, the *.md files and the mapping's own two
/// files is scanned; one that isn't UTF-8 fails it rather than being
/// skipped. What it can't see: a doc named other than by its literal base
/// name (`python.md`), such as a glob over `docs/` or a built path
/// (`format!("{lang}.md")`); a mention on a comment line (`//`, `*`, `/*`
/// or `#`, per language, an extensionless file's from its shebang), even a
/// doctest's read; and a README.md under a binding, which is that binding's
/// code anyway.
#[test]
fn every_doc_gives_exactly_what_its_readers_need() {
    let files = git(root(), &["ls-files"]);
    let files: Vec<&str> = files.lines().collect();
    let docs: Vec<&str> = files
        .iter()
        .copied()
        .filter(|f| f.starts_with("docs/") || (!f.contains('/') && f.ends_with(".md")))
        .collect();
    assert!(docs.len() > 5, "{docs:?}");
    // (doc, reader, what the reader needs)
    let mut found: Vec<(&str, &str, &str)> = Vec::new();
    for reader in files.iter().copied().filter(|f| is_reader(f)) {
        // A tracked file deleted from the working tree reads nothing; one
        // that isn't UTF-8 still fails.
        let text = match std::fs::read_to_string(root().join(reader)) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            r => r.unwrap_or_else(|e| panic!("{reader}: {e}")),
        };
        for doc in &docs {
            let base = doc.rsplit('/').next().unwrap();
            let first = text.lines().next().unwrap_or("");
            if text.lines().any(|l| names(reader, first, l, base)) {
                found.push((doc, reader, reader_needs(reader)));
            }
        }
    }
    // Known reads, each by the file that reads it, so the scan provably
    // covers each kind of reader: a binding, an always-run script, the root
    // tests, crates/.
    for want in [
        (
            "docs/python.md",
            "bindings/python/tests/integration/test_strict_mode_example.py",
            "python",
        ),
        ("CHANGELOG.md", "scripts/version-check", "always"),
        ("CHANGELOG.md", "tests/version_agree.rs", "always"),
        ("README.md", "crates/nmax/tests/readme_example.rs", "all"),
        (
            "docs/product.md",
            "bindings/python/tests/integration/test_product_example.py",
            "python",
        ),
    ] {
        assert!(found.contains(&want), "the scan missed {want:?}: {found:?}");
    }
    for named in NAMED_NOT_READ {
        assert!(
            found.iter().any(|&(d, r, _)| (d, r) == *named),
            "{named:?} no longer names its doc: drop it from NAMED_NOT_READ"
        );
    }
    for doc in &docs {
        let reads: Vec<(&str, &str)> = found
            .iter()
            .filter(|&&(d, r, _)| d == *doc && !NAMED_NOT_READ.contains(&(d, r)))
            .map(|&(_, r, need)| (r, need))
            .collect();
        let needs: Vec<&str> = reads.iter().map(|&(_, need)| need).collect();
        assert_eq!(
            scope(&[doc]),
            suites_needed(&needs),
            "{doc}, read by {reads:?}"
        );
    }
}
