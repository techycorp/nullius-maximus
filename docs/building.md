# Building nmax

The main `just` recipes, run from the repository's root; `just --list` shows them all. What each recipe runs is in its
comment in the `justfile`; the rules for working here are in [AGENTS.md](../AGENTS.md), "Commands", and which file
holds what in [layout.md](layout.md).

The gate needs mise: `mise.toml` pins bun 1.4.4, Node 26.13.0, uv 0.12.24, Ruby 3.3.5, cargo-about 0.9.3 and
actionlint 1.7.12. The TS, Python and Ruby steps run their tools through `mise exec --`, `scripts/actionlint` runs
actionlint, and `just notices` runs cargo-about. A test fails when a TS suite runs on another runtime or version. Rust is
pinned by `rust-toolchain.toml`. `mise.lock` holds each tool's download URL and sha256; after changing `mise.toml`,
run `just mise-lock` and commit both.

## The gate

```
just check        # the always-run checks and the suites this change needs (AGENTS.md, "CI and the gate's suites")
just check-all    # the whole gate: the always-run checks, then every suite: the rust suite (clippy, unit, fixture and CLI tests), then just ts-check, py-check and rb-check
just gate ruby    # the always-run checks and the suites named (rust, node, python, ruby)
just ts-check     # the TS side (the node suite): bun install, the addon, tsc, bindings/node/ts/dist and binding.d.ts fresh, vitest under Node, type-level negative cases, the red corpus, the TS ratchet, the package checks
just py-check     # the Python side (the python suite): the extension, ruff, mypy, basedpyright, pytest in-process, the negative cases, the red corpus, the ratchet
just rb-check     # the Ruby side (the ruby suite): the extension, rspec, the red corpus, the ratchet, rubocop
```

The gate is the fast tier only: unit and integration tests, lint, types, formatting and static checks. The
[slow tier](glossary.md#slow-tier) runs weekly on GitHub (`.github/workflows/slow-tiers.yml`, with the real tier and
the Lean model) and on request:

```
just slow         # all four below, with one timing summary
just slow-rust    # the macros' compile-fail cases, the Linux targets (needs both targets' standard libraries)
just slow-node    # the vitest suite under Bun
just slow-python  # every Python test, child processes included, under the coverage gate (fail_under)
just slow-ruby    # ruby -wc under 3.1.7, the :pure specs under 3.1.7 and 4.0.9, the fallback gem, and on macOS the arm64-darwin gem
```

The Lean model, weekly on GitHub in the same workflow and on request (both need Lean at `spec/lean/lean-toolchain`'s
version):

```
just spec         # build and gate the Lean model
just mutants      # every deliberate bug in the Lean model must be caught (slow)
```

The [always-run checks](glossary.md#always-run-checks) and the [suites](glossary.md#suite) are in the glossary. The gate
prints each step's time as it ends (`gate-time: <step> <N> s`) and closes with a `gate-time: summary` table and the
total; a suite recipe run alone prints its own. A tree that already passed the same suites skips the gate (the
[gate memo](glossary.md#gate-memo)); `NMAX_GATE_FORCE=1` runs it anyway.

## Building and installing

```
just ts-build     # regenerate the committed bindings/node/ts/dist and bindings/node/ts/native/binding.d.ts
just release      # target/release/nmax (`nmax ratchet`)
just install      # check-all (the fast gate), release, copy nmax to ~/.local/bin
```

## Against real systems

These need the network.

```
just real         # nmax's own claims against the real systems (weekly on GitHub too, without the Python install route's claim, which needs your SSH key)
just py-smoke [rev]     # install nmax from a pushed commit (default HEAD) into throwaway uv projects on 3.13.11 and 3.10 and run it there
just gem-smoke-local    # build the gem, install it in a throwaway project and run it there
```
