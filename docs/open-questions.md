# Open questions

Questions for the user, each with its problem, options and recommendation. Answered ones move to "Resolved" with
their answer.

## Open

### Q3: actionlint

Problem: the user approved cargo-about and a YAML parser by name; actionlint, a GitHub Actions workflow linter pinned
through mise and run in the gate, wasn't on that list.

- a) approve it
- b) rely on the workflow-graph test alone

Recommended: a. It catches whole classes of workflow mistakes the graph test doesn't.

### Q4: the aarch64-linux gem if its ring fix fails

Problem: the release builds the aarch64-linux gem in rb-sys-dock, whose gcc 9.4 miscompiles ring; the gcc-10 fix is
proven for x86_64 only. If it fails in the dry run, the release is blocked.

- a) release without the aarch64-linux gem; ARM Linux users get the fallback gem's message until a follow-up adds it
- b) hold the whole release until the aarch64-linux gem works

Recommended: a. The other artifacts don't wait on one platform.

## Resolved

### Q1: parallel worktrees

Problem: work ran in one worktree at a time, so independent PRs waited on each other.

- a) keep one at a time
- b) up to 3 at once, one per PR, each removed when its PR merges

Answer (director, 2026-12-12): parallel worktrees, one per independent job.

### Q2: how the release workflow's dry run is triggered

Problem: GitHub's docs disagree on whether `workflow_dispatch` needs the workflow file on the default branch.

- a) a `pull_request` trigger limited to the release files
- b) merge an inert release workflow to `master` first, then dispatch it against branches
- c) both

Answer: b, an inert release workflow merged first; its scope is Q2a.

### Q2a: the automatic dry run's scope

Problem: a PR that breaks the release build should go red before the tag.

- a) a `pull_request` trigger on PRs touching any build input
- b) a nightly run
- c) both

Answer: a, a `pull_request` trigger on every build input's paths, added with the release workflow (P2 part 7c).

### Q5: the npm Linux addons' glibc floor

Problem: a plain build on GitHub's Ubuntu runner links a much newer glibc than the 2.17 planned for npm.

- a) napi's cross build (`--use-napi-cross`): `@napi-rs/cli` is already a dev dependency; it downloads a cross
  toolchain, whose pinning and ring build are unchecked
- b) cargo-zigbuild: a new tool
- c) build inside a manylinux2014 container
- d) raise the npm floor to 2.28 and build in the manylinux_2_28 image, as the wheels do

Answer (director, 2026-12-12): a, napi's cross build with a glibc floor of 2.17, as outpunch does; falling back to
d (manylinux_2_28, floor 2.28) if the first dry run can't build ring or fails the floor check.

### Q6: the `release` environment's tag rule and the pending publishers

Problem: only the user can configure these on GitHub, PyPI and RubyGems; until then a test of the workflow file is
the only thing keeping a non-publish job from publishing.

- a) now
- b) at tagging time

Answer (done 2026-12-11): the `release` environment requires joenap's review and deploys only from `v*` tags, and
PyPI's pending publisher is registered. The RubyGems pending publisher is re-created just before the tag.
