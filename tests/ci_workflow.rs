//! `.github/workflows/ci.yml`'s shape (AGENTS.md, "CI and the gate's
//! suites"): pull requests and the merge queue run it, never a push to
//! master; a `scope` job maps the change to the gate's suites
//! (`scripts/gate-scope` against the merge base with the PR's base, or with
//! the merge group's base); the `check` matrix, one job per Linux runner,
//! always reports, runs `just gate` with that scope, and skips every step
//! when it is empty, so a docs-only PR or queue entry still gets the
//! ruleset's required checks, green. Read as text, line by line: the file is
//! flat enough.

mod workflow;

use workflow::{block, children, field, lines, steps};

fn workflow() -> String {
    workflow::read("ci.yml")
}

/// A check job's steps after `Scope` run when the scope isn't empty.
const ON_SUITES: &str = "needs.scope.outputs.suites != ''";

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

/// Every action by a full commit SHA, the local setup-mise action's own
/// `uses:` included (it is at the checkout's commit).
#[test]
fn every_action_is_pinned_by_a_full_sha() {
    let text = workflow();
    let uses = lines(&text)
        .into_iter()
        .filter(|l| {
            l.trim_start()
                .trim_start_matches("- ")
                .starts_with("uses: ")
        })
        .count();
    assert!(uses >= 4, "{uses}");
    workflow::assert_pinned(&text);
}

#[test]
fn the_scope_job_maps_the_changes_against_the_merge_base_with_the_base() {
    let text = workflow();
    let ls = lines(&text);
    assert_eq!(children(&ls, "jobs", 0), ["scope", "check"]);
    let job = block(&ls, "scope", 2);
    assert_eq!(
        block(&job, "outputs", 4),
        [
            "    outputs:",
            "      suites: ${{ steps.scope.outputs.suites }}",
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

/// One job per Linux runner, each under the name the ruleset requires,
/// `check (<os>)`. No job runs on macOS: slow-tiers.yml's macos job runs the
/// whole gate there, weekly.
#[test]
fn the_check_matrix_is_the_two_linux_runners() {
    let text = workflow();
    let ls = lines(&text);
    let job = block(&ls, "check", 2);
    assert!(
        job.contains(&"    name: check (${{ matrix.os }})"),
        "{job:?}"
    );
    assert!(job.contains(&"    runs-on: ${{ matrix.os }}"), "{job:?}");
    assert_eq!(
        block(&job, "strategy", 4),
        [
            "    strategy:",
            "      fail-fast: false",
            "      matrix:",
            "        os: [ubuntu-24.04, ubuntu-24.04-arm]",
        ]
    );
    assert!(!ls.join("\n").to_lowercase().contains("macos"), "{ls:?}");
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
    // Exactly: no `if:`, no `shell:`, no trap that could exit 0.
    assert_eq!(
        steps[0],
        [
            "      - name: Scope",
            "        env:",
            "          RESULT: ${{ needs.scope.result }}",
            "          SUITES: ${{ needs.scope.outputs.suites }}",
            "        run: |",
            "          echo \"scope: $RESULT; suites: ${SUITES:-none}\"",
            "          [ \"$RESULT\" = success ] || exit 1",
        ]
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
    // The one exception drops a failed run's mise data and changes no
    // result (tests/cache_warm_workflow.rs pins it whole).
    let guard = "Drop a failed run's mise data";
    for s in &steps[1..] {
        let cond = field(s, "if").unwrap_or_else(|| panic!("no if: {s:?}"));
        if field(s, "name") == Some(guard) {
            assert_eq!(cond, "failure() || cancelled()", "{s:?}");
            assert_eq!(s.len(), 3, "{s:?}");
        } else {
            assert_eq!(cond, ON_SUITES, "{s:?}");
        }
    }
}

#[test]
fn the_gate_step_runs_the_scope() {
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
            "        if: needs.scope.outputs.suites != ''",
            "        env:",
            "          SUITES: ${{ needs.scope.outputs.suites }}",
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

/// mise is set up by the setup-mise action (tests/setup_mise_action.rs:
/// a pinned mise, checked by sha256 per runner, `--locked`), under the
/// scope condition only.
#[test]
fn mise_is_set_up_by_the_shared_action() {
    let text = workflow();
    let ls = lines(&text);
    let job = block(&ls, "check", 2);
    let mise: Vec<Vec<&str>> = steps(&job)
        .into_iter()
        .filter(|s| field(s, "uses").is_some_and(|u| u.contains("mise")))
        .collect();
    assert_eq!(
        mise,
        [[
            "      - uses: ./.github/actions/setup-mise",
            "        if: needs.scope.outputs.suites != ''",
        ]]
    );
}
