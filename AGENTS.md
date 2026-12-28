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
- Python: `bindings/python`, the PyPI package `nmax`. The `@nmax.claim` decorator, `nmax.source` and
  `nmax.assumption` go at a test module's top level.
- Ruby: `bindings/ruby`, the gem `techycorp-nmax`. `Nmax.claim`, `Nmax.source` and `Nmax.assumption` go in a spec or
  support file.

A map of the directories: [docs/layout.md](docs/layout.md). Decisions: `docs/decisions/`. Releasing:
[docs/releasing.md](docs/releasing.md).

The project is run on Stackrat, as `nmax`. Its file, `.stackrat`, is git-ignored because Stackrat has no public side
yet, so a new clone or worktree doesn't have it. Rethink this once Stackrat has a public side.

A bare question or decision number in the code and docs, such as Q48 or Decision 32, is from the project's private archive.

## Commands

Run from this repository's root. `just --list` shows the recipes; each one's comment in the `justfile` says what it
runs and needs.

- `just check`: the gate for this change. Run it at checkpoints and before pushing; in between, iterate on the tests
  being touched (single files, single crates). `just check-all`: every suite.
- The gate ends with a `gate-time: summary` table: read it before optimising or splitting the gate. A new command in a
  suite recipe runs as `gate_step <name> <command>`.
- The gate is the fast tier only. The [slow tier](docs/glossary.md#slow-tier), the real tier (`just real`) and the Lean
  model (`just spec`, `just mutants`) run weekly on GitHub and on request.
  Agents run no `slow` recipe locally.
- `just placeholders-publish` is the user's; builders never run it. `just install` only when requested: development
  doesn't need the installed binary replaced.
- Rust: a `RUSTUP_TOOLCHAIN` set in the shell overrides the pin. The Linux targets `just linux-targets` needs stay out
  of `rust-toolchain.toml`: the pin reaches consumers' builds from a checkout, so a `targets` key would make each
  consumer download two more standard libraries.
- Bumping Lean: change `spec/lean/lean-toolchain` and, in `slow-tiers.yml`'s lean job, the version and the sum
  together; only the weekly job checks the sum.
- mise: the gate and `cargo test --workspace` need it.
  - After changing `mise.toml`, run `just mise-lock` and commit both.
  - Another mise may rewrite `mise.lock` when it installs: don't commit that, restore the file.
  - Keep `mise.toml` to plain `[tools]` versions: `[settings]`, `[tool_config]` and the like make mise ask for trust.
  - Bumping mise: change the version and sums in `.github/actions/setup-mise/action.yml`, `release.yml` and
    `scripts/mise-pinned` together, then rerun `just mise-lock`.
- Node: after changing `bindings/node`'s exports or `bindings/node/ts/src`, run `just ts-build` and commit what it
  regenerates. Use bun for packages, in `bindings/node`.
- Python: every cargo build of nmax-py needs `just py-venv` first. Budget: 30 s of the gate's time for `py-check` and
  nmax-py's clippy; a later step that exceeds it says so, and the fix is moving slow tests out, not raising it.
- Ruby: add gems with `bundle add … --group development` in `bindings/ruby/`; rubocop sits in the `lint` group, which
  the other Rubies leave out.
- Adding or removing an assumption changes its [count file](docs/glossary.md#count-file) in the same change.

## CI and the gate's suites

- `scripts/gate-scope` maps changed paths to [suites](docs/glossary.md#suite); its header lists the rules. A change to
  only docs runs no suite, so a doc edit that breaks an example a test reads (the READMEs, `docs/python.md`,
  `docs/product.md`) passes CI and surfaces later, on the next run of that suite.
- `just check` judges the change from the merge base with `origin/master`. `origin` must be the upstream repo: a fork
  whose `origin/master` already holds the branch's commits gives too narrow a scope.
- The workflows' headers say what each runs and when, and when to bump a cache key's prefix
  (`.github/workflows/cache-warm.yml`).
- Merging: `gh pr merge <n>`, no method flag. The PR joins the merge queue once its checks pass, and the queue's run is
  the merged-tree check ([ADR 0006](docs/decisions/0006-merge-queue.md), merge queue): merge master into a branch only
  to resolve a conflict, not to rerun CI. A red queue run takes the PR out of the queue, unmerged. The PR title becomes
  the commit's subject, so it must be a Conventional Commits subject.
- **Don't wait for macOS on GitHub.** Turn on auto-merge and finish your work. If a macOS job fails, or finds no machine, whoever works
  here next sees it and deals with it.
- Don't also run a full local gate before merging, unless CI can't cover the work. A change to the gate itself runs
  `just check-all` once locally; a change to the weekly workflow is proved by one dispatch on master right after its
  merge (`gh workflow run slow-tiers.yml`).

## Working conventions

- Imports climb one level at most; anything further is imported by name: `#src/…` in the TypeScript tests (never in
  `ts/src`, which ships), `require "nmax/…"` or `"scripts/…"` in the specs, `crate::`, a `[workspace.dependencies]`
  entry or `nmax_test_support` in Rust ([ADR 0009](docs/decisions/0009-imports-by-name-one-level-at-most.md), imports by
  name).
- Hangs: every test that spawns a process has a hard timeout that fails the test. A hang must turn into a red test,
  never a wait. `scripts/run-timed` runs a command that can hang under a hard limit.
- Executables in tests, under the [write/spawn lock](docs/glossary.md#writespawn-lock): write them only with
  `common::write_exec`; a test binary that writes them spawns only through `common::spawn` or `common::output_within`;
  no `fs::copy` in `tests/` or `crates/*/tests/` (copy bytes, as `release_artifacts.rs`'s `copy_file` does).
- [Gate memo](docs/glossary.md#gate-memo): a checkout of a tree that already passed the same suites skips the gate. A
  worktree that needs the gate's products (the addon `just real` uses) runs it with `NMAX_GATE_FORCE=1`, or builds just
  those with `just real-deps`.
- One target dir per worktree: every gate builds in its own worktree's target dirs, because a target dir shared across
  worktrees once let one worktree link another's artifacts (apparently because cargo judges a path crate fresh by
  mtime; observed once, not tested).
- Suggest mathlib, Batteries, TLA+ or similar as soon as they're valuable and needed; add them only with the
  maintainer's OK.
- Bug fixes get regression tests, malformed input included. Use temporary repositories for filesystem and CLI tests.
- Preserve deterministic diagnostics and summaries. Update CLI tests when intentionally changing output.
- CLI exit codes: 0 for success, 1 for a failed or errored ratchet, 2 for invalid command-line usage.
- A change to user-facing behaviour updates `README.md` and the language guides (`docs/<language>.md`), and adds its
  line under `## [Unreleased]` in `CHANGELOG.md`.
