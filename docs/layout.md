# Where things are

A map of the repository for people and agents working on nmax. What a file does is in its header, and most tests are
named after what they test. How to build and test: [building.md](building.md) and [AGENTS.md](../AGENTS.md). How the
crates fit together: [product.md](product.md), section 6.

## The core and the CLI

- `crates/nmax-core`: the Rust [core](glossary.md#core), checked against [fixtures](glossary.md#fixture) from the
  [Lean](glossary.md#lean) model in `spec/lean`. Its `src/bind` is the layer every binding shares: plain data, the
  declaration checks and their wording, and the binding calls' logic.
- `crates/nmax`: the Rust [wrapper](glossary.md#wrapper). `crates/nmax/tests` also holds nmax's own claims about its
  build, release and CI tools.
- `src/`: the `nmax` binary, the cargo side of the assumption [ratchet](glossary.md#ratchet); the count and the verdict
  are the core's.
- `tests/`: the CLI, and the scripts, the workflows and the repo's metadata.
- `scripts/`: the gate's and the build's scripts.

## The bindings

One directory per language under `bindings/`, each holding its extension crate and its package. Each binding maps its
language's values field for field to `nmax_core::bind`; `bindings/shared` holds the mapping the Node and Python crates
share (through `#[path]`). In each, `red/` is the [red corpus](glossary.md#red-corpus) and `claims/` under its tests
holds nmax's own claims, whose real tier is never in the gate.

- `bindings/node`: the npm package `@techycorp/nmax`; the crate at its top, the TypeScript in `ts/`. `ts/dist` and
  `ts/native/binding.d.ts` are generated and committed. The addon ships in a package per platform, `npm/<key>`; the
  loader takes `ts/native`'s build when its `build.json` exists (the repo's), else the installed platform package. The
  release's main `package.json` lists the platform packages as optional dependencies; the committed one has none.
- `bindings/python`: the Python package (pyo3, maturin). `tests/trusted` holds the pyo3, CPython and pytest claims, and
  `negative/` the type-level negative cases.
- `bindings/ruby`: the gem `techycorp-nmax`, its own Cargo workspace (`scripts/lock-agree` keeps the two `Cargo.lock`s
  agreeing). It ships a precompiled gem per platform and a fallback gem with no native code.

The packages' native libraries are built with the [path remap](glossary.md#path-remap); `maturin develop` and the
gate's own cargo builds are not.

## Release tooling

How to release: [releasing.md](releasing.md); what the workflow does and when it runs: the header of
`.github/workflows/release.yml` and [ADR 0005](decisions/0005-release-dry-run-on-release-inputs.md) (release dry run).

- `release/expected.txt` lists every artifact a release publishes.
- `scripts/release/` holds the workflow's scripts; the registries' answers they read are claims in
  `crates/nmax/tests/registries.rs`.
