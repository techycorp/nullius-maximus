# The macOS check runs as two parallel halves

Superseded on 2026-12-28 by the maintainer's decision: macOS runs weekly, not for each change. GitHub often had no Mac
free, the job gave up after 15 minutes, and work stood still for days. The `macos` job in `slow-tiers.yml` runs the
whole gate there ([ADR 0008](0008-fast-local-gate-slow-tiers-weekly.md), fast local gate), so a change that breaks only
macOS merges green and shows up in the next weekly run. `check (macos-latest)` is no longer a required check; the merge
queue's `max_entries_to_build` stays 1.

## Context and Problem Statement

`check (macos-latest)` is the slowest of the three required checks, so it sets how long every pull request and every
merge queue entry waits. In the four CI runs since the gate times its steps (#38), from GitHub's jobs API (`gh run view
<id> --json jobs`) and each macOS job's log summary (`gate-time:` lines):

| Run | macOS job | Setup | Gate | rust | node | python (two recipes) | ruby | Linux arm64 job |
|---|---|---|---|---|---|---|---|---|
| 50457702259 | 1192 s | 55 s | 1131 s | 308 s | 339 s | 40 + 198 s | 243 s | 860 s |
| 50455453008 | 1375 s | 38 s | 1311 s | 397 s | 343 s | 69 + 181 s | 320 s | 1034 s |
| 50452875847 | 1569 s | 58 s | 1467 s | 512 s | 365 s | 75 + 205 s | 308 s | 1024 s |
| 50450497827 | 1424 s | 43 s | 1345 s | 379 s | 357 s | 78 + 219 s | 310 s | 851 s |

Setup is the job's start to its Gate step (checkout, rustup, the toolchain, just, mise, the cargo cache): 38 to 58 s,
small next to the gate. The x86_64 Linux job took 726 to 1115 s. Without the rust suite, the gate adds the root crate's
tests and each scoped binding crate's clippy and tests (`gate-repo-tests`, `gate-node-rust`, `gate-python-rust`): 103,
37 and 30 s on macOS in run 50377725063 (`gate: just` lines' timestamps in its log).

[ADR 0006](0006-merge-queue.md) sets the merge queue's `max_entries_to_build: 2` on the assumption of one macOS job per
build: the organization's Free plan runs at most 5 macOS jobs at once (GitHub's "Actions limits", as ADR 0006 cites
it). Over the 128 CI runs from 2026-12-11 22:01Z to 2026-12-19 07:03Z (`gh run list --workflow ci.yml`, each run's
creation to its last update), at least one run was in progress for 28.4 h: one run for 21.4 h of it, two for 4.8 h,
three or more for 2.2 h (7.7%), five at the peak. That was before the merge queue (#41), which runs CI once more for
each pull request. This ADR supersedes ADR 0006's `max_entries_to_build: 2`, and no other part of ADR 0006.

Can the macOS check take less wall time without changing the required checks' names or the ruleset?

## Considered Options

* Keep one macOS job
* Two macOS halves in the check matrix, split by suite, reported as `check (macos-latest)` by a job that needs them
* Two macOS halves in a job of their own, with its own copy of the check job's steps
* Split each check job's gate by recipe instead of by suite, inside `just gate`
* Split the Linux jobs as well

## Decision Outcome

Chosen option: "Two macOS halves in the check matrix, split by suite, reported as `check (macos-latest)` by a job that
needs them", because it takes about 9 minutes off the macOS check, keeps the required checks' names, and keeps one
copy of the check job's steps.

`scripts/gate-split` (tested by `tests/gate_split.rs`) splits the `scope` job's suites: half 1 takes `rust` and `node`,
half 2 `python` and `ruby`; `always` alone goes to half 1; the halves together are the scope, and share no suite. In the
four runs, half 1's gate would take 649, 741, 879 and 737 s, half 2's 616, 704, 723 and 741 s (its suites, plus the
103 s and 30 s of `gate-repo-tests` and `gate-python-rust` it runs without `rust`). Of the three ways to pair the
suites, this one has the shortest longer half: 752 s on average, against 788 s for `rust` with `python` and 790 s for
`rust` with `ruby`, from the same times, the half without `rust` adding its repeats. The check matrix runs one job per
Linux runner, with the whole scope, and one per macOS half (`check (macos-latest, 1 of 2)`, `2 of 2`), each with its
share; a half whose share is empty runs only its `Scope` step and reports green, with no setup. The `macos` job, named
`check (macos-latest)`, runs after the scope job and the whole check matrix whatever their results (`if: always()`),
and passes only when both succeeded, so a failed, cancelled or skipped half fails it. `tests/ci_workflow.rs` holds the
shape. Two facts about GitHub Actions are assumed, from memory of its expression and context docs, not re-read: an
expression can index an object by a matrix value (`needs.scope.outputs[matrix.share]`), and a matrix job's
`needs.<job>.result` is `success` only when every one of its jobs succeeded. A green run of this change shows the first
in each job's `Scope` line; only a run with a red half shows the second.

Expected macOS wall time: the longer half's setup, gate and post steps, 709, 805, 980 and 820 s in the four runs,
against 1192, 1375, 1569 and 1424 s: about 9.4 minutes less on average. `check (macos-latest)` reports once every
check job has ended, plus its own job on a Linux runner. In those runs the slower Linux job took 860, 1034, 1024 and
1115 s, so Linux now sets the pace, by 0.7 to 4.9 minutes (3 on average).

A job of its own for the halves would let `check (macos-latest)` read the halves' result alone, but it duplicates the
check job's steps in `ci.yml`, a second copy for `tests/cache_warm_workflow.rs` to hold line for line. A split by recipe
would avoid half 2's repeat of the root crate's tests, but changes what `just gate` runs, and that repeat falls on the
shorter half. The Linux jobs stay whole for now: splitting them would save those 3 minutes on average, but each would
need a reporting job of its own reading only its runner's halves, which a single matrix's `needs.check.result` can't
give; that is a change of its own, once CI has shown the macOS halves' real times.

Both halves restore the one cargo cache: rust-cache's `shared-key` leaves out the job and the matrix values, and
`tests/cache_warm_workflow.rs` holds that the cache step names no `matrix.` value. cache-warm.yml warms it once per
runner. On an exact hit neither half saves (`isCacheUpToDate()`, rust-cache's `src/save.ts` at d1527c8). On a pull
request's miss both may try: the first to reserve the key saves, and the other's reservation is refused with a
`ReserveCacheError`, which @actions/cache 6.3.0 (bundled in rust-cache's `dist/cache-Dl81DHPs.js` at d1527c8) logs as
info, "Failed to save: Unable to reserve cache with key …, another job may be creating this cache.", without failing
the job. The saved cache holds only what that half built, though: half 2 doesn't build the workspace's tests and clippy
targets, half 1 doesn't build the ruby extension or the release python extension. `save-if` stays pull-request only
(ADR 0006).

The merge queue's builds: this ADR sets `max_entries_to_build: 1` in place of ADR 0006's 2, superseding that one
setting of ADR 0006 and no other, applied to the ruleset once this ADR's PR has merged. Each run now takes two of the
five macOS slots, for about 14 minutes instead of one for about 23. Two queue builds would take four, leaving one: a
pull request's run alongside them would start one half and wait for a queue half to end, roughly 12 to 16 minutes,
before starting the other, slower than one whole macOS job today. One queue build takes two, leaving three: one pull
request's run whole, and one half of a second. Pull request runs are what an author waits on to iterate; a second
queued entry waits instead, for the first to merge, about 17 minutes. The release dry run's macOS jobs and other public
repositories' macOS jobs in the organization count against the same five.

### Consequences

* Good, because the macOS check takes about 9.4 minutes less in the four runs measured, and the required checks as a
  whole end with the slower Linux job, about 6.4 minutes sooner on average (1390 s against 1008 s, before the reporting
  job's own seconds).
* Good, because the required checks keep their names, no setting changes for them, and a half with nothing in scope
  reports green without setup, so a doc-only pull request still reports every required check
  ([ADR 0004](0004-docs-trigger-no-suite.md)).
* Bad, because a run spends about 15% more macOS runner time (the second setup, and half 2's repeat of the root crate's
  tests and the python crate's clippy and tests: about 1600 s against 1390 s on average), and holds two of the five
  macOS slots, so three runs at once make a half wait for a slot.
* Bad, because `check (macos-latest)` turns red when a Linux check job fails (`needs.check.result` is the whole
  matrix's), and reports only after the slowest check job, Linux included.
* Bad, because a pull request that misses the cargo key saves only the half that finished first, so its later runs
  rebuild the other half's dependencies each time, until master's warm takes over after its merge.
* Bad, with `max_entries_to_build: 1`, because a second queued entry builds only after the first has merged.
