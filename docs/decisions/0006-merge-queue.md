# A merge queue checks the merged tree, not an up-to-date branch

Amended on 2026-12-28: `check (macos-latest)` is no longer a required check, and no queue run uses macOS
([ADR 0007](0007-split-the-macos-check.md), its first paragraph). The two Linux checks stay required.

## Context and Problem Statement

The merged-tree check is the CI run on what master becomes when a PR merges ("Gates and CI" in the user's global
instructions). Master's ruleset (`protect master`, id 29381437) gets it by requiring the three `check (<os>)` checks
with `strict_required_status_checks_policy: true`: a PR merges only when its branch is up to date with master. So every
merge makes every other open PR stale. Each must merge master in and run CI again, 16 to 40 minutes a run on
2026-12-18, before it can merge, and a second merge in that window repeats it.

On 2026-12-18 and 19 (UTC), nine PRs merged in eight hours (#29 to #37). The merge-ins, from each PR's commits
(`gh pr view <n> --json commits`), and the runs (`gh run list --workflow ci.yml --branch <branch>`):

* #31 merged master in after #29 (21:35) and again after #30 (23:03, commit 64b64a6). Its last run, 23:12 to 23:36,
  had that merge as its only new commit.
* #34's run went green at 05:02:08 (50ea176). #35 had merged at 04:59, so it merged master in (5c8fdd0) and ran again,
  05:02 to 05:24, green. #36 and #37 merged at 05:05 and 05:08, so it merged master in again (95d37c2) and started a
  third run at 05:25. #35 to #37 changed only `*.md` files.

Should master keep the strict rule, take a merge queue, or check neither?

## Considered Options

* Keep "Require branches to be up to date before merging" (strict required checks)
* A merge queue: master's ruleset requires one, and CI runs on its `merge_group` runs
* Neither: required checks, not strict, and no queue

## Decision Outcome

Chosen option: "A merge queue: master's ruleset requires one, and CI runs on its `merge_group` runs", because it keeps
the merged-tree check without the reruns. GitHub's "About protected branches", "Require merge queue": "The merge queue
provides the same benefits as the **Require branches to be up to date before merging** branch protection, but does not
require a pull request author to update their pull request branch and wait for status checks to finish before trying
to merge." The queue runs CI on each PR applied to the latest master and the entries ahead of it, and merges it when
the required checks pass there. "Neither" drops the merged-tree check: two PRs green alone can break master together.

It is available here: GitHub's "Managing a merge queue" says "Pull request merge queues are available in any public
repository owned by an organization", and the repo is public and owned by the techycorp organization (`gh api
repos/techycorp/nullius-maximus`, 2026-12-18).

`.github/workflows/ci.yml` runs on `merge_group` (`checks_requested`) as well as `pull_request`, maps a queue entry's
changes from the merge group's `base_sha`, and never cancels a merge group's run (`tests/ci_workflow.rs`). AGENTS.md,
"CI and the gate's suites", gives the merge steps.

The settings, before (read on 2026-12-18 from `gh api repos/techycorp/nullius-maximus/rulesets/29381437` and `gh api
repos/techycorp/nullius-maximus`):

* `required_status_checks`: `strict_required_status_checks_policy: true`; `check (macos-latest)`,
  `check (ubuntu-24.04)`, `check (ubuntu-24.04-arm)`, each from integration 15368 (GitHub Actions).
* `pull_request`: `allowed_merge_methods: ["merge", "squash", "rebase"]`.
* No `merge_queue` rule.
* Repository: `allow_auto_merge: false`, `squash_merge_commit_title: COMMIT_OR_PR_TITLE`,
  `squash_merge_commit_message: COMMIT_MESSAGES`.

The settings this decision sets, applied to the ruleset and the repository once this ADR's PR has merged; every other
setting stays as before:

* `required_status_checks`: `strict_required_status_checks_policy: false`; the same three checks.
* `merge_queue`: `merge_method: SQUASH`, `grouping_strategy: ALLGREEN`, `max_entries_to_build: 2`,
  `min_entries_to_merge: 1`, `max_entries_to_merge: 2`, `min_entries_to_merge_wait_minutes: 0`,
  `check_response_timeout_minutes: 180`.
  * `check_response_timeout_minutes: 180`: the check jobs' `timeout-minutes: 90` in `ci.yml` doesn't count the
    `scope` job before them or time spent waiting for a runner, and the organization's macOS runners are shared, so
    the limit leaves room for both.
  * `max_entries_to_build: 2`: each build is three jobs, one of them on macOS, and the organization's plan runs at
    most 5 macOS jobs at once (GitHub's "Actions limits", Free plan, "Maximum concurrent macOS jobs": 5; plan `free`
    from `gh api orgs/techycorp`, 2026-12-18). Two queue builds leave three for PR runs.
* Repository: `squash_merge_commit_title: PR_TITLE`, `squash_merge_commit_message: PR_BODY`.
* Repository: `allow_auto_merge: true`. `gh pr merge` joins a queue through the `enablePullRequestAutoMerge`
  mutation (gh's `pkg/cmd/pr/merge/http.go`), which a repository with auto-merge off refuses with "Auto merge is not
  allowed for this repository" (cli/cli#13398, open). The web UI works without it: GitHub's "Merging a pull request
  with a merge queue": when a pull request can't be added to the queue at once, GitHub "enables auto-merge and adds
  the pull request to the queue when requirements are met, even if **Allow auto-merge** is disabled for the
  repository". `gh` does not.

### Consequences

* Good, because a merge no longer makes every other open PR merge master in and rerun CI: each PR runs CI on its own
  pushes, and once more in the queue.
* Good, because the queue's run is still on the merged tree, so a semantic conflict between two PRs fails in the queue,
  not on master.
* Bad, because a PR runs CI once more in the queue after its own green run, even with nothing ahead of it.
* Bad, because the squash commit's title is the PR title (`squash_merge_commit_title: PR_TITLE`), so the PR title must
  be a Conventional Commits subject. That the queue's squash takes it is checked on the first queue merge.
* Bad, because a queue run can't restore its PR's caches. Its ref is its own `gh-readonly-queue/...` branch, and
  GitHub's "Dependency caching reference", "Restrictions for accessing a cache": "Workflow runs can restore caches
  created in either the current branch or the default branch", so it restores master's, which cache-warm.yml saves:
  a PR that changes a file the caches' keys hash gets master's cargo cache as a partial match at best, not its own.
  Its cargo cache saves nothing (`save-if` in `ci.yml`), so one-off caches don't churn the repository's cache space
  (10 GB by default, same page); `ci.yml` doesn't limit mise-action's save, so a queue run whose mise key misses
  saves a mise cache no later run restores.
