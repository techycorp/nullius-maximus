# nmax in Rust

How to use nmax from a Rust crate. The example is in the [README](../README.md#rust); what nmax does, precisely, is in
[product.md](product.md).

A claim is `#[claim]` on the test function that backs it; `source!` and `assumption!` declare source claims and
assumptions in test code.

## Install

A consumer adds `nmax` from crates.io as a dev-dependency and declares the `real` feature
that turns on the [real tier](glossary.md#real-tier):

```sh
cargo add --dev nmax
```

```toml
[features]
real = []
```

To take an unreleased commit instead, use a git dependency over SSH, pinned to it:
`nmax = { git = "ssh://git@github.com/techycorp/nullius-maximus.git", rev = "<sha>" }`. It needs SSH access to
the repository. Before 1.101, Cargo fetches by default with its built-in git, which authenticates SSH only through a
running ssh-agent, so set `[net] git-fetch-with-cli = true` in `.cargo/config.toml` to fetch with the git executable
instead. From 1.101 that is the default when git is installed (the source claim in `crates/nmax/tests/cargo.rs`).

Supported: Linux x86_64 and arm64 (glibc) and macOS arm64. nmax's CI runs the gate on Linux for each
change, and on macOS weekly. Windows is not supported.

**Dependency floors.** `nmax-macros` asks for `syn` 3.0.0, `quote` 1.0.35 and `proc-macro2` 1.0.91 or later
(`syn` 3.0.0's own minimums), so `cargo add` works on a lock already at those; an older lock needs
`cargo update -p <crate>` first.

## The tiers

`cargo test` runs each claim's `<claim>::nmax_fast`. `cargo test --features real -- ::nmax_real` runs the real tier.
Rust has no guard binary: run the real tier behind the listing guard in [product.md](product.md), section 5, "The
empty-run guard". The real tier is never part of the gate.

## The version probe

`nmax::interface! { …, unreachable = …, version_probe = path }` (before `block_on`), a
`fn(&T) -> Result<String, Box<dyn Error>>`. What it answers and when a claim is red: [product.md](product.md),
section 3, "The version probe".

## The assumption ratchet

`nmax ratchet [--file F] [cargo test args…]` in the consumer's gate, with the features the gate builds, e.g.
`nmax ratchet --features real`. It counts the tests named `<name>::nmax_assumption` and fails unless the count
equals the number in the [count file](glossary.md#count-file). Details: [product.md](product.md), section 4a.

Install `nmax` per repository, at the version the consumer's `Cargo.lock` pins, so the CLI can't drift from the
macros. The binary is in the `nullius-maximus` crate. A `just` recipe can do this:

1. Read the version with `cargo pkgid nmax`, which ends in `#nmax@<version>` for nmax from crates.io.
2. Run `cargo install --locked nullius-maximus --version <version> --root target/nmax-cli/<version> --bin nmax`,
   and rebuild only when the version changes.

For a git dependency on an unreleased commit, `cargo pkgid nmax` gives the rev instead; install from it with
`cargo install --locked --git ssh://git@github.com/techycorp/nullius-maximus.git --rev <rev>
--config net.git-fetch-with-cli=true --root target/nmax-cli/<rev> nullius-maximus --bin nmax`. `cargo install`
ignores the repository's `.cargo/config.toml`, hence the `--config`. In a gate, bind the path first,
so a failed build fails the line: `cli="$(just nmax-cli)" && "$cli" ratchet …`. Inside a `$(…)` argument the
failure is lost. `cargo run` can't run a dependency's binary, so there is no lighter way. A global `just install`
from this repository works, but is unpinned.

An `nmax` whose name for the test doesn't match the consumer's pinned macros counts 0 and fails loudly, unless the
count file says 0.
