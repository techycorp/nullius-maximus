//! The release workflow as it first lands (P2's plan, part 7, "Dry run"):
//! inert. It is merged to master so later dry runs can be dispatched against
//! a branch (crates/nmax/tests/github_actions.rs), and until the full
//! workflow replaces it, it can't publish: only `workflow_dispatch` runs it,
//! it holds no environment, no id-token and no write permission, its checkout
//! keeps no credentials, it caches nothing, and every action is pinned by a
//! full SHA. Read as text, line by line: the file is small and flat. The full
//! workflow's graph check (`scripts/release/workflow-check`) replaces this.

use std::path::Path;

fn workflow() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(".github/workflows/release.yml");
    assert!(path.is_file(), "no {}", path.display());
    std::fs::read_to_string(path).unwrap()
}

/// The workflow's lines without comments or blank lines.
fn lines(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|l| !l.trim_start().starts_with('#') && !l.trim().is_empty())
        .collect()
}

/// The keys one level below `on:`.
fn triggers(text: &str) -> Vec<String> {
    let ls = lines(text);
    let start = ls
        .iter()
        .position(|l| *l == "on:")
        .expect("a top-level `on:`");
    ls[start + 1..]
        .iter()
        .take_while(|l| l.starts_with(' '))
        .filter(|l| l.starts_with("  ") && !l.starts_with("   "))
        .map(|l| l.trim().trim_end_matches(':').to_owned())
        .collect()
}

#[test]
fn only_a_manual_dispatch_runs_it() {
    assert_eq!(triggers(&workflow()), ["workflow_dispatch"]);
}

#[test]
fn it_reads_the_repo_and_nothing_more() {
    let text = workflow();
    let ls = lines(&text);
    let start = ls
        .iter()
        .position(|l| *l == "permissions:")
        .expect("top-level permissions");
    assert_eq!(ls[start + 1].trim(), "contents: read");
    assert!(!ls[start + 2].starts_with("  "), "{}", ls[start + 2]);
    let permissions = ls.iter().filter(|l| l.trim() == "permissions:").count();
    assert_eq!(permissions, 1, "a job sets its own permissions");
    for word in ["environment:", "id-token", "write", "secrets."] {
        assert!(
            !ls.iter().any(|l| l.contains(word)),
            "the workflow names {word}"
        );
    }
}

#[test]
fn every_action_is_pinned_by_a_full_sha_with_its_version() {
    let text = workflow();
    let uses: Vec<&str> = lines(&text)
        .into_iter()
        .filter(|l| l.trim_start().trim_start_matches("- ").starts_with("uses:"))
        .collect();
    assert!(!uses.is_empty());
    for l in uses {
        let spec = l.split("uses:").nth(1).unwrap().trim();
        let (action, rest) = spec.split_once('@').expect("an @ pin");
        let (sha, comment) = rest.split_once(" # ").expect("a version comment");
        assert!(action.contains('/'), "{l}");
        assert_eq!(sha.len(), 40, "{l}");
        assert!(
            sha.chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
            "{l}"
        );
        assert!(comment.starts_with('v'), "{l}");
    }
}

#[test]
fn its_checkout_keeps_no_credentials_and_nothing_is_cached() {
    let text = workflow();
    let ls = lines(&text);
    let checkouts = ls
        .iter()
        .filter(|l| l.contains("uses: actions/checkout@"))
        .count();
    assert_eq!(checkouts, 1);
    assert_eq!(
        ls.iter()
            .filter(|l| l.trim() == "persist-credentials: false")
            .count(),
        1
    );
    assert!(
        ls.iter().any(|l| l.trim() == "cache: false"),
        "mise-action caches unless told not to"
    );
    for cache in ["actions/cache", "rust-cache", "cache_save"] {
        assert!(!text.contains(cache), "{cache}");
    }
}

#[test]
fn it_runs_on_github_hosted_runners_and_checks_the_version() {
    let text = workflow();
    let ls = lines(&text);
    let runners: Vec<&str> = ls
        .iter()
        .filter(|l| l.trim().starts_with("runs-on:"))
        .map(|l| l.trim().trim_start_matches("runs-on:").trim())
        .collect();
    assert_eq!(runners, ["ubuntu-24.04"]);
    assert!(!text.contains("CHECKS_RUNNER") && !text.contains("self-hosted"));
    assert!(
        ls.iter().any(|l| l.contains("scripts/version-check")),
        "verify-version runs version-check"
    );
}
