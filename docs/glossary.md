# Glossary

### about

**Short:** which subject, and which part of it, something concerns.

A label such as `stripe:payments` that says which outside system a claim, stand-in or assumption is about.

Technical: any non-empty string, compared only for equality, by convention `ecosystem:name` for a package and `system:part` otherwise; in Rust it comes from the claim's `interface!`, elsewhere from `subject(…)`.

### allowance

**Short:** the span in which strict mode lets a stand-in install stubs.

While a declared stand-in builds its fake answers, [strict mode](#strict-mode) lets its stubs through; a stub made at any other time is refused.

Technical: open while a stand-in's, an own-code stand-in's or the subject's `unreachable` factory runs (Python: up to its first `yield`) and closed when it returns, so a thread or task the factory starts may not inherit it.

### always-run checks

**Short:** the checks every run of nmax's gate makes, whatever the change.

Quick checks that run first in every gate, even for a change that needs no test suite, such as a change to docs only.

Technical: the `gate-always` recipe (the format check, `scripts/conflict-check`, `scripts/readme-check`, `scripts/actionlint` and `scripts/version-check`) and the root crate's tests (inside the rust [suite](#suite) when it runs); `scripts/gate-scope` answers `always` for a change that needs them and no suite.

### artifact manifest

**Short:** the list of a release's built artifacts, with their checksums.

Before anything is published, the release checks every file it built and records each one with its fingerprint, so what the registries later serve can be compared with what was built.

Technical: the JSON `scripts/release/artifact-check --manifest` writes when every check passes (`{version, commit, artifacts: [{registry, name, version, key, file, sha256, integrity}]}`), read by `scripts/release/verify-served`; not the legacy [manifest](#manifest).

### assertion

**Short:** the check in a test that decides pass or fail.

The line in a test that says "the answer must be this"; if it doesn't hold, the test fails.

Technical: the code inside `asserting(…)` or `clause(K, …)`; a failure there is an assertion failure, while any other error is an error, so the call to the subject stays outside it.

### assertion site

**Short:** one place in a test's code where a clause is checked.

A single check call in a test, named by its file and line, so nmax can point at a check that never failed in any wrong world.

Technical: one `clause(…)` or `asserting(…)` call, identified by its caller's `file:line`; see [site note](#site-note).

### assumption

**Short:** a belief about a subject that nothing checks, recorded so it stays visible.

When a fact can't be tested and no page of the subject states it, it is written down as an assumption: what we believe and how we came to believe it. It is never green and never evidence; every run lists it, and the [ratchet](#ratchet) counts it.

Technical: an `id`, `about`, `statement` and [`context`](#context), shown as a skipped or ignored test named `nmax_assumption` whose reason is the report.

### author's word

**Short:** something nmax takes from the claim's author, because no check can see it.

Some things only the person writing a claim can know, such as "no broken setup can make this test pass" or what a claim's `scope` says; nmax records them but can't check them.

### block of runs

**Short:** the report's list of a claim's runs, one line each.

The part of nmax's report that lists every run of a claim and how each came out.

Technical: one line per run, and for a claim with several clauses each clause under each run as passed, failed (with cause and place) or not reached; printed when a claim is red and by a green real-tier test.

### claim

**Short:** one fact about a subject that nmax keeps checked.

A sentence such as "an impossible address returns ZERO_RESULTS", tied to the evidence that backs it. When a fact is worth a claim, and what it gets instead when it isn't: [when-to-use-nmax.md](when-to-use-nmax.md).

Technical: an `id`, an `about`, a `statement` and exactly one kind of evidence: a test ([tested claim](#tested-claim)) or quoted sources ([source claim](#source-claim)).

### claim file

**Short:** a test file that holds only claims, named so a build can find or skip it.

A consumer keeps its claims in their own test files with a recognisable name, so they sit beside its other tests yet can be left out where nmax doesn't run, such as on Windows.

Technical: by convention Rust `tests/claim_*.rs`, TypeScript `*.claim.test.ts`, Python `test_claim_*.py`, Ruby `*_claim_spec.rb` ([migrating-from-vendor-claims.md](migrating-from-vendor-claims.md), section 6); nmax doesn't check the names.

### claim header

**Short:** the comment lines atop a test that say which claim it backs.

Comment lines above a test stating the claim in words, the world in which the test must fail, its control and the code that relies on it, so a reviewer can judge the test without running it.

Technical: `Claim:`, `Fails if:`, `Control:` and `Relied on by:` lines; nmax reads none of them, and its [trusted base](#trusted-base) keeps them on plain tests.

### claims harness

**Short:** a separate, local-only test project holding a product's claims.

A small test project kept apart from a product's own build, so only the people who run the claims need nmax installed, and the product's CI and releases never touch it.

Technical: an unpublished project with its own `Cargo.toml`, `package.json`, `pyproject.toml` or `Gemfile` and lockfile that depends on the product by path, where both tiers, the ratchet and the real-tier guard run.

### clause

**Short:** one checkable part of a claim's statement.

A claim like "the server speaks TLS 1.2 and refuses 1.3" makes two promises; each is a clause, and each must be shown to fail on its own.

Technical: a named clause with its own assertion (`clause(K, …)`) and at least one wrong world in `fails_if`; a claim declared with a plain `statement` has one implicit clause.

### consumer check

**Short:** a trial port of real claims into a project that uses nmax.

One of a project's existing tests rewritten as an nmax claim and run in both tiers, to find what gets in the way of adopting nmax there.

### context

**Short:** how an assumption's belief was formed.

Where and when the belief came from, such as a log, a transcript or a manual run, with the date and the subject's version where known.

Technical: the `context` field of an assumption, non-empty free text that no rule reads.

### control

**Short:** a second claim that proves the real setup works before a claim's result is trusted.

Some claims pass when something is broken: "a bad request is refused" also passes if the network is down. A control is a claim that passes only when things work, run first on the same connection; if it fails, the claim is red.

Technical: `control = <claim>` names another tested claim with the same `about` and no control of its own; `control = none` declares that no broken setup can pass the test, which the [unreachable stand-in](#unreachable-stand-in) run checks.

### core

**Short:** the shared Rust library with the rules and the verdict.

The part of nmax that decides what to run and whether a claim is green, the same for every language.

Technical: `crates/nmax-core`, pure and without I/O, checked against [fixtures](#fixture) from the [Lean](#lean) model; each [wrapper](#wrapper) calls it.

### count file

**Short:** the file holding the number of assumptions the ratchet expects.

A file with one number in it, the number of assumptions the project has; the [ratchet](#ratchet) fails unless the count it finds equals it.

Technical: `nmax-assumptions` (missing means 0), at the Cargo workspace root, beside `package.json`, beside the `Gemfile` or at the nearest `pyproject.toml`'s directory; `--file` names another.

### depends_on

**Short:** the assumptions a claim or stand-in relies on.

A claim can say which unchecked beliefs it rests on, so they are tracked and worked down; it never makes the claim any more proven.

Technical: a list of assumptions on a claim, source claim or stand-in, printed as `depends on assumption X` under the statement; never evidence and no effect on the verdict.

### dry run

**Short:** a release run that builds and checks everything and publishes nothing.

The release workflow builds every package, tries each on its platform and checks them all, without publishing anything, so a broken release is caught before a version is tagged.

Technical: `.github/workflows/release.yml` on a pull request changing a [release input](#release-input) or on a manual dispatch; the publish jobs, `verify-published` and `github-release` run only on a `v*` tag push, so a dry run never enters the `release` environment.

### empty-run guard

**Short:** the check that a real-tier run ran at least one real-tier test.

A real-tier run that runs no claim at all would pass while checking nothing, for instance after a typo in a filter or a skip; the guard fails it instead. Also called the real-tier guard.

Technical: Rust counts the `::nmax_real` tests the run lists; TypeScript, Python and Ruby ship an `nmax-real-guard` command that lists the real-tier tests before the run and fails unless each one ran.

### evidence

**Short:** what backs a claim: a test or quoted sources.

Each claim says how it is backed: either a test that runs against the real subject, or the subject's own words, quoted from its documentation or code.

Technical: `verified.test` for a tested claim, `unverified.source` for a source claim.

### fails_if

**Short:** a tested claim's list of wrong worlds.

The stand-ins, and the real subject set up differently, on which the claim's test must fail, to prove it can catch a subject that behaves differently.

Technical: `fails_if = [worlds]`, or one list per clause, each entry a stand-in or [perturbation](#perturbation) with the claim's `about` and never also in `faithful`.

### faithful stand-in

**Short:** a stand-in that behaves like the real subject, used by ordinary tests.

The stand-in a project's ordinary tests already use instead of the real service. nmax runs the claim's test against it too: if the stand-in drifts from the claim, the claim goes red. A claim names one only where a product test uses that stand-in ([when-to-use-nmax.md](when-to-use-nmax.md), rules of thumb).

Technical: listed in a claim's `faithful = [...]`; the test must pass against each in the [fast tier](#fast-tier).

### fake

**Short:** the former name of a [stand-in](#stand-in).

Older text says fake, faithful fake, wrong-world fake and dead stub where nmax now says stand-in, faithful stand-in, wrong-world stand-in and unreachable stand-in.

Technical: the old checker's `vendor-claims.toml`, which no known repository uses any more, keeps its keys `[[fake]]` and `fake_globs`; see the [manifest](#manifest).

### fast tier

**Short:** the runs against stand-ins, with no network.

The part of the checks that runs with the ordinary test suite, quickly and offline.

Technical: a tested claim's faithful, wrong-world and (with `control = none`) unreachable runs, in the generated `nmax_fast` test; a source claim's `nmax_fast` checks only its URLs.

### fast-tier note

**Short:** the notice that a clause can be shown to fail only in the real tier.

A message the quick test run prints when a part of a claim has no broken version of the outside system there, only in the run against the real one, so the quick run's green says nothing about that part.

Technical: `nmax: <claim>: clause K: wrong world only in the real tier`, for a clause whose only wrong worlds are perturbations; never red.

### fixture

**Short:** a file of cases the Lean model writes and the Rust core must agree with.

Example inputs with the right answers, produced from the proven model, so the Rust code is checked against it.

Technical: `spec/lean/fixtures/*.json`, written by `just fixtures` and read by the core's tests.

### gate memo

**Short:** the record that lets nmax's gate skip a tree that already passed.

When the same committed files have already passed the same checks, running the gate again would prove nothing new, so it is skipped.

Technical: `scripts/gate-memo.sh`: one `<key> <tree hash>` line per pass in `<git common dir>/nmax-gate-green`, shared by every worktree, keyed by the [suites](#suite); a dirty tree never skips and is never recorded, and `NMAX_GATE_FORCE=1` runs the gate anyway (CI sets it).

### glibc floor

**Short:** the oldest Linux C library nmax's native code runs on.

A Linux build of nmax runs only on systems whose C library (glibc) is at least this version, so a lower floor reaches older systems.

Technical: the highest `GLIBC_` symbol version a shipped `.so` or `.node` needs; `scripts/release/artifact-check` checks it against the floor the release workflow passes (2.28 for the npm addons and the manylinux_2_28 wheels, 2.31 for the Linux gems; the npm addons' and the gems' floors are required parameters, the wheels' defaults to 2.28).

### header-only claim

**Short:** a claim written only as a `// Claim:` comment on a test.

A claim that sits in a test's comment and in no claims list, so no checker knows it exists.

Technical: in the old `vendor-claims.toml` setup (no known repository uses it now), a test with a `Claim:` header that no `verified_by` names.

### hosted subject

**Short:** a subject we can only reach as someone else's hosted service.

An outside system, such as a payments API or a public data feed, that we can't run a copy of ourselves, so we can't set its state or make it misbehave; [when-to-use-nmax.md](when-to-use-nmax.md) recommends claims for these and ordinary tests for the rest.

Technical: a [subject](#subject) with no instance under our control (in-process, a local program, our own other repository or Docker on localhost); an emulator of one is a [stand-in](#stand-in), not our own instance.

### injection point

**Short:** the one place where a test receives either a stand-in or the real subject.

The test gets its connection to the subject handed in from outside, so the same test can run against a stand-in or the real thing.

Technical: the test body's first argument, a value of the subject's type.

### interface

**Short:** how a test reaches a subject: its type, the real one and the unreachable one.

The declaration of one subject connection: what the test receives, how to connect for real, and how to make one that never works.

Technical: Rust `nmax::interface! { NAME: T, about = "…", real = …, unreachable = … }`, the counterpart of `subject(…)` in the other languages.

### Lean

**Short:** the proof language nmax's rules and verdict are proved in.

A language for writing mathematical proofs that a computer checks; nmax's rules are modelled there, and their key properties are proved, not just tested.

Technical: Lean 4 under `spec/lean`, built by `just spec`.

### macOS half

**Short:** one of the two CI jobs that share the macOS gate.

The macOS check runs as two jobs at once, each with about half of the test suites a change needs, so it ends sooner; one more job reports them together under the required check's name.

Technical: `check (macos-latest, 1 of 2)` (the `rust` and `node` [suites](#suite), or `always` alone) and `check (macos-latest, 2 of 2)` (`python` and `ruby`) in `ci.yml`'s check matrix, each running `just gate` with its share from `scripts/gate-split`; the `macos` job reports `check (macos-latest)`, green only when every check job is ([ADR 0007](decisions/0007-split-the-macos-check.md)).

### manifest

**Short:** the legacy `vendor-claims.toml`, which the old `nmax check` validates; no known repository uses one now.

The file where, before claims lived in tests, each fake and the claims it relied on were listed by hand; nmax itself has none.

Technical: `fake_globs`, `[[fake]]` and `[[fake.claim]]` entries, checked for consistency but not evidence by `nmax check` ([migrating-from-vendor-claims.md](migrating-from-vendor-claims.md), section 8).

### mutant

**Short:** a deliberate bug in the Lean model that a proof must catch.

To show a proof means something, nmax breaks the model on purpose and checks that the proof then fails.

Technical: listed in `spec/lean/mutants.txt` and run by `just mutants`.

### needs

**Short:** one clause of a claim relying on another.

When one part of a claim can only be checked once another holds, such as a field of a response that must arrive first, the dependent part says so and isn't expected to pass in the worlds that break the part it relies on.

Technical: `needs = [J: [K, …]]`: clause `J` is exempt in `K`'s wrong worlds, and only there; a cycle is refused.

### negative control

**Short:** a run that must fail, showing the test can fail.

If a test can never fail, its passing says nothing; nmax's wrong-world runs show it fails when the subject answers differently.

### neighbourhood

**Short:** a claim plus everything it names, which its test validates.

When a claim's test runs, it first checks the claim and the things it refers to against nmax's rules.

Technical: the claim, its control, the stand-ins either names and their unreachable stand-ins; there is no global registry.

### nmax

**Short:** nullius-maximus, this tool; `nmax` is its binary, Rust crate and Python package, `@techycorp/nmax` its npm package, `techycorp-nmax` its gem.

From the Royal Society's motto *nullius in verba*, "take nobody's word for it".

### not reached

**Short:** a clause whose assertion never ran in a run.

If a run stops before it checks some part of the claim, that part has no result, and nmax counts it as a failure of the run, never as a pass.

### own-code stand-in

**Short:** a declared stand-in for our own code, not for a subject.

A stand-in that replaces part of our own project rather than an outside system; it is the only way [strict mode](#strict-mode) lets a stub of our own code through, and no claim may use it.

Technical: Python `@nmax.own_code_stand_in`, Ruby `Nmax.own_stand_in`.

### own-repo rule

**Short:** a source claim may not quote the repository it lives in.

A quote from our own code or docs proves nothing about an outside system, so nmax refuses a source address that points into the claim's own repository.

Technical: the own repository is the `origin` remote of the git repository holding the claim's file; checked in both tiers and after redirects.

### packaging file

**Short:** a file `scripts/readme-check` reads for the READMEs it names.

The tracked `Cargo.toml`, `pyproject.toml`, gemspec and the npm package's file list, which `scripts/readme-check` reads for the READMEs they name, so a README a package ships can't go missing.

Technical: each tracked `Cargo.toml` and `pyproject.toml` (`readme = "<path>"`), `*.gemspec` (a double-quoted `"README…"` literal) and `bindings/node/ts/package-files.txt` (its README entries), wherever it is, a test fixture's included (e.g. `bindings/ruby/spec/fixtures/panic_probe/Cargo.toml`), and whether or not it names a README; the root's and the crates' `package-files.txt` lists are not packaging files, and neither is the legacy [manifest](#manifest).

### path remap

**Short:** rewriting the build machine's paths out of nmax's native libraries.

Compiled code remembers where its sources were on the machine that built it; the remap swaps those folders for neutral names, so a shipped library doesn't reveal the builder's home or user name.

Technical: rustc's `--remap-path-prefix` flags from `scripts/remap-rustflags` (repo root to `/nmax`, cargo home to `/cargo`, the sysroot to `/rustup`), checked by `scripts/path-check`.

### pending publisher

**Short:** a trusted publisher set up before its package exists.

A registry setting, on PyPI and RubyGems, that lets nmax's release workflow create a package on its first publish, so nobody uploads that first version by hand.

Technical: registered under the publishing account with the package's name (PyPI project `nmax`, gem `techycorp-nmax`) and the [trusted publisher](#trusted-publisher) values, and turned into an ordinary trusted publisher by the first publish; see [docs/releasing.md](releasing.md).

### perturbation

**Short:** the real subject set up differently, as a wrong world.

Instead of a stand-in, the real system is started or configured differently (a removed variable, another flag, an empty data directory) so that part of the claim is false, and the test must fail there.

Technical: a factory that takes the real value and returns a differently configured one, listed in `fails_if` beside stand-ins and run only in the real tier.

### placeholder version

**Short:** a 0.0.0 release that only claims a package name.

An empty first version, uploaded by hand on crates.io and npm, that exists only so the name can be tied to nmax's release workflow; the real releases come from CI.

Technical: the crates and npm packages `scripts/release/placeholders` builds (a crate's `Cargo.toml` at version 0.0.0 with `README.md`, `LICENSE` and a `src/lib.rs` holding only a doc comment; an npm package's `package.json` at version 0.0.0 with `README.md` and `LICENSE`; no code), published by `just placeholders-publish` and yanked or deprecated after 0.6.0; see [docs/releasing.md](releasing.md).

### positive control

**Short:** a run that must pass, showing the setup works.

If the setup itself is broken, a failing run proves nothing; a run that should pass shows the failures mean something. In nmax the faithful runs and the [control](#control) play this part.

### pre-state

**Short:** which of a release's artifacts a registry already had before it published.

Each publishing step first notes which files are already on its registry; a file already there was published earlier, perhaps from another build, so it is checked for coming from the right source rather than for matching the new build byte for byte.

Technical: `pre-state-<registry>-attempt-<n>`, lines `<file> published|missing`; a re-run of a job writes a later attempt, so `scripts/release/verify-served` reads the lowest.

### probe

**Short:** the call in a claim's test that asks the subject.

The part of a test that talks to the outside system and gets its answer, as opposed to the check on that answer.

Technical: kept outside `asserting` and `clause`, so a probe that crashes is an error, not an assertion failure ([product.md](product.md), section 3, "Assertion failure or error"); not the [version probe](#version-probe).

### quote

**Short:** exact words from a subject's page that a source claim relies on.

Words copied from the subject's documentation or code, as short as they need to be, which nmax checks are really there.

Technical: each `(url, quote)` pair of a source claim; green only if the normalized quote appears exactly once in the page's text, and a code URL must pin a full commit SHA.

### ratchet

**Short:** a recorded assumption count the test run holds the project to.

Each project records how many assumptions it has, and the check fails unless the recorded number equals the real one, so adding or removing an assumption shows in review.

Technical: `nmax ratchet` (Rust) or the `nmax-ratchet` command (TypeScript, Python, Ruby) counts the `nmax_assumption` tests the test runner lists against the [count file](#count-file).

### real tier

**Short:** the runs against the real subject.

The checks that need the network and credentials, run on demand rather than with every test run.

Technical: the control and real runs, the in-process wrong-world runs and perturbations, and source claims' quote checks, in the generated `nmax_real` test, enabled by Rust's `real` feature or `NMAX_REAL=1` elsewhere.

### real-tier guard

**Short:** another name for the [empty-run guard](#empty-run-guard).

### real-tier test

**Short:** the generated test that runs a claim's real tier.

The test that checks a claim against the real subject.

Technical: `<claim>::nmax_real` in Rust, `<name> > nmax_real` in TypeScript, and the `nmax_real` item or example in Python and Ruby; it never skips.

### red corpus

**Short:** claims that must fail, each with the lines its failure must print.

A set of deliberately broken claims the build runs one at a time, checking that each fails and says the expected words, so a change that silences or rewords a failure report shows up.

### release input

**Short:** a file whose change runs the release dry run on a pull request.

Every file but docs (any `*.md` outside the folders whose files ship in a package, the root `CHANGELOG.md` and the npm package's copying and license files aside, and everything in `docs/`), a package's own README, the root crate's tests, the Lean spec, the justfile, the other workflows and the gate's own scripts, so a new file counts until someone leaves it out on purpose.

Technical: a tracked path `.github/workflows/release.yml`'s `on.pull_request.paths` keeps (`**`, then named drops, with the shipped dirs and `bindings/node/`'s copying, license and licence `.md` files in any letter case kept again after `!**.md`, then each README a [packaging file](#packaging-file) names dropped again); `scripts/release/release-trigger` answers for a change set, and `scripts/release/workflow-check`'s rule 19 refuses dropping a file the release reaches or names, any file in a shipped dir but a README a packaging file names, or any of those npm root files ([ADR 0005](decisions/0005-release-dry-run-on-release-inputs.md)).

### relying code

**Short:** the product code that depends on a claim's fact.

The function or method in the product that would break if a claim's fact were false; a claim with none is not worth keeping ([when-to-use-nmax.md](when-to-use-nmax.md), rule 14).

Technical: not a field nmax reads today; named in a claim test's `Relied on by:` header line or a comment ([migrating-from-vendor-claims.md](migrating-from-vendor-claims.md), section 4), and a required field in [product.md](product.md)'s backlog item 1.

### run

**Short:** one execution of a claim's test against one world or the real subject.

Each claim's test runs several times: against each stand-in it names, against the unreachable stand-in when it has no control, and against the real subject, after its control when it has one.

Technical: faithful, wrong-world and unreachable runs in the fast tier; control, real, perturbation and in-process runs in the real tier; each ends in a pass, an assertion failure or an error, and a run that didn't happen is red.

### run handle

**Short:** the `t` a claim's test checks through, one per run.

Each time nmax runs a claim's test it hands the test a fresh handle, and the test reports each check through it, so results land in the right run.

Technical: the body's second argument, with `t.clause(K, …)` and `t.asserting(…)`.

### scope

**Short:** where a claim's test setup differs from real use.

Every claim says in words how its test differs from the way our code really uses the subject, or that it doesn't, so a reader knows what the claim covers.

Technical: `scope = "…"`, required and non-empty, printed under the statement; nothing checks its content.

### setup

**Short:** everything around the test that connects it to the subject: config, credentials, network, client.

A healthy setup shows the subject's real answers; a broken one (no network, wrong credentials, a misconfigured client) may show the test an answer the subject never gave.

### site note

**Short:** the notice naming a check that no wrong world made fail.

A report-only message pointing at a check in a test that none of the deliberately broken versions of the outside system made fail, so it may check nothing.

Technical: `nmax: <claim>: clause K: the assertion at <file:line> failed in no wrong world of this tier`, for each [assertion site](#assertion-site) reached in the passing runs; never red.

### slow tier

**Short:** nmax's own slow checks, left out of its gate and run weekly.

The checks of nmax's own code that take minutes, such as building on other Rubies or running the TypeScript tests under Bun, run once a week and on request instead of on every change, so the everyday check stays quick. Not a claim's tier, unlike the [fast tier](#fast-tier) and the [real tier](#real-tier).

Technical: `just slow-rust` (the macros' compile-fail cases, the Linux targets), `slow-node` (vitest under Bun), `slow-python` (every Python test, under the coverage gate) and `slow-ruby` (the other Rubies, the fallback gem, the arm64-darwin gem on macOS); `just slow` runs all four, and `.github/workflows/slow-tiers.yml` runs them and the real tier weekly ([ADR 0008](decisions/0008-fast-local-gate-slow-tiers-weekly.md), fast local gate).

### source claim

**Short:** a claim backed by the subject's own words, not a test.

For facts that can't practically be tested, such as a quota error, the claim quotes the subject's documentation or code, and nmax checks the [quote](#quote) is there.

Technical: `source(…)` with `about`, `statement`, `scope`, `version` and `(url, quote)` pairs; green when every quote is found exactly once.

### stand-in

**Short:** anything that takes a subject's place in a test.

Something that pretends to be the outside system so tests don't need the real one. Faithful stand-ins behave like the subject and serve the ordinary tests; nmax runs each claim's test against them to keep them honest. Wrong-world stand-ins behave as the subject would if the claim were false, to prove the test can fail.

Technical: a factory for a value of the subject's type, declared once and faithful or wrong-world per claim that names it, never both for one claim.

### statement

**Short:** the claim in words.

The human-readable sentence a claim stands for.

Technical: `statement = "…"`; no rule reads it, and it heads a red claim's report.

### strict mode

**Short:** every stub made through a hooked mocking library must come from a declared stand-in.

A guard over the fast test suite: a stub set up through a mocking library nmax hooks, and not by a declared stand-in, is refused, so no test can quietly replace something behind nmax's back.

Technical: always on in Python (on `responses`) and Ruby (on webmock), raising `StrictModeError` at the stub's call site outside an [allowance](#allowance); TypeScript and Rust have none.

### subject

**Short:** an outside system the code relies on but doesn't define.

What a claim, an assumption or a stand-in is about: a third-party API, the OS, a library, a runtime, or our own other repository. Our own code in the same repository is not a subject; ordinary tests cover it. Which subjects are worth a claim: [when-to-use-nmax.md](when-to-use-nmax.md).

Technical: named by [`about`](#about); formerly called the [vendor](#vendor).

### subject version

**Short:** which version, or range, of its subject a claim is about.

Every claim says which versions of the outside system it was written and checked for, such as "2.0 and later, before 3".

Technical: a required `version` on each claim: a range such as `">=1.2, <2"`, `any`, or `exact(…)` for opaque values; checked in the real tier when the subject has a [version probe](#version-probe).

### suite

**Short:** one of the four parts of nmax's gate, one per language side.

nmax's gate is split into four groups of checks, so a change runs only the groups its files can affect.

Technical: `rust` (the `gate-rust` recipe), `node` (`ts-check`), `python` (`py-check`) and `ruby` (`rb-check`); `scripts/gate-scope` picks the suites a change needs, `just gate <suites>` runs them after the [always-run checks](#always-run-checks), and `just check-all` runs all four; each suite's slow checks are its [slow tier](#slow-tier).

### tested claim

**Short:** a claim backed by a test against the real subject.

A claim whose test runs against stand-ins in the ordinary test suite and against the real subject on demand.

Technical: evidence `verified.test`, with `control`, an optional `faithful` and `fails_if`.

### trusted base

**Short:** the code nmax relies on to judge claims, checked by plain tests rather than claims.

A judge can't vouch for itself: if the tools nmax runs claims with were broken, nmax's own claims about them could be wrong without anyone noticing, so facts about those tools stay ordinary tests.

Technical: plain tests with a [claim header](#claim-header), listed in [product.md](product.md), section 7 (libtest, the Lean kernel, the HTTP client, the HTML parser and others); the subjects the quote check fetches from are not in it.

### trusted publisher

**Short:** a registry's permission for nmax's release workflow to publish.

A setting on a package registry that lets one GitHub workflow publish a package with a short-lived login instead of a stored password.

Technical: an OIDC trust configured per package with the values in [docs/releasing.md](releasing.md#release-workflow-values).

### unclaimed reliance

**Short:** a fact the code relies on that no claim states.

Something our code, a stand-in or a setup assumes about an outside system without any claim saying so, so nothing checks it.

### unreachable stand-in

**Short:** the subject refusing everything; one per subject.

A stand-in that behaves like a connection that never works, used to show a claim's test doesn't pass when the subject can't be reached.

Technical: the `unreachable` of `interface!` or `subject(…)`; a claim with `control = none` runs against it in the fast tier, where it must end in an assertion failure or an error.

### vendor

**Short:** the former name of a [subject](#subject).

Older text and the old checker say vendor where nmax now says subject; a vendor test is now a [real-tier test](#real-tier-test), and the vendor tier the [real tier](#real-tier).

### verdict

**Short:** green or red, per claim and tier.

Green means every required run gave the needed outcome; red names each run that didn't. The two tiers are judged separately.

### version note

**Short:** the real tier's line comparing the subject's version with the claim's.

A line the run against the real system prints, saying which version of the outside system it found and which versions the claim holds for.

Technical: `nmax: <claim>: version: <about> is 2.1.340; the claim says >=2.1.339`, or `version not checked` when the subject has no [version probe](#version-probe); a version outside the range makes the claim red.

### version probe

**Short:** a subject's own answer to "which version are you?"

A function on a subject that asks the real system its version, so nmax can tell when the system has moved past the versions a claim was checked for.

Technical: `version_probe` (`versionProbe` in TypeScript) on the subject, called once per real-tier run on the real value.

### world

**Short:** what a claim's test runs against besides the plain real subject: a stand-in or a perturbation.

One of the alternatives a claim's test is tried in: a stand-in, or the real subject set up differently.

### wrapper

**Short:** one language's layer over the core, in that language's test style.

The part a developer uses directly, written to feel normal in their language's tests.

Technical: Rust (`crates/nmax`), TypeScript (`bindings/node/ts`), Python (`bindings/python`) and Ruby (`bindings/ruby`), each over the same [core](#core).

### write/spawn lock

**Short:** the test lock that keeps writing a program apart from starting one.

Tests that make a small program and then run it take turns, so one test starting a program can't keep another test's half-written program busy.

Technical: the mutex in `tests/common` held while `write_exec` has a file open for writing and while `spawn` (and `output_within`) forks, until the child's exec; without it a child forked mid-write keeps the write descriptor and running the file fails with ETXTBSY ("Text file busy") on Linux.

### wrong world

**Short:** a version of the subject in which the claim, or one clause, is false.

The world a claim's test runs in to show it fails when the claim is wrong.

Technical: an entry of `fails_if`, a stand-in or a perturbation; a run in clause K's world counts only if K's assertion fails and every other clause, except those that need K, passes.

### wrong-world stand-in

**Short:** a stand-in that answers as the subject would if the claim were false.

It exists only for nmax: the claim's test must fail on it, proving the test can tell the claim from its opposite.

Technical: listed in `fails_if`; the run must end in the test's own assertion failure, and a pass or an error is red.
