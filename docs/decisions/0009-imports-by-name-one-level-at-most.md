# An import climbs one level at most; anything further is imported by name

## Context and Problem Statement

The user asked, for every repo (2026-12-22), that imports such as `../../../../x` go: an import climbs at most one level
(`../x`, `super::x`), and anything further away is imported by its fully qualified name. This repo had 102 deeper ones:
48 TypeScript, 31 Ruby and 23 Rust, all but 13 of them in tests. The packages it publishes must stay the same, so a name
that resolves only in this repo must not ship in one. Where does each language's name come from, and what keeps deep
imports from coming back?

## Considered Options

* Names from published manifests (`imports` in `bindings/node/package.json`), shared Rust test helpers as `#[path]`
  modules, and a linter per language
* Names from files that never ship, shared Rust test helpers in an unpublished crate, and one check script for the
  languages here without a linter that covers imports

## Decision Outcome

Chosen option: "Names from files that never ship, shared Rust test helpers in an unpublished crate, and one check script
for the languages here without a linter that covers imports", because the npm package then stays
byte for byte the same, the crates keep their file lists and dependencies, and the check needs no new dependency.

* TypeScript: the tests import `#src/`, `#dist/` and `#native/`, from the unpublished `bindings/node/ts/package.json`.
  Code under `ts/src`, which ships as `ts/dist`, must not use them; the check refuses it.
* Ruby: the specs `require` the gem's files by name, and `scripts/` and `ext/` from `bindings/ruby` (`-I .` in
  `.rspec`).
* Rust: `crate::` paths; path crates declared once per workspace, in `[workspace.dependencies]`; test helpers in
  `crates/nmax-test-support`, `publish = false` and depended on by path with no version, so cargo leaves it out of the
  published manifests (`scripts/version-check` refuses a version on it).
* The check: `scripts/imports-check`, an always-run check, for TypeScript, JavaScript, Ruby, Rust and `Cargo.toml`
  (tests: `tests/imports_check.rs`); ruff's TID252 for Python.

Two deep imports stay, listed in the script: `bindings/node/src/map.rs` and `bindings/python/src/map.rs` compile
`bindings/shared/map.rs` into their own crates, against each crate's own DTO types, which a library crate couldn't name.
The Ruby workspace's `[workspace.dependencies]` also holds three paths two levels up: it is apart from the root
workspace, and a workspace's table is where a path gets its name, so the check doesn't read it as an import.

### Consequences

* Good, because moving a test file no longer changes its imports, and a version bump edits each path crate's pin once
  per workspace instead of once per dependent.
* Good, because the gate names each new deep import by file and line, in every change.
* Bad, because the script reads text with patterns, not parsers: a specifier built at run time passes unseen.
* Bad, because paths that import nothing (`new URL`, `File.expand_path`, the justfile's) still climb; the check doesn't
  read them.
