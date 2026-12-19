//! `scripts/gate-split`: a scope in (`scripts/gate-scope`'s words: `rust`,
//! `node`, `python`, `ruby` in that order, or `always` alone, or nothing),
//! the two macOS halves' shares out, as `half1=<suites>` and
//! `half2=<suites>` lines for `$GITHUB_OUTPUT`. Half 1 takes `rust` and
//! `node`, half 2 `python` and `ruby` (the balance ADR 0007 measured);
//! `always` alone goes to half 1. Together the halves are the scope, and no
//! suite is in both. AGENTS.md, "CI and the gate's suites".

mod common;

use std::path::Path;
use std::process::{Command, Output};

const SUITES: [&str; 4] = ["rust", "node", "python", "ruby"];
const FIRST: [&str; 3] = ["rust", "node", "always"];

fn run(args: &[&str]) -> Output {
    common::output_within(
        Command::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/gate-split")).args(args),
    )
}

/// The two halves for `scope`, each as its words.
fn halves(scope: &[&str]) -> (Vec<String>, Vec<String>) {
    let o = run(scope);
    assert!(o.status.success(), "gate-split {scope:?}: {o:?}");
    let out = String::from_utf8(o.stdout).unwrap();
    let ls: Vec<&str> = out.lines().collect();
    assert_eq!(ls.len(), 2, "{scope:?}: {out:?}");
    assert!(out.ends_with('\n'), "{out:?}");
    let words = |l: &str, key: &str| -> Vec<String> {
        l.strip_prefix(&format!("{key}="))
            .unwrap_or_else(|| panic!("{scope:?}: {l:?} is not {key}="))
            .split(' ')
            .filter(|w| !w.is_empty())
            .map(str::to_owned)
            .collect()
    };
    (words(ls[0], "half1"), words(ls[1], "half2"))
}

/// Every scope gate-scope can give: each subset of the suites, in order,
/// and `always` alone (the empty subset is the docs-only scope).
fn every_scope() -> Vec<Vec<&'static str>> {
    let mut out: Vec<Vec<&str>> = (0..16u8)
        .map(|bits| {
            SUITES
                .iter()
                .enumerate()
                .filter(|(i, _)| bits & (1 << i) != 0)
                .map(|(_, s)| *s)
                .collect()
        })
        .collect();
    out.push(vec!["always"]);
    out
}

#[test]
fn the_halves_together_are_the_scope_and_share_no_suite() {
    for scope in every_scope() {
        let (one, two) = halves(&scope);
        let want_one: Vec<&str> = scope
            .iter()
            .copied()
            .filter(|s| FIRST.contains(s))
            .collect();
        let want_two: Vec<&str> = scope
            .iter()
            .copied()
            .filter(|s| !FIRST.contains(s))
            .collect();
        assert_eq!(one, want_one, "half 1 of {scope:?}");
        assert_eq!(two, want_two, "half 2 of {scope:?}");
        // The union, in the scope's order, is the scope; nothing is in both.
        let mut union: Vec<&str> = one.iter().chain(&two).map(String::as_str).collect();
        union.sort_by_key(|s| scope.iter().position(|w| w == s));
        assert_eq!(union, scope, "{scope:?}");
        assert!(one.iter().all(|s| !two.contains(s)), "{scope:?}");
    }
}

/// A docs-only change: both halves empty, so both skip their setup.
#[test]
fn an_empty_scope_gives_two_empty_halves() {
    let o = run(&[]);
    assert!(o.status.success(), "{o:?}");
    assert_eq!(String::from_utf8(o.stdout).unwrap(), "half1=\nhalf2=\n");
}

/// `always` alone (the always-run checks, no suite) runs once, in half 1.
#[test]
fn always_alone_goes_to_the_first_half() {
    let o = run(&["always"]);
    assert!(o.status.success(), "{o:?}");
    assert_eq!(
        String::from_utf8(o.stdout).unwrap(),
        "half1=always\nhalf2=\n"
    );
}

/// A word that is no suite fails, as `just gate` does, and prints no half:
/// an unknown suite must not drop out of both halves unseen.
#[test]
fn a_word_that_is_no_suite_fails() {
    for scope in [&["rust", "rusty"][..], &["all"], &[""]] {
        let o = run(scope);
        assert_eq!(o.status.code(), Some(2), "{scope:?}: {o:?}");
        assert!(o.stdout.is_empty(), "{scope:?}: {o:?}");
        assert!(
            String::from_utf8_lossy(&o.stderr).contains("gate-split: unknown suite"),
            "{scope:?}: {o:?}"
        );
    }
}
