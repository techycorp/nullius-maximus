# nullius-maximus

nmax checks what a project's tests believe about outside systems. Each belief is a [claim](docs/glossary.md#claim),
declared in the project's test code, and nmax checks its evidence mechanically: the real tier, wrong worlds, a
control, quoted sources, or a declared assumption. What nmax does: [README.md](README.md) and
[docs/product.md](docs/product.md). Terms: [docs/glossary.md](docs/glossary.md).

The code is one Rust core, `crates/nmax-core`, checked against fixtures from a Lean model (`spec/lean`), with a thin
wrapper per language:

- Rust: `crates/nmax`. Claims are `#[claim]` on the test function that backs them; `source!` and `assumption!` go in
  test code.
- TypeScript: `bindings/node`, the npm package `@techycorp/nmax`. `claim`, `source` and `assumption` go at a test file's
  top level.
- Python: `bindings/python`, the PyPI package `nmax` since 0.6.0 (installing: [docs/python.md](docs/python.md)). The
  `@nmax.claim` decorator, `nmax.source` and `nmax.assumption` go at a test module's top level.
- Ruby: `bindings/ruby`, the gem `techycorp-nmax`. `Nmax.claim`, `Nmax.source` and `Nmax.assumption` go in a spec or
  support file.

## Layout

Which file holds what, and which test checks it: [docs/layout.md](docs/layout.md). The recipes:
[docs/building.md](docs/building.md), `just --list`, and each recipe's comment in the `justfile`. The decisions:
`docs/decisions/` (MADR 4.0.0's minimal template, `NNNN-title-with-dashes.md`).

## Commands

Run from this repository's root. Each recipe's comment in the `justfile` says what it runs.

- Rust is pinned by `rust-toolchain.toml` (1.99.1, with rustfmt and clippy); a `RUSTUP_TOOLCHAIN` set in the shell
  overrides it.
- `just fmt`: format Rust code. `just test`: the Rust tests (`cargo test --workspace`). `just release`: build the
  release binary.
- `just check`: the gate for this change: the always-run checks and the suites the change needs (see "CI and the
  gate's suites" below). Run it at checkpoints and before pushing. `just check-all`: the whole gate, every suite.
  `just gate [rust] [node] [python] [ruby]`: the always-run checks and the suites named. The gate (and `just install`)
  is the fast tier only ([ADR 0008](docs/decisions/0008-fast-local-gate-slow-tiers-weekly.md), fast local gate).
- Gate times: the gate prints every step's wall time and ends with a `gate-time: summary` table
  (`scripts/gate-steps.sh`, tested by `tests/gate_times.rs`). Read the summary before optimising or splitting the gate.
  A new command in a suite recipe runs as `gate_step <name> <command>`.
- The [slow tier](docs/glossary.md#slow-tier), never in `check`, runs on request and weekly on GitHub
  (`.github/workflows/slow-tiers.yml`): `just slow-rust`, `slow-node`, `slow-python`, `slow-ruby`, or `just slow` for
  all four. Weekly on GitHub too (its real job, minus the SSH install-route claim) and on request: `just real`,
  `just py-real`; and its lean job's `just spec`, `just mutants` (the Lean model). Local only, on request:
  `just py-smoke`, `just gem-smoke-local`, `just placeholders-dry-run`. What each runs:
  [docs/building.md](docs/building.md) and the `justfile`.
- Bumping Lean: change `spec/lean/lean-toolchain` and, in `slow-tiers.yml`'s lean job, the version and the sum
  together (`tests/slow_tiers_workflow.rs` holds the versions equal; the job itself checks the sum).
- `just linux-targets` (in `just slow-rust`) needs both targets' standard libraries for the pinned toolchain:
  `rustup target add x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu`. The gate doesn't run it, so it doesn't need
  them. The targets stay out of `rust-toolchain.toml`: the pin reaches consumers' builds from a checkout, so a
  `targets` key would make each consumer download two more standard libraries.
- mise: `just check` needs it (`mise.toml` pins the tools: [docs/building.md](docs/building.md)), and so does
  `cargo test --workspace` (`tests/actionlint.rs` and `tests/claim_actionlint.rs` run actionlint through mise; the
  first run downloads it). `mise.lock` ([ADR 0002](docs/decisions/0002-lock-mise-tools.md), lock mise tools) locks
  every tool `mise.toml` pins; what it does and doesn't check: ADR 0002 (lock mise tools) and
  [releasing.md, Assumptions](docs/releasing.md#assumptions) and [Sources](docs/releasing.md#sources) (the lock only
  pins versions and checksums until a machine has trusted this repo's mise config). Not locked: the other Rubies (ADR 0002, lock mise tools), Rust (rustup),
  uv's Python, just.
  - After changing `mise.toml`, run `just mise-lock` and commit both (`scripts/mise-lock`'s header says how it writes
    the lock).
  - Another mise may rewrite `mise.lock` when it installs (2026.12.4 adds a `url_api` line to bun's macos-arm64
    entry): don't commit that, restore the file.
  - Keep `mise.toml` to plain `[tools]` versions: `[settings]`, `[tool_config]` and the like make mise ask for trust.
  - Bumping mise: change the version and sums in `.github/actions/setup-mise/action.yml`, `release.yml` and
    `scripts/mise-pinned` together (`tests/mise_pinned.rs`, `tests/setup_mise_action.rs`), then rerun
    `just mise-lock`.
- Node (`just ts-check`, the node suite): after changing `bindings/node`'s exports or `bindings/node/ts/src`, run
  `just ts-build` and commit what it regenerates. A red-corpus test's places are its file's lines, so moving a body in
  `bindings/node/ts/red/js-texts.test.ts` means updating its `expect:` lines. Use bun for packages, in
  `bindings/node`; never hand-edit dependency sections.
- Python (`just py-check`, the python suite, which runs `just py-venv` first): the justfile exports `PYO3_PYTHON` as the crate's
  venv interpreter, so every cargo build of nmax-py needs `just py-venv` first (`gate-rust`, `gate-python-rust` and
  `test` run it). Budget: 30 s of the gate's time for `py-check` and nmax-py's clippy (measured at PY1: 5 s warm; at
  PY5, after the split: 7 s); a later step that exceeds it says so, and the fix is moving slow tests out, not raising
  it. `py-check` runs pytest with `-m "not child"`; a test module that imports `subprocess` or the trusted claims'
  `children` helper must carry `pytestmark = pytest.mark.child` (`tests/unit/test_suite_split.py` checks it), and
  runs only in `just slow-python`, with the coverage gate. Use `uv add` for Python packages, never hand-edit
  dependency lists.
- Ruby (`just rb-check`, the ruby suite): add gems with `bundle add … --group development` in `bindings/ruby/`;
  rubocop sits in the `lint` group, which the other Rubies leave out.
- Assumption ratchets: adding or removing an assumption changes its [count file](docs/glossary.md#count-file) in the
  same change: `nmax-assumptions` (Rust, `assumption!`), `bindings/node/ts/nmax-assumptions` (an `assumption()` in
  `bindings/node/ts/tests`), `bindings/python/nmax-assumptions` (an `nmax.assumption` in `bindings/python/tests`),
  `bindings/ruby/nmax-assumptions` (an `Nmax.assumption` in `bindings/ruby/spec/claims`).
- Releasing: [docs/releasing.md](docs/releasing.md), the runbook; the release tooling:
  [docs/layout.md](docs/layout.md#release-tooling). `just placeholders-publish` is the user's, run once by hand;
  builders never run it.
- `just install`: check-all, build, and copy the binary to `~/.local/bin`. Only install when requested; normal
  development does not need to replace the installed binary.

## CI and the gate's suites

- The gate has four [suites](docs/glossary.md#suite), `rust`, `node`, `python` and `ruby` (the justfile's
  `gate-rust`, then `ts-check`, `py-check`, `rb-check`), the fast tier only (`tests/gate_suites.rs` holds that no gate
  recipe runs a slow-tier command), and [always-run checks](docs/glossary.md#always-run-checks) that every gate runs
  first. Without `rust`, a `node` or `python` gate also runs its binding crate's clippy and tests.
- `scripts/gate-scope` maps changed paths to suites (tested by `tests/gate_scope.rs`;
  [ADR 0004](docs/decisions/0004-docs-trigger-no-suite.md), docs trigger no suite). Per path, the first rule that
  matches wins; renames count both paths:
  1. `CHANGELOG.md` (the root's): `always`, no suite but the always-run checks (`scripts/version-check` reads it).
  2. `docs/**`, and any other `*.md` anywhere, a binding's, a crate's or the root's: nothing.
  3. Any `Cargo.toml`, `Cargo.lock` or `THIRD-PARTY-NOTICES`: all.
  4. `bindings/<lang>/**`: that binding's suite.
  5. `src/**`, `tests/**`, `nmax-assumptions`, `package-files.txt`: `rust`.
  6. Anything else, the shared inputs (`crates/`, `justfile`, `scripts/`, `.github/`, `mise.toml`, `mise.lock`,
     `release/`, `rust-toolchain.toml`) and unknown paths included: all.

  The tradeoff: a change to only a doc that tests read (`README.md`'s examples, `docs/python.md`, `docs/product.md`,
  the crates' and bindings' READMEs) runs none of those tests, so a doc edit that breaks an example passes CI; the
  break surfaces on the next run of that suite, in a later change whose scope includes it or in `just check-all`. A
  change to docs and code runs the code's suites, and the docs add none. A docs-only PR still runs `scripts/conflict-check` and `scripts/readme-check` in CI's `scope` job, so it can't commit
  a conflict marker or delete or rename a README a package ships.
- `just check` judges the change from the merge base with the remote-tracking `origin/master` to the working tree,
  untracked files included; with no suite it runs only the always-run checks, and with no remote-tracking
  `origin/master`, or no merge base with it, it runs every suite and warns. `origin` must be the upstream repo: a fork
  whose `origin/master` already holds the branch's commits gives too narrow a scope.
- CI (`.github/workflows/ci.yml`; its header and `tests/ci_workflow.rs`) runs on pull requests and on the merge queue's
  merge groups, never on a push to master. Linux runs `just gate` with the whole scope; macOS is split between two
  [macOS halves](docs/glossary.md#macos-half) ([ADR 0007](docs/decisions/0007-split-the-macos-check.md), split the
  macOS check). The ruleset's three required checks are `check (ubuntu-24.04)`, `check (ubuntu-24.04-arm)` and
  `check (macos-latest)`. `release.yml` doesn't run on merge groups: it is no required check.
- CI's caches: `.github/workflows/cache-warm.yml` saves the check jobs' mise and cargo caches on master, where every PR
  can restore them; its header says when it runs and when to bump `cache_key_prefix` (the other Rubies changed) or
  the shared-key's `gate-` prefix (what the gate compiles changed), in both workflows. A PR whose key files match
  master's restores master's cargo cache, an exact hit, and saves nothing; a PR that changes a key file restores it as
  a partial match (rust-cache's restore key leaves out the hash of the Cargo manifests, locks and toolchain files, so
  a toolchain-file change that keeps the rustc version restores too), and starts cold only when it changes the rustc
  version or a file the shared-key hashes; either way it saves its own once.
- The merge queue's run is the merged-tree check ([ADR 0006](docs/decisions/0006-merge-queue.md), merge queue): it
  runs CI on the PR applied to the latest master and the entries ahead of it, and squashes it into master when the
  three required checks pass there; a red queue run takes it out of the queue, unmerged. A branch need not be up to
  date with master: merge master into it only to resolve a conflict, not to rerun CI. Merge with plain
  `gh pr merge <n>`: when the base requires a queue, gh turns on auto itself, so the PR joins the queue once its own
  checks pass, and ignores a merge method flag, warning "The merge strategy for master is set by the merge queue"
  (gh's `pkg/cmd/pr/merge/merge.go`). The PR title must be a Conventional Commits subject, since the repository sets
  it as the squash commit's title (the queue's merges of PRs #42 to #45 used it).
- Don't also run a full local gate before merging, unless CI can't cover the work (the real tier, `just real`, runs
  locally on demand and weekly on GitHub). A change to the gate itself runs `just check-all` once locally; a change to
  the weekly workflow is proved by one dispatch on master right after its merge (`gh workflow run slow-tiers.yml`);
  agents run no slow recipe locally.
- `.github/workflows/slow-tiers.yml` (its header and `tests/slow_tiers_workflow.rs`) runs the slow tier, the real
  tier and the Lean model's checks and mutants weekly and by hand, never on a push, a pull request or the merge queue:
  it blocks nothing, and a red run shows only in the Actions tab. `release.yml`'s trigger drops it, so changing it
  runs no release dry run (`tests/release_trigger.rs`).

## Working conventions

- Imports climb one level at most (`../x`, `super::x`); anything further is imported by name: `#src/…` in the
  TypeScript tests (never in `ts/src`, which ships), `require "nmax/…"` or `"scripts/…"` in the specs, `crate::`, a
  `[workspace.dependencies]` entry or `nmax_test_support` in Rust ([ADR 0009](docs/decisions/0009-imports-by-name-one-level-at-most.md),
  imports by name). The gate's `scripts/imports-check` and ruff's TID252 refuse the rest.
- Hangs: every test that spawns a process has a hard timeout that fails the test. A hang must turn into a red test,
  never a wait. `scripts/run-timed` (tested by `tests/run_timed.rs`) runs a command that can hang under a hard limit.
- Executables in tests, under the [write/spawn lock](docs/glossary.md#writespawn-lock): write them only with
  `common::write_exec`; a test binary that writes them spawns only through `common::spawn` or `common::output_within`;
  no `fs::copy` in `tests/` or `crates/*/tests/` (copy bytes, as `release_artifacts.rs`'s `copy_file` does).
  `tests/write_spawn_guard.rs` enforces it.
- [Gate memo](docs/glossary.md#gate-memo): a checkout of a tree that already passed the same suites skips the gate.
  `NMAX_GATE_FORCE=1` runs a gate anyway. A worktree that needs the gate's products (the addon `just real` uses) runs
  it with `NMAX_GATE_FORCE=1`, or builds just those with `just real-deps`.
- One target dir per worktree (tested by `tests/gate_targets.rs`): every gate builds in its own worktree's target dirs,
  because a target dir shared across worktrees once let one worktree link another's artifacts (cargo 1.99.1,
  apparently because cargo judges a path crate fresh by mtime; observed once, not tested).
- Iterate on the tests being touched (single files, single crates); run `just check` at checkpoints and before pushing.
- Branches, commits and review:
  - One feature is one branch and one PR. A separate PR only for work that is useful on its own, or that later work
    depends on.
  - Commit early and often, in small parts. Review the largest set of commits that makes sense as a unit given the
    plan: one review per plan step or coherent chunk (e.g. 'npm publish path', 'wheel build container'), over that
    chunk's commit range with its sources, not one per commit. A fix round reviews only the fix commits against the
    findings. Two reviewers per chunk only when it touches publishing, tokens or OIDC, shipped-package builds, a user's
    live config, serious security, or is a large plan or architectural job; otherwise one. One integration pass over
    the whole branch at PR time.
  - Push when CI evidence is needed (e.g. release dry runs) or when the feature is done; the merge queue's run then
    checks the merged tree (see "CI and the gate's suites").
- Suggest mathlib, Batteries, TLA+ or similar as soon as they're valuable and needed; add them only with the
  maintainer's OK.
- Add regression tests for bug fixes, including malformed input. Use temporary repositories for filesystem and CLI
  tests.
- Preserve deterministic diagnostics and summaries. Update CLI tests when intentionally changing output.
- CLI exit codes: 0 for success, 1 for a failed or errored ratchet, 2 for invalid command-line usage.
- Update `README.md`, the language guide (`docs/rust.md`, `docs/typescript.md`, `docs/python.md` or `docs/ruby.md`)
  when changing user-facing behavior.
- Every PR with a user-visible change adds its line under `## [Unreleased]` in `CHANGELOG.md` (Keep a Changelog
  1.1.0); a release moves those lines under its version.
- Review existing changes before editing; do not overwrite unrelated work.
