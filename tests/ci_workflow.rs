//! `.github/workflows/ci.yml`'s shape (AGENTS.md, "CI and the gate's
//! suites"): pull requests and the merge queue run it, never a push to
//! master; a `scope` job maps the change to the gate's suites
//! (`scripts/gate-scope` against the merge base with the PR's base, or with
//! the merge group's base) and splits it between two macOS halves
//! (`scripts/gate-split`); the `check` matrix, one job per Linux runner and
//! one per macOS half, always reports, runs `just gate` with its share of
//! that scope, and skips every step when its share is empty, so a docs-only
//! PR or queue entry still gets its required checks, green. The ruleset's
//! required checks are the two Linux jobs and the `macos` job, `check
//! (macos-latest)`, green only when every check job is. Read as text, line
//! by line: the file is flat enough.

mod workflow;

use workflow::{block, children, field, include, lines, steps};

fn workflow() -> String {
    workflow::read("ci.yml")
}

/// A check job's steps after `Scope` run when its share of the scope isn't
/// empty: the scope job's output the job's `share` names, the whole scope
/// (`suites`) for a Linux runner, `half1` or `half2` for a macOS half.
const ON_SUITES: &str = "needs.scope.outputs[matrix.share] != ''";

/// Every pull request, with no filter, and every merge group the queue
/// asks checks of: the queue waits for the required checks on its own
/// `merge_group` run (ADR 0006).
#[test]
fn pull_requests_and_the_merge_queue_run_it() {
    let text = workflow();
    let ls = lines(&text);
    assert_eq!(children(&ls, "on", 0), ["pull_request", "merge_group"]);
    assert_eq!(block(&ls, "pull_request", 2), ["  pull_request:"]);
    assert_eq!(
        block(&ls, "merge_group", 2),
        ["  merge_group:", "    types: [checks_requested]"]
    );
}

/// A new push to a pull request cancels that pull request's run still in
/// progress: the group is the ref (`refs/pull/<n>/merge`), so no other
/// pull request's run, and no other ref's, shares it. A merge group's run
/// is never cancelled: its ref is its own `gh-readonly-queue/...` branch,
/// and only a pull request's run cancels at all, so the queue always gets
/// its result.
#[test]
fn a_pr_push_cancels_its_superseded_run_and_a_queue_run_is_never_cancelled() {
    let text = workflow();
    let ls = lines(&text);
    assert_eq!(
        block(&ls, "concurrency", 0),
        [
            "concurrency:",
            "  group: ci-${{ github.ref }}",
            "  cancel-in-progress: ${{ github.event_name == 'pull_request' }}",
        ]
    );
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
    assert_eq!(children(&ls, "jobs", 0), ["scope", "check", "macos"]);
    let job = block(&ls, "scope", 2);
    assert_eq!(
        block(&job, "outputs", 4),
        [
            "    outputs:",
            "      suites: ${{ steps.scope.outputs.suites }}",
            "      half1: ${{ steps.split.outputs.half1 }}",
            "      half2: ${{ steps.split.outputs.half2 }}",
        ]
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
    // HEAD is the event's commit: the PR's merge commit, or the merge
    // group's head_sha. Its full history holds the base below.
    assert_eq!(field(checkout, "ref"), None, "{checkout:?}");
    let scope = steps
        .iter()
        .find(|s| field(s, "id") == Some("scope"))
        .expect("a step with id scope");
    // Exactly, so nothing can swallow the mapping's exit code (`|| :`,
    // `export`, `set +e`, a `shell:` without -e, a second output line, an
    // `if:`): a failed mapping must fail the job, not give an empty scope.
    // The base is the merge group's `base_sha` on a `merge_group` run, "The
    // SHA of the merge group's parent commit" (octokit/webhooks, merge_group
    // checks_requested schema), the PR's base otherwise; each event carries
    // only its own. That parent is assumed to be the entry ahead in the
    // queue, or master with none ahead; were it master's tip, the scope
    // would only be wider.
    assert_eq!(
        *scope,
        [
            "      - id: scope",
            "        env:",
            "          BASE: ${{ github.event.merge_group.base_sha || github.event.pull_request.base.sha }}",
            "        run: |",
            "          suites=$(scripts/gate-scope --base \"$BASE\")",
            "          echo \"suites: ${suites:-none}\"",
            "          echo \"suites=$suites\" >>\"$GITHUB_OUTPUT\"",
        ]
    );
}

/// The macOS halves' shares, from the scope step's suites by
/// `scripts/gate-split` (tested by `tests/gate_split.rs`), right after it.
/// Exactly, as the scope step: the job's shell is `bash -e`, so a refused
/// word fails the job, and every check job with it, instead of leaving a
/// half empty.
#[test]
fn the_scope_job_splits_the_scope_between_the_macos_halves() {
    let text = workflow();
    let ls = lines(&text);
    let all = steps(&block(&ls, "scope", 2));
    let at = all
        .iter()
        .position(|s| field(s, "id") == Some("scope"))
        .expect("a step with id scope");
    assert_eq!(
        all.get(at + 1).map(Vec::as_slice),
        Some(
            &[
                "      - id: split",
                "        env:",
                "          SUITES: ${{ steps.scope.outputs.suites }}",
                "        run: scripts/gate-split $SUITES >>\"$GITHUB_OUTPUT\"",
            ][..]
        )
    );
}

/// The conflict-marker check and the README check run on every PR and
/// every merge group, in the scope job, which has no `if:` and whose steps
/// have none either: a run with an empty scope (docs only) skips every
/// check step after `Scope`, the gate's own runs of both included.
#[test]
fn the_scope_job_runs_the_conflict_and_readme_checks_on_every_pr() {
    let text = workflow();
    let ls = lines(&text);
    let keys = children(&ls, "scope", 2);
    assert!(keys.contains(&"steps".to_string()), "{keys:?}");
    assert!(
        !keys.contains(&"if".to_string()),
        "the scope job has an if: {keys:?}"
    );
    let job = block(&ls, "scope", 2);
    let steps = steps(&job);
    for check in ["scripts/conflict-check", "scripts/readme-check"] {
        let step = format!("      - run: {check}");
        assert!(steps.contains(&vec![step.as_str()]), "{check}: {steps:?}");
    }
    for step in &steps {
        assert_eq!(field(step, "if"), None, "{step:?}");
    }
}

/// The ruleset's required contexts, which the merge queue also waits for on
/// its own runs.
const REQUIRED: [&str; 3] = [
    "check (macos-latest)",
    "check (ubuntu-24.04)",
    "check (ubuntu-24.04-arm)",
];

/// Each check job: its runner, its name's label, and the scope job's output
/// with its share of the scope. A Linux runner runs the whole scope; macOS
/// runs it as two halves on two runners, in parallel.
const CHECK_JOBS: [(&str, &str, &str); 4] = [
    ("ubuntu-24.04", "ubuntu-24.04", "suites"),
    ("ubuntu-24.04-arm", "ubuntu-24.04-arm", "suites"),
    ("macos-latest", "macos-latest, 1 of 2", "half1"),
    ("macos-latest", "macos-latest, 2 of 2", "half2"),
];

/// The value of `key` in a matrix item.
fn value<'a>(item: &[(&str, &'a str)], key: &str) -> Option<&'a str> {
    item.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

#[test]
fn the_check_matrix_runs_each_linux_runner_whole_and_macos_as_two_halves() {
    let text = workflow();
    let ls = lines(&text);
    let job = block(&ls, "check", 2);
    assert!(
        job.contains(&"    name: check (${{ matrix.label }})"),
        "{job:?}"
    );
    assert!(job.contains(&"    runs-on: ${{ matrix.os }}"), "{job:?}");
    let strategy = block(&job, "strategy", 4);
    assert_eq!(children(&strategy, "strategy", 4), ["fail-fast", "matrix"]);
    assert!(strategy.contains(&"      fail-fast: false"), "{strategy:?}");
    // Only `include`: each item is one job, none crossed with another key.
    assert_eq!(children(&strategy, "matrix", 6), ["include"]);
    let got: Vec<(&str, &str, &str)> = include(&job)
        .iter()
        .map(|item| {
            (
                value(item, "os").unwrap_or_default(),
                value(item, "label").unwrap_or_default(),
                value(item, "share").unwrap_or_default(),
            )
        })
        .collect();
    assert_eq!(got, CHECK_JOBS);
    // The shares are the scope job's outputs.
    let scope = block(&ls, "scope", 2);
    let outputs = children(&scope, "outputs", 4);
    for (_, label, share) in CHECK_JOBS {
        assert!(outputs.iter().any(|o| o == share), "{label}: {share}");
    }
    assert!(job.contains(&"    needs: scope"), "{job:?}");
    // Even when scope fails, so the required checks report (red) instead of
    // being skipped.
    assert!(job.contains(&"    if: ${{ !cancelled() }}"), "{job:?}");
}

/// Every required check reports, each from exactly one job: the Linux check
/// jobs under their own names, `check (macos-latest)` from the `macos` job
/// alone, never from a check job.
#[test]
fn each_required_check_has_exactly_one_job() {
    let text = workflow();
    let ls = lines(&text);
    let mut names: Vec<String> = include(&block(&ls, "check", 2))
        .iter()
        .map(|item| format!("check ({})", value(item, "label").unwrap_or_default()))
        .collect();
    let macos = block(&ls, "macos", 2);
    names.push(
        field(&macos, "name")
            .expect("the macos job's name")
            .to_owned(),
    );
    for required in REQUIRED {
        let n = names.iter().filter(|n| *n == required).count();
        assert_eq!(n, 1, "{required}: {names:?}");
    }
}

/// `check (macos-latest)`, after every check job, whatever their results
/// (`always()`): green only when the scope job and every check job
/// succeeded, so a failed, cancelled or skipped macOS half fails it. A
/// half with an empty share is still a job that succeeded (its steps after
/// `Scope` skip), so only a whole skipped job reads as `skipped`, and that
/// fails. A failed Linux check job fails it too: `needs.check.result` is the
/// whole matrix's. Exactly, so nothing turns it green: no `if:` on the step,
/// no other step.
#[test]
fn the_macos_check_passes_only_when_every_check_job_did() {
    let text = workflow();
    let ls = lines(&text);
    assert_eq!(
        block(&ls, "macos", 2),
        [
            "  macos:",
            "    name: check (macos-latest)",
            "    needs: [scope, check]",
            "    if: always()",
            "    runs-on: ubuntu-24.04",
            "    timeout-minutes: 5",
            "    steps:",
            "      - name: Halves",
            "        env:",
            "          SCOPE: ${{ needs.scope.result }}",
            "          CHECK: ${{ needs.check.result }}",
            "        run: |",
            "          echo \"scope: $SCOPE; check jobs: $CHECK\"",
            "          [ \"$SCOPE\" = success ] || exit 1",
            "          [ \"$CHECK\" = success ] || exit 1",
        ]
    );
}

#[test]
fn the_check_jobs_first_step_fails_unless_scope_succeeded() {
    let text = workflow();
    let ls = lines(&text);
    let steps = steps(&block(&ls, "check", 2));
    // Exactly: no `if:`, no `shell:`, no trap that could exit 0.
    assert_eq!(
        steps[0],
        [
            "      - name: Scope",
            "        env:",
            "          RESULT: ${{ needs.scope.result }}",
            "          SUITES: ${{ needs.scope.outputs[matrix.share] }}",
            "        run: |",
            "          echo \"scope: $RESULT; suites: ${SUITES:-none}\"",
            "          [ \"$RESULT\" = success ] || exit 1",
            "          [ \"${{ matrix.share }}\" != half1 ] || { echo \"TEMP: half1 fails on purpose\"; exit 1; }",
        ]
    );
}

/// Any non-empty share runs them, `always` (the always-run checks, no
/// suite) included; only an empty one skips them, so a macOS half with
/// nothing in scope reports green after its first step, with no setup.
/// Nothing else in the condition can widen it.
#[test]
fn every_other_check_step_runs_exactly_when_the_scope_is_not_empty() {
    let text = workflow();
    let ls = lines(&text);
    let steps = steps(&block(&ls, "check", 2));
    assert!(steps.len() > 5, "{steps:?}");
    let macos = format!("runner.os == 'macOS' && {ON_SUITES}");
    // The one exception drops a failed run's mise data and changes no
    // result (tests/cache_warm_workflow.rs pins it whole).
    let guard = "Drop a failed run's mise data";
    for s in &steps[1..] {
        let cond = field(s, "if").unwrap_or_else(|| panic!("no if: {s:?}"));
        if field(s, "name") == Some(guard) {
            assert_eq!(cond, "failure() || cancelled()", "{s:?}");
            assert_eq!(s.len(), 3, "{s:?}");
        } else {
            assert!(cond == ON_SUITES || cond == macos, "{s:?}");
        }
    }
}

#[test]
fn the_gate_step_runs_the_jobs_share_of_the_scope() {
    let text = workflow();
    let ls = lines(&text);
    let steps = steps(&block(&ls, "check", 2));
    let gate = steps
        .iter()
        .find(|s| field(s, "name") == Some("Gate"))
        .expect("a Gate step");
    assert_eq!(
        *gate,
        [
            "      - name: Gate",
            "        if: needs.scope.outputs[matrix.share] != ''",
            "        env:",
            "          SUITES: ${{ needs.scope.outputs[matrix.share] }}",
            "        run: just gate $SUITES",
        ]
    );
}

/// Only a pull request's run saves the cargo cache. A merge group's run is
/// on its own one-off `gh-readonly-queue/...` ref, which no later run can
/// restore from, so its save would only churn the repo's cache space
/// (ADR 0006). It still restores.
#[test]
fn only_a_pull_requests_run_saves_the_cargo_cache() {
    let text = workflow();
    let ls = lines(&text);
    let cache = steps(&block(&ls, "check", 2))
        .into_iter()
        .find(|s| field(s, "uses").is_some_and(|u| u.starts_with("Swatinem/rust-cache@")))
        .expect("a rust-cache step");
    assert_eq!(
        field(&cache, "save-if"),
        Some("${{ github.event_name == 'pull_request' }}"),
        "{cache:?}"
    );
}

/// Nothing in the workflow turns a failure green: `continue-on-error`
/// anywhere (on scope, a failed mapping would leave the scope empty and
/// every check green); a `shell:` or `defaults:` that drops `-e` or runs
/// nothing; or an `NMAX_GATE_` setting other than the job's FORCE (DRY_RUN
/// prints the plan and exits 0). The scope, first and Gate steps are pinned
/// whole by the tests above. Read as text: a key spelled with YAML escapes
/// or quotes isn't seen.
#[test]
fn nothing_turns_a_failure_green() {
    let text = workflow();
    let ls = lines(&text);
    for word in ["continue-on-error", "shell:", "defaults:"] {
        let hits: Vec<&&str> = ls.iter().filter(|l| l.contains(word)).collect();
        assert!(hits.is_empty(), "{hits:?}");
    }
    let gate_vars: Vec<&&str> = ls.iter().filter(|l| l.contains("NMAX_GATE_")).collect();
    assert_eq!(gate_vars, [&"      NMAX_GATE_FORCE: \"1\""]);
    let job = block(&ls, "check", 2);
    assert_eq!(children(&job, "env", 4), ["NMAX_GATE_FORCE"]);
}

/// mise-action installs a pinned mise and checks the binary it extracts
/// against a SHA-256 per runner, from the check job's matrix.
#[test]
fn mise_is_pinned_and_checked_on_every_runner() {
    let text = workflow();
    let ls = lines(&text);
    let job = block(&ls, "check", 2);
    let mise = steps(&job)
        .into_iter()
        .find(|s| field(s, "uses").is_some_and(|u| u.starts_with("jdx/mise-action@")))
        .expect("a mise-action step");
    // X.Y.Z, digits only.
    let version = field(&mise, "version").expect("a version");
    let parts: Vec<&str> = version.split('.').collect();
    assert!(
        parts.len() == 3
            && parts
                .iter()
                .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())),
        "{version}"
    );
    assert_eq!(
        field(&mise, "sha256"),
        Some("${{ matrix.mise_sha256 }}"),
        "{mise:?}"
    );
    // mise.lock's versions and checksums, and an error where it has no entry
    // for the runner's platform (ADR 0002). Given here, not left to
    // mise-action's own detection of the lock, which can turn off unseen.
    assert_eq!(field(&mise, "install_args"), Some("--locked"), "{mise:?}");
    // Each include item is exactly its four keys, in this order: `- os:
    // <runner>`, then `mise_sha256: <64 hex>` (scripts/mise-pinned's test
    // reads the line after a runner's first `- os:`), then the label and
    // the share. No other key, none twice. Which platform's checksum
    // belongs to which runner isn't checked here (that needs the release's
    // checksums file); a swap fails closed, with a mismatch on every run.
    let items = include(&job);
    assert!(!items.is_empty());
    let mut sums: Vec<(&str, &str)> = Vec::new();
    for item in &items {
        let keys: Vec<&str> = item.iter().map(|(k, _)| *k).collect();
        assert_eq!(keys, ["os", "mise_sha256", "label", "share"], "{item:?}");
        let (runner, sha) = (item[0].1, item[1].1);
        assert!(!runner.is_empty(), "{item:?}");
        assert!(
            // Lowercase: mise-action compares it with a lowercase hex digest.
            sha.len() == 64 && sha.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')),
            "{runner}: {sha}"
        );
        sums.push((runner, sha));
    }
    // A runner's halves run the same binary.
    for (runner, sha) in &sums {
        assert!(
            sums.iter().all(|(r, s)| r != runner || s == sha),
            "{runner}: {sums:?}"
        );
    }
}
