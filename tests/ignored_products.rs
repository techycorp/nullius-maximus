//! Every build product the gates write into the tree, on macOS or on Linux,
//! is ignored by a tracked `.gitignore`. An unignored product dirties the
//! tree, so a later build in the same gate stamps its commit `-dirty` and
//! the gate memo never records (the archive's linux-gate plan, F1).
//!
//! No personal exclude can make it pass: git runs with
//! `core.excludesFile=/dev/null` (which also replaces git's default
//! excludes file, `~/.config/git/ignore`), and the pattern `check-ignore -v`
//! names must come from a tracked `.gitignore`, never `info/exclude`, and
//! must not be a negation (`!…`), for which git also exits 0. `check-ignore`
//! runs no hook. Every spawn is bounded.
//!
//! The tool caches (`.pytest_cache`, `.mypy_cache`, `.ruff_cache`) are left
//! out: each tool writes its own `.gitignore` into its cache, ignoring it.

mod bounded;

use std::path::Path;

use bounded::{git_cmd, run};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// The Ruby ABIs the gem ships, from `bindings/ruby/ruby-abis.txt`, as minors.
fn minors() -> Vec<String> {
    let text = std::fs::read_to_string(root().join("bindings/ruby/ruby-abis.txt")).unwrap();
    let minors: Vec<String> = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.trim().rsplit_once('.').unwrap().0.to_owned())
        .collect();
    assert_eq!(minors.len(), 5, "bindings/ruby/ruby-abis.txt: {minors:?}");
    minors
}

/// The products, by the names each OS's build gives them.
fn products() -> Vec<String> {
    let mut paths: Vec<String> = [
        "bindings/ruby/lib/nmax/nmax.bundle",
        "bindings/ruby/lib/nmax/nmax.so",
        "bindings/ruby/lib/nmax/build.json",
        "bindings/ruby/lib/nmax_test/nmax_test.bundle",
        "bindings/ruby/lib/nmax_test/nmax_test.so",
        "bindings/node/ts/native/build.json",
        "bindings/python/.coverage",
        "bindings/python/.coverage.x",
        "bindings/python/.venv/bin/python",
        "bindings/python/.hypothesis/examples/x",
        "bindings/python/src/nmax/__pycache__/x.cpython-313.pyc",
        "bindings/python/tests/__pycache__/x.cpython-313.pyc",
        "target/debug/nmax",
        "bindings/ruby/target/release/x",
        "bindings/ruby/tmp/bundle/x",
        "bindings/ruby/pkg/techycorp-nmax-0.0.0.gem",
        "node_modules/x/package.json",
        "bindings/node/node_modules/x/package.json",
        "bindings/node/ts/red/node_modules/x/package.json",
        "spec/lean/.lake/build/x",
    ]
    .map(str::to_owned)
    .to_vec();
    for minor in minors() {
        paths.push(format!("bindings/ruby/lib/nmax/{minor}/nmax.bundle"));
        paths.push(format!("bindings/ruby/lib/nmax/{minor}/nmax.so"));
    }
    for platform in ["darwin-arm64", "linux-arm64-gnu", "linux-x64-gnu"] {
        paths.push(format!("bindings/node/ts/native/nmax.{platform}.node"));
        paths.push(format!("bindings/node/ts/native/nmax-test.{platform}.node"));
        paths.push(format!("bindings/node/npm/{platform}/nmax.{platform}.node"));
        paths.push(format!("bindings/node/npm/{platform}/build.json"));
    }
    paths.push("bindings/python/src/nmax/_core.abi3.so".to_owned());
    for os in ["darwin", "aarch64-linux-gnu", "x86_64-linux-gnu"] {
        paths.push(format!(
            "bindings/python/src/nmax/_core.cpython-313-{os}.so"
        ));
    }
    paths
}

/// The source file and pattern of `check-ignore -v`'s line for `path`,
/// `<source>:<line>:<pattern>\t<path>`. git exits 0 for the last matching
/// pattern even when it is a negation (`!…`), which re-includes the path.
fn matched(out: &str, path: &str) -> (String, String) {
    let line = out.trim_end_matches('\n');
    let (head, named) = line
        .split_once('\t')
        .unwrap_or_else(|| panic!("check-ignore -v {path}: no tab in {line:?}"));
    assert_eq!(named, path, "check-ignore -v named another path: {line:?}");
    let mut parts = head.splitn(3, ':');
    let (source, number, pattern) = (parts.next(), parts.next(), parts.next());
    let (Some(source), Some(number), Some(pattern)) = (source, number, pattern) else {
        panic!("check-ignore -v {path}: not source:line:pattern: {line:?}");
    };
    assert!(
        !source.is_empty() && number.parse::<u32>().is_ok() && !pattern.is_empty(),
        "check-ignore -v {path}: {line:?}"
    );
    (source.to_owned(), pattern.to_owned())
}

/// Whether git tracks `path`.
fn tracked(d: &Path, path: &str) -> bool {
    let o = run(d, "ls-files", git_cmd(root(), &["ls-files", "--", path]));
    assert_eq!(o.code, Some(0), "git ls-files {path}: {}", o.err);
    o.out.trim() == path
}

#[test]
fn every_build_product_is_ignored_by_a_tracked_gitignore() {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join("ignored-products");
    let paths = products();
    assert_eq!(paths.len(), 46, "{paths:?}");
    let mut wrong = Vec::new();
    for path in &paths {
        let o = run(
            &d,
            "check-ignore",
            git_cmd(
                root(),
                &[
                    "-c",
                    "core.excludesFile=/dev/null",
                    "check-ignore",
                    "-v",
                    "--",
                    path,
                ],
            ),
        );
        match o.code {
            Some(0) => {
                let (source, pattern) = matched(&o.out, path);
                if pattern.starts_with('!') {
                    wrong.push(format!("{path}: re-included by {source}'s {pattern}"));
                } else if !(source.ends_with(".gitignore") && tracked(&d, &source)) {
                    wrong.push(format!(
                        "{path}: ignored by {source}, not a tracked .gitignore"
                    ));
                }
            }
            Some(1) => wrong.push(format!("{path}: not ignored")),
            code => panic!("git check-ignore {path}: {code:?}: {}", o.err),
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
