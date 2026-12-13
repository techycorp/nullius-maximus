//! `.github/workflows/ci.yml`'s shape (AGENTS.md, "CI and the gate's
//! suites"): only pull requests run it, never a push to master; a `scope`
//! job maps the PR's changes to the gate's suites (`scripts/gate-scope`
//! against the merge base with the PR's base); the `check` matrix, whose
//! three job names are the ruleset's required checks, always reports, runs
//! `just gate` with those suites, and skips every step when there are none,
//! so a docs-only PR still gets its required checks, green. Read as text,
//! line by line: the file is flat enough.

use std::path::Path;

fn workflow() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(".github/workflows/ci.yml");
    std::fs::read_to_string(path).unwrap()
}

/// The workflow's lines without comments or blank lines.
fn lines(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|l| !l.trim_start().starts_with('#') && !l.trim().is_empty())
        .collect()
}

fn indent(l: &str) -> usize {
    l.len() - l.trim_start().len()
}

/// The lines below the key `key:` at `depth` spaces, up to the next key at
/// that depth or less; the key must be there once.
fn block<'a>(ls: &[&'a str], key: &str, depth: usize) -> Vec<&'a str> {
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
fn children(ls: &[&str], key: &str, depth: usize) -> Vec<String> {
    block(ls, key, depth)[1..]
        .iter()
        .filter(|l| indent(l) == depth + 2 && !l.trim_start().starts_with('-'))
        .map(|l| l.trim().split(':').next().unwrap().to_owned())
        .collect()
}

/// A job's steps, each as its lines.
fn steps<'a>(job: &[&'a str]) -> Vec<Vec<&'a str>> {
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
fn field<'a>(step: &[&'a str], key: &str) -> Option<&'a str> {
    step.iter().find_map(|l| {
        let t = l.trim_start().trim_start_matches("- ");
        t.strip_prefix(&format!("{key}:")).map(str::trim)
    })
}

const ON_SUITES: &str = "needs.scope.outputs.suites != ''";

#[test]
fn only_pull_requests_run_it() {
    let text = workflow();
    assert_eq!(children(&lines(&text), "on", 0), ["pull_request"]);
}

#[test]
fn it_reads_the_repo_and_nothing_more() {
    let text = workflow();
    let ls = lines(&text);
    assert_eq!(children(&ls, "permissions", 0), ["contents"]);
    assert!(ls.contains(&"  contents: read"), "{ls:?}");
    for word in ["secrets.", "write", "self-hosted", "CHECKS_RUNNER"] {
        assert!(!text.contains(word), "the workflow names {word}");
    }
}

#[test]
fn every_action_is_pinned_by_a_full_sha() {
    let text = workflow();
    let uses: Vec<&str> = lines(&text)
        .into_iter()
        .filter_map(|l| {
            l.trim_start()
                .trim_start_matches("- ")
                .strip_prefix("uses: ")
        })
        .collect();
    assert!(uses.len() >= 4, "{uses:?}");
    for u in uses {
        let sha = u.split('@').nth(1).unwrap_or("").split(' ').next().unwrap();
        assert!(
            sha.len() == 40 && sha.chars().all(|c| c.is_ascii_hexdigit()),
            "{u}"
        );
    }
}

#[test]
fn the_scope_job_maps_the_changes_against_the_merge_base_with_the_base() {
    let text = workflow();
    let ls = lines(&text);
    assert_eq!(children(&ls, "jobs", 0), ["scope", "check"]);
    let job = block(&ls, "scope", 2);
    assert!(
        job.contains(&"      suites: ${{ steps.scope.outputs.suites }}"),
        "{job:?}"
    );
    let steps = steps(&job);
    let checkout = &steps[0];
    assert!(
        field(checkout, "uses")
            .unwrap()
            .starts_with("actions/checkout@")
    );
    assert_eq!(field(checkout, "fetch-depth"), Some("0"), "{checkout:?}");
    assert_eq!(field(checkout, "persist-credentials"), Some("false"));
    let scope = steps
        .iter()
        .find(|s| field(s, "id") == Some("scope"))
        .expect("a step with id scope");
    let body = scope.join("\n");
    assert!(
        body.contains("BASE: ${{ github.event.pull_request.base.sha }}"),
        "{body}"
    );
    assert!(
        body.contains("scripts/gate-scope --base \"$BASE\""),
        "{body}"
    );
    assert!(body.contains(">>\"$GITHUB_OUTPUT\""), "{body}");
}

#[test]
fn the_check_matrix_always_reports_under_the_required_names() {
    let text = workflow();
    let ls = lines(&text);
    let job = block(&ls, "check", 2);
    assert!(
        job.contains(&"    name: check (${{ matrix.os }})"),
        "{job:?}"
    );
    assert!(job.contains(&"        os: [ubuntu-24.04, ubuntu-24.04-arm, macos-latest]"));
    assert!(job.contains(&"    needs: scope"), "{job:?}");
    // Even when scope fails, so the required checks report (red) instead of
    // being skipped.
    assert!(job.contains(&"    if: ${{ !cancelled() }}"), "{job:?}");
}

#[test]
fn the_check_jobs_first_step_fails_unless_scope_succeeded() {
    let text = workflow();
    let ls = lines(&text);
    let steps = steps(&block(&ls, "check", 2));
    let first = steps[0].join("\n");
    assert_eq!(field(&steps[0], "if"), None, "{first}");
    assert!(
        first.contains("RESULT: ${{ needs.scope.result }}"),
        "{first}"
    );
    assert!(
        first.contains("[ \"$RESULT\" = success ] || exit 1"),
        "{first}"
    );
}

/// Any non-empty scope runs them, `always` (the always-run checks, no
/// suite) included; only an empty one skips them. Nothing else in the
/// condition can widen it.
#[test]
fn every_other_check_step_runs_exactly_when_the_scope_is_not_empty() {
    let text = workflow();
    let ls = lines(&text);
    let steps = steps(&block(&ls, "check", 2));
    assert!(steps.len() > 5, "{steps:?}");
    let macos = format!("runner.os == 'macOS' && {ON_SUITES}");
    for s in &steps[1..] {
        let cond = field(s, "if").unwrap_or_else(|| panic!("no if: {s:?}"));
        assert!(cond == ON_SUITES || cond == macos, "{s:?}");
    }
}

#[test]
fn the_gate_step_runs_the_scoped_suites() {
    let text = workflow();
    let ls = lines(&text);
    let steps = steps(&block(&ls, "check", 2));
    let gate = steps
        .iter()
        .find(|s| field(s, "name") == Some("Gate"))
        .expect("a Gate step");
    assert_eq!(field(gate, "run"), Some("just gate $SUITES"), "{gate:?}");
    assert_eq!(
        field(gate, "SUITES"),
        Some("${{ needs.scope.outputs.suites }}"),
        "{gate:?}"
    );
}
