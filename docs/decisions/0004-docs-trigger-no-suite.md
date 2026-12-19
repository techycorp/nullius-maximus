# A doc change triggers no test suite

## Context and Problem Statement

`scripts/gate-scope` picks the gate's suites (`rust`, `node`, `python`, `ruby`) from a change's paths, locally in
`just check` and in CI's `scope` job. Since #17, and narrowed in #31, a doc gave the suites whose tests read it:
`README.md` gave every suite, `docs/python.md` and `docs/product.md` gave `python`, and a `*.md` inside a code dir gave
that dir's suite (a crate's `README.md` every suite, a binding's that binding's). `tests/gate_scope.rs`'s guard
`every_doc_gives_exactly_what_its_readers_need` enforced it by scanning every tracked file for doc names.

The user's rule ("Gates and CI" in their global instructions) is: "Set CI up so a doc-only change runs no suite, yet
every required status check still reports for a doc-only PR." The reader-based mapping deviated from it, and on
2026-12-18 the user confirmed: "ignore doc changes in test suites." Should a doc that a test reads still run that
test's suite?

## Considered Options

* Keep the reader-based mapping: a doc gives exactly the suites whose tests read it
* A doc gives no suite: every `*.md`, wherever it is, and everything under `docs/`, the root `CHANGELOG.md` excepted

## Decision Outcome

Chosen option: "A doc gives no suite: every `*.md`, wherever it is, and everything under `docs/`, the root
`CHANGELOG.md` excepted", because it is the user's rule, which they confirmed for this case. This reverses the reader-based mapping
of #17 and #31. `CHANGELOG.md` keeps `always`: that is the always-run checks (`scripts/version-check` reads it), not a
suite. Non-doc paths map as before, and a change to docs and code runs the code's suites. The mapping and its tradeoff
are stated in AGENTS.md, "CI and the gate's suites"; the tests are `tests/gate_scope.rs` and `tests/readme_check.rs`.

### Consequences

* Good, because a doc-only PR runs no suite, as the user's rule asks, and the mapping needs no scan of every tracked
  file, no list of files that name a doc without reading it, and no new rule when a test starts reading a doc.
* Good, because a docs-only change still can't delete or rename a README that a package ships:
  `scripts/readme-check`, an always-run check that CI's `scope` job runs on every PR, refuses a missing README that a
  tracked `Cargo.toml`, `pyproject.toml` or `*.gemspec` names, or that the npm package's committed file list
  (`bindings/node/ts/package-files.txt`) lists. Those are every README a package ships from this repo.
* Bad, because a change to only a doc that a test reads (the README example tests, `docs/python.md`,
  `docs/product.md`) runs none of those tests, so a broken example passes CI and surfaces on the next run of that
  suite, in a later change.
