//! Every test that writes an executable and runs it holds the write/spawn
//! lock (`tests/common`, `tests/write_spawn_lock.rs`). Read as text, so it
//! sees only the forms it names:
//!
//! - No Rust file under `tests/` or `crates/*/tests/` but `tests/common`
//!   makes a file executable or copies one (MAKES_EXECUTABLE): executables
//!   are written with `write_exec`, which holds the lock.
//! - A test binary under `tests/` that calls `write_exec`, its `mod` files
//!   included, spawns only through `common::spawn` or `output_within`: none
//!   of SPAWNS appears in it, so no child it forks can inherit the
//!   descriptor of a file being written.
//!
//! Not seen: a file written over an executable that already exists (it
//! keeps its mode), a spawn from code the test calls in another crate, and
//! a spawn or mode change spelled another way. This file names the forms and
//! is left out of both scans; it writes and spawns nothing.

use std::path::{Path, PathBuf};

const MAKES_EXECUTABLE: &[&str] = &[
    "set_permissions",
    "PermissionsExt",
    "OpenOptionsExt",
    "fs::copy",
    "chmod",
];

const SPAWNS: &[&str] = &[
    ".spawn()",
    ".output()",
    ".status()",
    "Command::spawn",
    "Command::output",
    "Command::status",
    "assert_cmd",
    "cargo_bin",
];

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn exempt(path: &Path) -> bool {
    path == root().join("tests/common/mod.rs") || path == root().join("tests/write_spawn_guard.rs")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Every Rust file under `tests/` and each `crates/*/tests/`.
fn test_files() -> Vec<PathBuf> {
    let mut files = Vec::new();
    rust_files(&root().join("tests"), &mut files);
    for krate in std::fs::read_dir(root().join("crates")).unwrap() {
        let tests = krate.unwrap().path().join("tests");
        if tests.is_dir() {
            rust_files(&tests, &mut files);
        }
    }
    files.sort();
    files
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// `file`'s text and that of every `mod x;` it declares (`<dir>/x/mod.rs`
/// or `<dir>/x.rs`, recursively), but `tests/common`'s.
fn binary_text(file: &Path) -> String {
    let text = read(file);
    assert!(
        !text.contains("#[path"),
        "{}: a #[path] mod",
        file.display()
    );
    let dir = file.parent().unwrap();
    let mut all = text.clone();
    for line in text.lines() {
        let Some(name) = line
            .trim()
            .trim_start_matches("pub ")
            .strip_prefix("mod ")
            .and_then(|r| r.strip_suffix(';'))
        else {
            continue;
        };
        let nested = dir.join(name).join("mod.rs");
        let flat = dir.join(format!("{name}.rs"));
        let module = if nested.is_file() { nested } else { flat };
        assert!(
            module.is_file(),
            "{}: no file for mod {name}",
            file.display()
        );
        if !exempt(&module) {
            all.push_str(&binary_text(&module));
        }
    }
    all
}

fn relative(path: &Path) -> PathBuf {
    path.strip_prefix(root()).unwrap().to_path_buf()
}

fn hits(text: &str, tokens: &[&str]) -> Vec<String> {
    tokens
        .iter()
        .filter(|t| text.contains(*t))
        .map(|t| t.to_string())
        .collect()
}

#[test]
fn only_tests_common_makes_a_file_executable() {
    let files = test_files();
    assert!(
        files.contains(&root().join("tests/path_check.rs")),
        "{files:?}"
    );
    let found: Vec<(PathBuf, Vec<String>)> = files
        .into_iter()
        .filter(|f| !exempt(f))
        .map(|f| {
            let h = hits(&read(&f), MAKES_EXECUTABLE);
            (relative(&f), h)
        })
        .filter(|(_, h)| !h.is_empty())
        .collect();
    assert_eq!(
        found,
        Vec::new(),
        "write executables with common::write_exec, and copy files as bytes \
         (std::fs::write of std::fs::read, as release_artifacts.rs's copy_file), not fs::copy"
    );
}

#[test]
fn a_test_binary_that_writes_executables_spawns_only_under_the_lock() {
    let mut writers = Vec::new();
    let mut found: Vec<(PathBuf, Vec<String>)> = Vec::new();
    for entry in std::fs::read_dir(root().join("tests")).unwrap() {
        let file = entry.unwrap().path();
        if file.extension().is_none_or(|e| e != "rs") || exempt(&file) {
            continue;
        }
        let text = binary_text(&file);
        if !text.contains("write_exec(") {
            continue;
        }
        writers.push(relative(&file));
        let h = hits(&text, SPAWNS);
        if !h.is_empty() {
            found.push((relative(&file), h));
        }
    }
    for known in ["tests/path_check.rs", "tests/registry_scripts.rs"] {
        assert!(writers.contains(&PathBuf::from(known)), "{writers:?}");
    }
    found.sort();
    assert_eq!(
        found,
        Vec::new(),
        "a test binary that calls write_exec spawns only through common::spawn or \
         common::output_within"
    );
}
