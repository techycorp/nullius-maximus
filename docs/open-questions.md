# Open questions

Questions for the user, each with its problem, options and recommendation. Answered ones move to "Resolved" with
their answer.

This is a new series, numbered from Q1, distinct from the private archive's Q1-Q96, which live docs still cite (e.g.
Q92, Q63, Q48). Refer to those as "archive Q92", and to these by their plain label.

## Open

### Q7: how widely nmax's own docs describe a subject

Problem: [when-to-use-nmax.md](when-to-use-nmax.md) recommends claims only for a
[hosted subject](glossary.md#hosted-subject), and ordinary tests for libraries, local programs and the OS. The README
("an API, a CLI, a library, the OS"), [product.md](product.md) §2 and the glossary's [subject](glossary.md#subject)
still present all of those as what claims are for, and nmax's own claims (product.md §7) include some about git and
Cargo, which run locally.

- a) keep them as they are: nmax can claim any subject, and the guide says when that is worth it
- b) narrow the README's and product.md's framing to hosted subjects, keeping the glossary's broad subject
- c) narrow the glossary's subject too, and move nmax's own claims about local programs to ordinary tests

Recommended: b. A first-time reader meets the README before the guide, and its list of examples points at the cases
the guide steers away from; the tool itself still accepts any subject, which its own claims rely on.

## Resolved

### Q1: parallel worktrees

Problem: work ran in one worktree at a time, so independent PRs waited on each other.

- a) keep one at a time
- b) up to 3 at once, one per PR, each removed when its PR merges

Recommended: b. Independent PRs run in parallel instead of waiting on each other.

Answer (director, 2026-12-12): parallel worktrees, one per independent job.

### Q2: how the release workflow's dry run is triggered

Problem: GitHub's docs disagree on whether `workflow_dispatch` needs the workflow file on the default branch.

- a) a `pull_request` trigger limited to the release files
- b) merge an inert release workflow to `master` first, then dispatch it against branches
- c) both

Recommended: c: a checks each PR, b allows reruns on demand.

Answer: b, an inert release workflow merged first; its scope is Q2a.

### Q2a: the automatic dry run's scope

Problem: a PR that breaks the release build should go red before the tag.

- a) a `pull_request` trigger on PRs touching any build input
- b) a nightly run
- c) both

Recommended: a. It catches the break in the PR that causes it.

Answer: a, a `pull_request` trigger on every build input's paths, added with the release workflow (P2 part 7c).

### Q3: actionlint

Problem: the user approved cargo-about and a YAML parser by name; actionlint, a GitHub Actions workflow linter pinned
through mise and run in the gate, wasn't on that list.

- a) approve it
- b) rely on the workflow-graph test alone

Recommended: a. It catches whole classes of workflow mistakes the graph test doesn't.

Answer (user, via the director, 2026-12-12): a. actionlint is approved, pinned through mise to a release at least 14
days old and run in the gate, in its own PR. shellcheck isn't approved, so actionlint's shell checks stay off.

### Q4: the aarch64-linux gem if its ring fix fails

Problem: the release builds the aarch64-linux gem in rb-sys-dock, whose gcc 9.4 miscompiles ring; the gcc-10 fix is
proven for x86_64 only. If it fails in the dry run, the release is blocked.

- a) release without the aarch64-linux gem; ARM Linux users get the fallback gem's message until a follow-up adds it
- b) hold the whole release until the aarch64-linux gem works

Recommended: a. The other artifacts don't wait on one platform.

Answer (user, via the director, 2026-12-12): a. If the aarch64-linux gem's ring fix fails in the dry run, 0.6.0
releases without that gem: it's dropped from `release/expected.txt` for 0.6.0, noted in the CHANGELOG, and a
follow-up adds it; ARM Linux Ruby users get the fallback gem's message until then. If it builds, all 18 artifacts
ship.

Recorded in [ADR 0001](decisions/0001-release-platforms-and-glibc-floors.md).

### Q5: the npm Linux addons' glibc floor

Problem: a plain build on GitHub's Ubuntu runner links a much newer glibc than the 2.17 planned for npm.

- a) napi's cross build (`--use-napi-cross`): `@napi-rs/cli` is already a dev dependency; it downloads a cross
  toolchain, whose pinning and ring build are unchecked
- b) cargo-zigbuild: a new tool
- c) build inside a manylinux2014 container
- d) raise the npm floor to 2.28 and build in the manylinux_2_28 image, as the wheels do

Recommended: d: one floor and one image for every Linux artifact, no new tool. The part 7 plan preferred a,
falling back to d; a keeps older distributions (RHEL 7, Ubuntu 18.04) in reach.

Answer (director, 2026-12-12): a, napi's cross build with a glibc floor of 2.17, as outpunch does; falling back to
d (manylinux_2_28, floor 2.28) if the first dry run can't build ring or fails the floor check.

Outcome (2026-12-12): the fallback, d. The first dry run (run 49042023826) couldn't build ring with napi's aarch64
cross toolchain (gcc 4.8.5, which doesn't define `__ARM_ARCH`), so the Linux addons build in the manylinux_2_28 image
at a floor of 2.28.

Recorded in [ADR 0001](decisions/0001-release-platforms-and-glibc-floors.md).

### Q6: the `release` environment's tag rule and the pending publishers

Problem: only the user can configure these on GitHub, PyPI and RubyGems; until then a test of the workflow file is
the only thing keeping a non-publish job from publishing.

- a) now
- b) at tagging time

Recommended: a. Defence in depth from the first dry run.

Answer (done 2026-12-11): the `release` environment requires joenap's review and deploys only from `v*` tags, and
PyPI's pending publisher is registered. The RubyGems pending publisher is re-created just before the tag.
