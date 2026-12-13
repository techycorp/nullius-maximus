# Lock the tools mise installs with a committed mise.lock

## Context and Problem Statement

`mise.toml` pins bun, Node, uv, Ruby, cargo-about and actionlint by version, and every workflow installs them with
mise 2026.11.14 through jdx/mise-action. Without a lockfile, each download is checked only as its mise backend checks
it, and a precompiled Ruby takes whichever build revision of its version is newest at run time
([releasing.md, Assumptions](../releasing.md#assumptions), "No `mise.lock`"). How should local machines, CI and the
release install exactly the same tool bytes, and fail when they can't? Decided 2026-12-13 by the project director.

## Considered Options

* No lockfile (the status quo)
* A committed `mise.lock`, relying on mise-action adding `--locked` itself when it finds one
* A committed `mise.lock`, with `--locked` given explicitly on every mise-action install, the lock written only by
  the workflows' mise version, and our own drift test
* The same, with `MISE_LOCKED` set for whole jobs
* The same, with the other Rubies CI and the release install by version locked too, through a `MISE_ENV` config

## Decision Outcome

Chosen option: "a committed `mise.lock`, with `--locked` given explicitly", because it fails closed. mise-action
already adds `--locked` once a lock file exists, so adding `mise.lock` alone changes every workflow's install; the
explicit flag keeps that from turning off silently (a help-text match in the action, its `tool_versions` and
`mise_toml` inputs, a future action version, a renamed or deleted lock), and lets the workflow tests and
`scripts/release/workflow-check` pin it. The lock is written by the workflows' mise version (`just mise-lock`) so its
format and entries are the ones CI reads. A drift test of our own keeps it in step with `mise.toml`, since
`mise lock --check` passes a lock that still holds a removed tool.

`MISE_LOCKED` for whole jobs is rejected because it also makes `mise exec` and installs of versions given on the
command line fail for tools the lock doesn't hold, which the other Rubies need. Locking the other Rubies is rejected:
they would join the toolset of every job, or need a `MISE_ENV` config in every key, and Ruby 3.1.7 is compiled by
ruby-build, which the lock doesn't reach.

The evidence is in `crates/nmax/tests/mise.rs` (tested and source claims about mise and mise-action) and
[releasing.md, Assumptions](../releasing.md#assumptions).

### Consequences

* Good, because every install of a `mise.toml` tool, locked or not, is checked against the lock's sha256 for its
  platform, and a CI or release install with no entry for its platform fails before downloading.
* Good, because the release's Ruby 3.3.5 build revision is fixed until the lock is rewritten.
* Bad, because the lock is a trust input: an install may skip the provenance check `just mise-lock` recorded, so lock
  diffs need review.
* Bad, because `just mise-lock` downloads its own mise binary (checked against the workflows' sha256), and a newer
  local mise can rewrite the lock when it installs.
* Bad, because the other Rubies, Ruby compiled by ruby-build, and a precompiled Ruby whose locked build revision
  disappears upstream stay outside the lock's checksum.
