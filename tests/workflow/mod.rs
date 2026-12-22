//! Shared by the workflow shape tests: a workflow read as text, line by
//! line, and its blocks, jobs' steps and fields.

#![allow(dead_code)]

use std::path::Path;

/// `.github/workflows/<name>`'s text.
pub fn read(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(".github/workflows")
        .join(name);
    assert!(path.is_file(), "no {}", path.display());
    std::fs::read_to_string(path).unwrap()
}

/// The workflow's lines without comments or blank lines.
pub fn lines(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|l| !l.trim_start().starts_with('#') && !l.trim().is_empty())
        .collect()
}

pub fn indent(l: &str) -> usize {
    l.len() - l.trim_start().len()
}

/// The lines below the key `key:` at `depth` spaces, up to the next key at
/// that depth or less; the key must be there once.
pub fn block<'a>(ls: &[&'a str], key: &str, depth: usize) -> Vec<&'a str> {
    let head = format!("{}{key}:", " ".repeat(depth));
    let starts: Vec<usize> = ls
        .iter()
        .enumerate()
        .filter(|(_, l)| l.trim_end() == head || l.starts_with(&format!("{head} ")))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(starts.len(), 1, "{key:?} at depth {depth}: {starts:?}");
    let mut out = vec![ls[starts[0]]];
    out.extend(ls[starts[0] + 1..].iter().take_while(|l| indent(l) > depth));
    out
}

/// The keys one level below `key:` (at depth `depth`).
pub fn children(ls: &[&str], key: &str, depth: usize) -> Vec<String> {
    block(ls, key, depth)[1..]
        .iter()
        .filter(|l| indent(l) == depth + 2 && !l.trim_start().starts_with('-'))
        .map(|l| l.trim().split(':').next().unwrap().to_owned())
        .collect()
}

/// A job's steps, each as its lines.
pub fn steps<'a>(job: &[&'a str]) -> Vec<Vec<&'a str>> {
    let ls = block(job, "steps", 4);
    let mut out: Vec<Vec<&str>> = Vec::new();
    for l in &ls[1..] {
        if l.starts_with("      - ") {
            out.push(vec![l]);
        } else {
            out.last_mut().expect("a step").push(l);
        }
    }
    assert!(!out.is_empty(), "no steps");
    out
}

/// The value of `key:` on the step's own level.
pub fn field<'a>(step: &[&'a str], key: &str) -> Option<&'a str> {
    step.iter().find_map(|l| {
        let t = l.trim_start().trim_start_matches("- ");
        t.strip_prefix(&format!("{key}:")).map(str::trim)
    })
}

/// The job's `strategy.matrix.include` items, each as its `key: value`
/// pairs in order; every line is one pair, an item's first at 10 spaces
/// after `- `, its others at 12.
pub fn include<'a>(job: &[&'a str]) -> Vec<Vec<(&'a str, &'a str)>> {
    let strategy = block(job, "strategy", 4);
    let ls = block(&strategy, "include", 8);
    let mut out: Vec<Vec<(&str, &str)>> = Vec::new();
    for l in &ls[1..] {
        let t = l.trim_start();
        let (first, pair) = match t.strip_prefix("- ") {
            Some(rest) => (true, rest),
            None => (false, t),
        };
        assert_eq!(indent(l), if first { 10 } else { 12 }, "{l:?}");
        let (k, v) = pair
            .split_once(": ")
            .unwrap_or_else(|| panic!("not a key: value line: {l:?}"));
        if first {
            out.push(Vec::new());
        }
        out.last_mut().expect("an item").push((k, v));
    }
    out
}

/// The local composite action every workflow but release.yml sets up mise
/// with.
pub const SETUP_MISE: &str = "./.github/actions/setup-mise";

/// The `action.yml` text of the local action `uses` (`./<dir>`).
pub fn read_action(uses: &str) -> String {
    let dir = uses
        .strip_prefix("./")
        .unwrap_or_else(|| panic!("not a local action: {uses}"));
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(dir)
        .join("action.yml");
    assert!(path.is_file(), "no {}", path.display());
    std::fs::read_to_string(path).unwrap()
}

/// Each `uses:` value is pinned by a full commit SHA, or is a local action
/// (`./<dir>`, at the checkout's own commit) whose own `uses:` are, in turn.
pub fn assert_pinned(text: &str) {
    let uses: Vec<&str> = lines(text)
        .into_iter()
        .filter_map(|l| {
            l.trim_start()
                .trim_start_matches("- ")
                .strip_prefix("uses: ")
        })
        .collect();
    assert!(!uses.is_empty(), "no uses");
    for u in uses {
        if u.starts_with("./") {
            assert_pinned(&read_action(u));
            continue;
        }
        let sha = u.split('@').nth(1).unwrap_or("").split(' ').next().unwrap();
        assert!(
            sha.len() == 40 && sha.chars().all(|c| c.is_ascii_hexdigit()),
            "{u}"
        );
    }
}

/// The three sums of a per-runner mise-action `sha256` value, as
/// `(macos-arm64, linux-arm64, linux-x64)`; None unless the value is exactly
/// `${{ runner.os == 'macOS' && '<sum>' || runner.arch == 'ARM64' && '<sum>' || '<sum>' }}`.
pub fn mise_sums(value: &str) -> Option<(&str, &str, &str)> {
    let rest = value.strip_prefix("${{ runner.os == 'macOS' && '")?;
    let (macos, rest) = rest.split_once("' || runner.arch == 'ARM64' && '")?;
    let (arm, rest) = rest.split_once("' || '")?;
    let x64 = rest.strip_suffix("' }}")?;
    Some((macos, arm, x64))
}
