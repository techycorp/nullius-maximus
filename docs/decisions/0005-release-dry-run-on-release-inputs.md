# The release dry run runs on a pull request only for a release input

## Context and Problem Statement

`.github/workflows/release.yml` runs its [dry run](../glossary.md#dry-run) on a pull request whose changes match its
`on.pull_request.paths` filter, on a manual dispatch, and before publishing on a `v*` tag push. The filter was an
allow-list (`crates/**`, `bindings/**`, `src/**`, `scripts/**`, `release/**`, the root manifests, locks and toolchain
pins). GitHub matches it against the pull request's whole diff on every push: "Three-dot diffs are a comparison between
the most recent version of the topic branch and the commit where the topic branch was last synced with the base
branch" (docs.github.com, "Workflow syntax for GitHub Actions", "Git diff comparisons").

On 2026-12-18 that ran the dry run for 14 pushes of 5 pull requests. 11 of them, every push of #29, #31, #33 and #34,
changed nothing the release builds: `scripts/**` matched the gate's own scripts (`scripts/gate-scope`,
`scripts/readme-check`) and `bindings/**` the bindings' READMEs. Those runs took about 360 of the day's 466 Release
runner-minutes, and their macOS jobs queued for the org's macOS runners alongside CI's required macOS check. Every
push and its paths are in `tests/fixtures/release-trigger/pushes-2026-12-18.txt`; only #30's three pushes changed the
release. Should a pull request run the dry run only when it changes what the release reads?

## Considered Options

* Keep the allow-list as it is
* Narrow the allow-list to the release's own inputs
* Run on every path but those the release never reads: `**`, then named drops, each checked against what the release
  reaches and names
* A scope job inside release.yml, as CI has, deciding from a script whether the rest runs
* Any of these, plus a push trigger on `master`

## Decision Outcome

Chosen option: "Run on every path but those the release never reads", because a path nobody thought about still runs
the dry run, and the drops are checked. The filter is `**`, `.github/workflows/release.yml` kept explicitly, then drops
for every `*.md` but the root `CHANGELOG.md` (`scripts/version-check` reads it), `docs/`, the root crate's `tests/`,
`spec/`, the `justfile`, `ci.yml`, `cache-warm.yml` and each of the gate's own top-level scripts by name, so a new
script runs the dry run until it is dropped. `scripts/release/workflow-check`'s rule 19 refuses a drop of a file the
release reaches or names (from the workflow, the scripts it runs and every build tool's entry point, as
`scripts/release/reach.ts` follows them; its blind spots are listed there), and holds the triggers: a push of `v*`
tags, a dispatch and this pull request, unfiltered but for its paths. The matching takes only the forms of GitHub's
"Patterns to match file paths" that `scripts/release/trigger.ts` quotes; `scripts/release/release-trigger` answers
for a change set, and `tests/release_trigger.rs` replays the pushes above.

The narrower allow-list fails the other way: a new input it doesn't name skips the dry run. A scope job would make the
mapping our own tested code, but it adds a job to every pull request and puts a script's output in the tag run's path
to publishing.

No push trigger on `master`. Tag pushes and dispatches are not filtered. GitHub's docs say: "Path filters are not
evaluated for pushes of tags." (docs.github.com, "Workflow syntax for GitHub Actions",
`on.<push|pull_request|pull_request_target>.<paths|paths-ignore>`), and the dispatch has no filter. Release is not a required check, so a pull request can merge with its dry run red,
cancelled or never run. `master`'s release health is proven only by the dispatched dry run before each tag
(`docs/releasing.md`, section 2, step 2, and section 5, step 1, which tags only the commit whose dry run went green). A
push trigger on `master` would repeat, after each merge of a release input, the dry run the pull request already ran on
its merge ref, against the user's rule of no repeat full run on master after a merge.

### Consequences

* Good, because a pull request changing only docs, the root crate's tests, the Lean spec, the justfile, the other
  workflows or the gate's scripts runs no dry run: on 2026-12-18 that is 3 dry runs instead of 14.
* Good, because a new file or script runs the dry run until it is dropped by name, and rule 19 refuses dropping one the
  release reaches or names.
* Bad, because `!**.md` drops README content from the pull request's dry run, though npm, the gem and the crates ship
  READMEs: their presence is still checked on every pull request (`scripts/readme-check`, [ADR
  0004](0004-docs-trigger-no-suite.md)), their content is first packed by the next dry run that does run, the
  dispatched one before a tag at the latest.
* Bad, because rule 19 sees only the references `reach.ts` follows: a path joined from segments, built from variables
  or globbed, or a build tool's own hop that names no file, can hide a release input among the drops. Its reach reads
  comments, so it errs wide: `scripts/negative-check` stays undropped because `crates/nmax-negative/Cargo.toml`'s
  comment names it.
* Bad, because a skipped Release shows no check on the pull request at all. Release must not become a required check
  while it is path-filtered: GitHub leaves a skipped workflow's checks "Pending", and "A pull request that requires
  those checks to be successful will be blocked from merging" (docs.github.com, "Workflow syntax for GitHub Actions").
* Neutral, because what GitHub does with the filter is build and CI infrastructure, whose evidence the user's claims
  rules set as "works in CI", not a claim test; so `tests/release_trigger.rs` proves only our reading of the quoted
  pattern forms. The evidence is the first gate-only or doc-only pull request after this merges showing no Release
  run, and the first one changing a release input showing one.
