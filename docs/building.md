# Building nmax

`just --list` shows the recipes, run from the repository's root; what each one runs and needs is in its comment in the
`justfile`. The rules for working here are in [AGENTS.md](../AGENTS.md), "Commands", and a map of the directories in
[layout.md](layout.md).

The gate needs [mise](https://mise.jdx.dev/), which installs the tools `mise.toml` pins, and rustup, which reads
`rust-toolchain.toml`. After changing `mise.toml`, run `just mise-lock` and commit both.

- **The gate:** `just check` runs the [always-run checks](glossary.md#always-run-checks) and the
  [suites](glossary.md#suite) a change needs, `just check-all` every suite, and `just gate ruby` the suites named. It
  is the fast tier only. A tree that already passed the same suites skips it (the [gate memo](glossary.md#gate-memo));
  `NMAX_GATE_FORCE=1` runs it anyway.
- **Slow checks:** the [slow tier](glossary.md#slow-tier) (`just slow`) and the Lean model (`just spec`,
  `just mutants`) run weekly on GitHub and on request. The Lean recipes need Lean at `spec/lean/lean-toolchain`'s
  version.
- **Against real systems,** with the network: `just real`, nmax's own claims (weekly on GitHub too, without the Python
  install route's claim, which needs your SSH key); `just py-smoke [rev]` and `just gem-smoke-local`, the packages in
  throwaway projects.
- **Building:** `just release` builds `target/release/nmax`, `just install` copies it to `~/.local/bin` after the whole
  gate, and `just ts-build` regenerates the committed TypeScript output.
