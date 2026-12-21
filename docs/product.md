# nmax: what it does, precisely

*Nullius in verba*: take nobody's word for it.

This document says exactly what nmax checks: what you declare, how each claim is run and judged, the messages it
prints, and what a green result means. For a first look, read the [README](../README.md). For one language, read its
guide: [Rust](rust.md), [TypeScript](typescript.md), [Python](python.md), [Ruby](ruby.md). Terms are defined in the
[glossary](glossary.md).

---

## 1. The idea

A test that runs against a stand-in for a hosted service you can't run yourself (a payments API, a public data feed)
checks your code only against your belief about that service. If the belief is wrong, every test built on it still
passes, and the bug ships.

nmax makes each belief a **claim**, declared in your test code. A claim's evidence is one of three kinds:

- **Tested claim** (`verified.test`): a test that runs against the real system.
- **Source claim** (`unverified.source`): exact quotes from the system's own docs or pinned code. nmax fetches them
  and checks they are there.
- **Assumption**: a belief with neither. It is reported and counted, never green.

A tested claim's test runs more than once:

- On a **faithful stand-in**, it must pass.
- On a **wrong-world stand-in** (the system behaving the way the claim says it doesn't), it must fail on its own
  assertion.
- On the **unreachable stand-in** (the system refusing everything), it must not pass, unless the claim names a
  control.
- On the **real system**, it must pass.

So a test that can't fail turns red, and so does a test that passes only because its setup is broken, and so does a
stand-in that disagrees with the claim. The rules are modelled and proved in Lean 4 (§9); the Rust core is checked
against fixtures generated from that model.

---

## 2. What you declare

### Subjects

A **subject** is a system your code relies on but doesn't define: a third-party API or CLI, the OS, a library, or
another repository of yours. Code in the same repository is not a subject.

nmax accepts any subject, but claims are for a [hosted subject](glossary.md#hosted-subject), one you can only reach as
someone else's hosted service. What you can run yourself (a library, a local program, your own other repository,
Docker on localhost) gets ordinary tests, and build and CI infrastructure counts as "works in CI":
[when-to-use-nmax.md](when-to-use-nmax.md).

You declare a subject once per interface (Rust: `nmax::interface!`; TypeScript, Python, Ruby: `subject`):

- `about`: a non-empty string naming the subject. nmax only compares it for equality. By convention (not checked):
  `system:part` for a [hosted subject](glossary.md#hosted-subject), such as a payment API (`stripe:payments`), an
  object store (`s3:objects`), a weather API (`openweather:forecast`) or the GitHub raw-file host nmax's own claims
  reach (`github:raw`, §7); `ecosystem:name` for a package.
- `real`: makes the real value. It runs only in the real tier.
- `unreachable`: makes the unreachable stand-in. It refuses, errors or returns nothing.
- `version_probe` (optional): answers the real value's version (§3).
- `block_on` (Rust only, optional): runs async claim bodies (§3).

### The objects

```
subject                          an outside system the code relies on, named by `about`
|-- claim                        a checked fact about this subject
|   |-- id
|   |-- statement | clauses      one implicit clause, or named clauses
|   |-- scope                    where the test's setup differs from real use
|   |-- version                  which versions of the subject it is about
|   |-- depends_on               -> assumptions it rests on; never evidence
|   |-- needs                    clause -> clauses it needs
|   `-- evidence, one of:
|       |-- verified.test        backed by running the test
|       |   |-- control          -> another tested claim on this subject, or none
|       |   |-- faithful         -> stand-ins the test must pass on (optional)
|       |   `-- fails_if         -> stand-ins or perturbations, at least one per clause
|       `-- unverified.source    backed by the subject's own words
|           `-- sources          1..N (url, quote)
|-- assumption                   an unchecked fact: id, statement, context
|-- stand-in                     takes this subject's place in a test
|   `-- depends_on               -> assumptions its behaviour rests on
|-- perturbation                 the real subject set up differently; real tier only
`-- unreachable stand-in         this subject refusing everything; one per interface
```

There are no other object types.

### A tested claim's fields

- `id`: the test's name. Rust: the module path without the crate. TypeScript and Ruby: the name given. Python:
  `<module>::<name>`.
- `statement`, or `clauses`. A `statement` is one implicit clause. `clauses` are named clauses (`KNOWN`, `IMPOSSIBLE`),
  each in words and each with its own wrong worlds. Give exactly one of the two. nmax never reads the words.
- `scope` (required, non-empty): in words, where the test's setup differs from real use, or that it doesn't. It is
  your word; nmax prints it but never reads it.
- `version` (required): which versions of the subject the claim is about. Syntax below.
- `depends_on` (optional): assumptions the claim rests on. Each entry must be an assumption. It is printed as
  "depends on assumption X: statement", never as evidence, and changes no verdict.
- `control` (required): another tested claim on the same subject, or `none`. See "The control" in §3.
- `faithful` (optional): stand-ins the test must pass on. Name a stand-in here whenever it takes the subject's place
  in other tests. With a control, only stand-ins the control also names.
- `fails_if` (required): the wrong worlds, at least one per clause. Each is a stand-in or a perturbation. With
  `statement` it is a flat list; with `clauses` it is keyed by clause (`fails_if = [K: [g], J: [h]]`).
- `needs` (optional, only with `clauses`): `needs = [J: [K]]` says clause J reads what clause K asserts, so J is
  exempt from isolation in K's wrong worlds (§3). Direct only, never a cycle.

### Stand-ins and perturbations

A **stand-in** takes the subject's place in a test. Its role comes from the claims that name it: faithful or
wrong-world, never both for one claim. It shares the `about` of every claim that names it. Each fast run gets a fresh
value from its factory. A stand-in may declare `depends_on` assumptions; they are printed under every run on it.

A **perturbation** is the real subject set up differently: started with another flag, an empty data directory, a
throwaway config. Its factory takes the real value and returns a new value, behind the same injection point. A claim
lists it in `fails_if` beside its stand-ins. It runs only in the real tier. It can't declare `depends_on`.

The **unreachable stand-in** is never named in `faithful` or `fails_if`.

Stand-ins are values: an object the test calls. Stand-ins don't take arguments yet.

### Versions

`version` is one of:

- a range: `version = ">=1.2, <2"`;
- `any`, for a subject with no version, such as a live web service;
- `exact("…", …)`, for opaque values: digests, SHAs, dated API versions, kernel builds.

A version is dot-separated digit parts (leading zeros allowed) after an optional lowercase `v`. A range is
comparisons (`>=`, `>`, `<`, `<=`, `=`) joined by `,`, read as prefix blocks, as Cargo reads them: `=1.2` is every
`1.2.*`, and `<=1.4` includes `1.4.*`.

Refused at declaration: an empty range or comparison, a bare version, spaces other than after `,` or an operator,
`~`, `^`, `*`, `||`, pre-release and build suffixes, mixed parts, a range no version meets, and `exact` on a value
that parses as a version.

A version is checked only in the real tier, and only when the subject has a version probe (§3). Otherwise it is a
record, and the real tier notes "version not checked" for any claim whose version isn't `any`. A source claim's
version is always a record.

### Triage

For each fact about a subject that your code, a stand-in or a setup relies on and that is worth a claim
([when-to-use-nmax.md](when-to-use-nmax.md)), in this order:

1. write a test, making a tested claim;
2. else find the subject's own words, making a source claim (§4);
3. else record an assumption (§4a).

### Strict mode and own-code stand-ins

Built in Python (on `responses`) and Ruby (on webmock). Rust and TypeScript have no hooked mocking library, so they
have no strict mode.

Strict mode is always on, with no opt-out. A stub installed through the hooked library raises a strict-mode error,
unless a stand-in's factory, an own-code stand-in's factory or the subject's `unreachable` factory installs it while
that factory runs. The message:

```text
nmax: strict mode refused a <library> stub registered at <file:line>, outside a stand-in's factory: install it in a stand-in's factory (…)
```

An **own-code stand-in** is a declared stand-in for your own code: no subject, no claims, no runs. It is the only
other way past strict mode. Each language's details are in §8 and its guide.

### The validation rules

Each claim's test checks its **neighbourhood**: the claim, its control, the stand-ins and perturbations either names,
and the unreachable stand-ins. A broken rule makes the claim red, with `the claim's declarations break a rule:` and
one line per rule, `<code>: <message>`. When there are duplicate IDs, only those are reported.

| Rule | Code | What must hold |
|---|---|---|
| 1a | `dup_claim` | claim IDs are unique |
| 1b | `dup_world` | stand-in and perturbation IDs are unique (one ID space) |
| 1c | `dup_unreachable` | one unreachable stand-in per `about` |
| 2 | `bad_control` | a control is another tested claim |
| 3 | `control_has_control` | a control has no control of its own |
| 4b | `missing_stand_in` | every `fails_if` entry is a stand-in |
| 6 | `missing_faithful` | every `faithful` entry is a stand-in |
| 7a, 7b | `about_via_faithful`, `about_via_fails_if` | stand-ins share the claim's `about` |
| 8 | `both_roles` | no stand-in is in both `faithful` and `fails_if` of one claim |
| 9 | `control_not_faithful` | with a control, every faithful stand-in is one the control names too |
| 10 | `no_unreachable` | every `about` with a tested claim has an unreachable stand-in |
| 11 | `control_about` | a control has the claim's `about` |
| 12 | `no_clauses` | every claim, tested or source, has a clause |
| 13 | `undeclared_clause` | every clause named in `fails_if`, a perturbation's entry or `needs` is declared |
| 14 | `clause_no_wrong_world` | every clause of a tested claim has a wrong world |
| 15 | `dup_clause` | no clause is declared twice |
| 16 | `needs_cycle` | no clause needs itself, directly or through others |
| 17 | `shared_wrong_world` | no wrong world is listed under two clauses of one claim |
| 18 | `missing_perturbation` | every perturbation entry is a perturbation |
| 19 | `about_via_perturb` | perturbations share the claim's `about` |

Numbers 4a and 5 are unused. For a one-clause claim, rule 14 reads
`clause_no_wrong_world: claim c lists no wrong world in fails_if`.

In Rust most of these can't be broken at all: references are paths the compiler resolves, so a wrong reference fails
to compile (§5). TypeScript, Python and Ruby refuse a wrong reference or shape when the declaration runs.

---

## 3. Runs and tiers

### The runs

Every tested claim gets each run below that applies to it.

| Run | Tier | Runs against | Must | Catches |
|---|---|---|---|---|
| Faithful, per `faithful` stand-in | fast | the stand-in | pass | a broken stand-in setup; a stand-in that disagrees with the claim |
| Wrong-world, per `fails_if` stand-in | fast | the stand-in | fail on its assertion; a pass or an error is red | a test that can't fail |
| Unreachable, only with `control = none` | fast | the unreachable stand-in | fail or error; a pass is red | a test that a broken setup can pass |
| Control, only with a control | real | the real value, first, in the same process | pass; if not, the real run is skipped and the claim is red | a broken real setup giving a refusal-shaped pass |
| Real | real | the real value | pass | the claim is false today |
| Perturbation, per perturbation | real | the factory's value, made from the real value | fail its clause's assertion | a test that can't fail on the real subject |
| In-process, per `fails_if` stand-in, only with no faithful stand-in | real | the stand-in, in the claim's process, while the real value is alive | fail on its assertion | a test whose outcome ignores the subject in the claim's process |

The real tier runs, in order: the version probe, the control, the real run, each perturbation once, then the
in-process runs. The control and the real run share one `real()` value.

A run that didn't happen is red: a factory that fails, `real()` failing, a run that was skipped. So filtering or
deselecting a run can't turn a claim green. One test per claim per tier judges the whole table.

### Clauses and the record

One run of the test gives an outcome per clause: passed, failed or **not reached**.

- Rust: `nmax::clause(K, || …)` records clause K. `nmax::asserting(|| …)` records the implicit clause of a
  `statement` claim. TypeScript: `t.clause("K", fn)` and `t.asserting(fn)` on the run handle `t`. Python:
  `with t.clause("K")` and `with t.asserting()`. Ruby: `t.clause(:K) { … }` and `t.asserting { … }`.
- A failed clause stays failed, and the run goes on. `clause` tells the body whether K passed (Rust: `None` when it
  failed; TypeScript `.passed`; Python `.passed` after the block; Ruby `.passed?`).
- `asserting` ends the run when it fails.
- A body must reach every clause on every run. A clause no assertion reached is `not reached`, which is red wherever
  a pass is needed. A body that never calls `asserting` is red on every run.
- The run **errors** (every clause an error) on an error outside an assertion. In Rust it also errors, in a claim with
  clauses, on an unnamed `asserting`, a `clause` inside a `clause`, another claim's clause, or an assertion panic
  passed on from a spawned thread.

The faithful, wrong-world, real and in-process rows are per clause. The unreachable and control rows are **whole
runs**: a pass when every clause passes; an error when there are no clauses or one errored; otherwise an assertion
failure.

### Isolation

A wrong world listed under clause K counts only when K's assertion fails and every other clause J passes, unless J
`needs` K. So a careless wrong world that breaks every clause is red. This holds in the fast run, in each
perturbation's run and in each in-process run. The reason names both clauses:

```text
wrong-world stand-in g (for clause k), clause j: needs a pass, got an assertion failure
```

The dependent pattern, in Rust: `let Some(v) = nmax::clause(A, || r.unwrap()) else { return };` leaves later clauses
not reached in A's worlds. That is green only for clauses that declare `needs = [B: [A]]`.

### Assertion failure or error

The difference matters: a wrong world must end in an assertion failure; an error there is red.

- Rust: both panic. A panic inside `asserting` or `clause` is an assertion failure; any other panic is an error.
- TypeScript: inside `t.clause` or `t.asserting`, only a thrown object whose `name` is `"AssertionError"` (vitest's
  `expect`, `node:assert`) is an assertion failure. Anything else errors the run, naming the clause. `fn` must be sync.
- Python: an `AssertionError` (plain or rewritten `assert`, `unittest`'s `assert*`, `pytest.approx`) or a
  `pytest.fail.Exception` that isn't a `pytest.xfail.Exception`. Anything else errors the run.
- Ruby: an `RSpec::Expectations::ExpectationNotMetError` or a `Minitest::Assertion` that isn't a `Minitest::Skip`.
  A `StandardError`, `ScriptError` or `SystemStackError` errors the run. Anything else propagates and fails the
  example.

Keep the call to the subject (the [probe](glossary.md#probe)) outside `asserting` and `clause`. A probe that crashes inside one counts
as an assertion failure, which can turn a wrong-world run green. The dependent pattern's `r.unwrap()` inside
`clause(K, …)` is fine only because "r is `Some`" is K's own assertion.

### The control

A claim that passes on an absence-shaped answer ("no results", "access denied") could pass because the setup is
broken. Such a claim names a **control**: another tested claim on the same subject, whose own control is `none`, that
tries the allowed case.

- The control runs first, in the real tier, on the same real value, in the same process, once per claim naming it.
  A control named by N claims calls the subject N times.
- If the control's run fails, the claim's real run is skipped and the claim is red. Its in-process runs still run.
- A claim's verdict reads only the control's run in the claim's process, not the control's own verdict. A faithful
  stand-in that refuses the control's input turns the control red, not the claims relying on it.

`control = none` says no broken setup can pass this test. nmax checks it by running the test against the unreachable
stand-in: it must not pass.

### Without a faithful stand-in

`faithful` may be left out. The fast tier then has only the wrong-world and unreachable runs, so nothing shows that
the test can pass in the stand-in setup.

The real tier then runs each `fails_if` stand-in again, in the claim's process, after the real run and while the real
value is alive. This shows the test depends on the subject in that process. It doesn't show the real setup is
healthy: breakage built into the real value (missing credentials) hits the real run and not the stand-in.

Stand-in factories now run in the real-tier process too, beside other claims' real runs. A factory that changes
process-wide state (an environment variable, a base-URL override, a static client config) can turn another claim's
real run green. Stand-ins must leave process-wide state alone. If `real()` holds a lock that a factory or the body also
takes, the real-tier test hangs; there is no timeout.

### Perturbations

Rust: `#[nmax::perturbation(IFACE)] fn name(real: &T) -> Result<T, Box<dyn Error>>`. TypeScript:
`perturbation(GEO, "name", (real) => …)`. Python: `@nmax.perturbation(GEO)` on `def name(real)`. Ruby:
`Nmax.perturbation(GEO, :name) { |real| … }`. Factories are sync.

Each perturbation run calls the factory on the real value, runs the body on the result, drops or closes that value,
then judges with isolation. A factory that fails, or a value whose cleanup fails, leaves no row, which is red.
`real()` failing skips them all. Each perturbed value is dropped before the next factory call.

The fast tier never runs a perturbation. For a clause whose only wrong world is a perturbation it prints, and is not
red:

```text
nmax: <claim>: clause K: wrong world only in the real tier
```

(without the clause for a one-clause claim).

nmax doesn't check these rules; you must:

- A perturbation changes only what sits behind the injection point, never the test's setup.
- It is deterministic.
- It touches no state other claims share, not even for a moment. The factory reads the real value and never mutates
  it, keeps nothing of it, and neither it nor its value's cleanup changes what the real value shares. That includes an
  exclusive resource the real value holds (a fixed port, a lock, one VM) and the subject's own state, cache and log
  directories: point every directory the subject writes at the perturbation's own scratch.
- Each part of an assertion needs a real-tier world that only it catches. Otherwise the real tier shows a weaker check
  than the body makes.

### The version probe

Rust: `nmax::interface! { …, version_probe = path }`, a `fn(&T) -> Result<String, Box<dyn Error>>`. TypeScript:
`subject({ …, versionProbe })`, `(real: T) => string | Promise<string>`. Python: `version_probe=f`. Ruby:
`version_probe: f`.

The real tier calls it once, on the value `real()` made, before the control. Never in the fast tier, never on a
stand-in's or a perturbation's value, and not at all when `real()` failed. The answer is used exactly as returned: a
range parses it (no trimming, no pre-release), `exact` compares it byte for byte, `any` takes anything. So the probe
strips a trailing newline or a pre-release suffix, or the claim uses `exact`.

The claim is red when the answer is outside the range, equal to no `exact` value, not a version, or the probe fails.
Every run still runs, and the check changes no run's outcome. Before the block of runs, the real tier prints a
**version note**:

```text
nmax: <claim>: version: git:cli is 2.56.1; the claim says >=2.56.1
```

or the red check's reason, or `version not checked: <about> has no version probe; …` for a claim whose version isn't
`any`. A red claim's header shows what the probe answered (`version: =2.56.0 (git:cli is 2.56.1)`), and
its reasons start with the check:

```text
the version check failed:
  git:cli is 2.56.1, the claim says =2.56.0: read the changelog, then update the claim's version
the claim's evidence doesn't hold:
  …
```

Prefer `>=` to `=` for a subject that updates itself, so an update stays green while the evidence holds.

### What a run prints

- Each run's name before it starts (`nmax: <claim>: <run>`), so a hang shows where it is.
- On red: the statement, with its scope, version and each dependency under it; then each reason. For example:

  ```text
  a known address returns OK, with a range and a dependency
    scope: the toy geocoder in this process: no network, no quota
    version: >= 1.2, <2
    depends on assumption geo::answers_are_stateless: the toy geocoder answers each address the same way every time
  the claim's evidence doesn't hold:
    wrong-world stand-in geo::always_zero_geo: needs an assertion failure, got a pass
  ```

  Other reasons read `the real system: needs a pass, didn't run (real() failed: no credentials)`,
  `unreachable stand-in of geo: needs an assertion failure or an error, got a pass at src/x.rs:3:5`,
  `faithful stand-in ok: needs a pass, got an error (panicked: boom) at src/x.rs:4:5`, or
  `factory failed: <cause>`. A run that didn't happen gives one reason, not one per clause.
- The **block of runs**: each run's outcome, place, cause, and the `depends on assumption …` lines of the stand-in it
  ran on. For a claim with more than one clause, each run lists every clause: `clause K: passed`,
  `clause K: failed at <file:line:column>` with its cause, or `not reached`. A red claim's block is in its failure;
  a green real tier prints it too.
- The **site note**, never red. After a tier's runs, for each clause with a wrong-world run in that tier, each
  assertion site the clause reached in a passing run that no wrong world of the tier failed:

  ```text
  nmax: <claim>: clause K: the assertion at <file:line> failed in no wrong world of this tier
  ```

  It sees sites only (`file:line`), not parts of a check inside one closure.

Notes and run names go to stderr. A test runner shows them beside a failing test; for a passing one, see each
language's limits in §8 (Rust: only under `-- --nocapture`).

### Async bodies (Rust)

A claim's test may be an `async fn(&T)`. It runs through the interface's `block_on`, your own function
(`interface! { …, block_on = path }`); an async claim on an interface without one fails to compile. nmax depends on no
async crate.

The record is **poll-scoped**: it belongs to the body's own future, only while that future is polled. A task the
runtime polls between those polls (`tokio::spawn`, `spawn_blocking`, a task an earlier run left behind) finds no
record: its `clause` panics in the task and the clause stays not reached. Await the result and assert in the body.

TypeScript needs no `block_on`: it awaits async `real()`, factories and bodies.

### Run handles and cleanup, per language

**TypeScript.** The body is `(value, t) => void | Promise<void>`, with a fresh run handle `t` per run.

- A failed `t.clause` returns `{ passed: false }` and the run goes on. `t.asserting`'s failure is recorded and
  rethrown.
- The record is sealed when the body settles. A later `t.clause` or `t.asserting` throws
  `nmax: clause K asserted after its run ended` and records nothing; vitest reports it as an unhandled error.
- After each run the runner awaits the value's `Symbol.asyncDispose` or calls its `Symbol.dispose`. A dispose or
  factory that throws leaves no row.
- The generated `<name> > nmax_fast` test runs with `retry: 0` and checks its abort `signal` before each run and after
  each step, so no run starts after a timeout.
- Red, it throws `NmaxRed` with the header, the reasons and the block of runs.

**Python.** A factory may be a generator: its code after `yield` is the value's teardown. A teardown that raises
spoils the run. A handle used after the body returned raises `nmax.RunError` and records nothing.

**Ruby.** A run's value ends with `close`, if it has one. A `close` that raises leaves no row.

### The tiers

The tiers are judged separately; nothing combines them. nmax records no run history and writes nothing to disk.

**Fast tier**: the faithful, wrong-world and unreachable runs. No network. It runs in your normal test suite:

| Language | Generated test |
|---|---|
| Rust | `<claim>::nmax_fast`, run by `cargo test` |
| TypeScript | `<name> > nmax_fast`, run by vitest |
| Python | `<file>::<name>::nmax_fast`, run by pytest |
| Ruby | `<name> nmax_fast`, run by rspec |

A source claim's `nmax_fast` checks the URL rules and the own-repo rule, without the network.

**Real tier**: the control, the real run, the perturbations, the in-process runs, and source claims' quote checks.
It is opt-in:

| Language | Generated test | Turned on by |
|---|---|---|
| Rust | `<claim>::nmax_real` | the consuming crate's own `real` feature (`[features] real = []`) |
| TypeScript | `<name> > nmax_real` | `NMAX_REAL=1` in a vitest project's `test.env` |
| Python | `<file>::<name>::nmax_real` | `NMAX_REAL=1` at collection |
| Ruby | `<name> nmax_real` | `NMAX_REAL=1` at the first declaration |

**Real-tier tests never skip.** A test that can't reach the subject fails and names the cause
(`real() failed: no credentials`). A build without the real tier has no real-tier tests at all; that is the tier not
being asked for, not a skip. A claim whose real tier is never run is judged on its fast tier only.

The `nmax_` test-name prefix is reserved for nmax.

---

## 4. Source claims

For behaviour you can't practically test (quota exhaustion, say), the evidence is the subject's own words.

- `sources` is a list of (url, quote) pairs, at least one, from one page or several. The claim is green only if every
  quote is found. A red names each failing pair with its own reason. Each URL is fetched once per process.
- The quote check runs in the real tier. A fetch failure is its own red, never "quote missing": a non-200 status (429,
  an outage), a cross-origin redirect, a wrong content type, encoding or size. A login or challenge page served with
  200 reads as "quote missing"; if a redirect led there, the reason names the final URL.
- No minimum length. A quote must be non-empty. What guards against a match by accident is "exactly once": a short
  quote that appears twice is red as ambiguous, so quote more of the surrounding text.

**How text is matched**, an approximation of a browser's find:

- Static HTML only, no headless browser. `script`, `style`, `template`, `noscript`, `head`, `iframe`, `noembed`,
  `noframes`, a body `title`, SVG's `desc` and `[hidden]` elements are dropped. Inline tags join words; block
  elements separate them.
- Zero-width characters and soft hyphens removed, then NFC; non-breaking space becomes a space; whitespace collapsed.
- Exact and case-sensitive, and found exactly once, also when case is ignored.
- `text/plain` is matched without entity decoding.
- Where it differs from a browser: text hidden by CSS counts; `hidden=until-found` text doesn't; `select` options
  count; case is ignored by simple lowercase mapping, not full case folding.

**Fetching:** `https` only; status 200; no content encoding; UTF-8 (the header's charset, else the first `<meta>`
declaring one); `text/html` or `text/plain`; at most 10 MiB; 30 s per read and 60 s for the whole fetch; a pinned
`Accept-Language`. A same-origin redirect is followed (at most 5) and named in every failure.

**Code URLs:** subject code is quoted only through a code-host URL pinned to a full 40-hex commit SHA. nmax parses no
lockfile and reads no installed package. GitHub blob URLs are rewritten to raw and checked there. GitHub is the only
host recognised; gitlab.com, codeberg.org and bitbucket.org file URLs still need a SHA; self-hosted hosts can't be
recognised. `.` and `..` path segments are refused.

**Not your own repository.** A source URL into the claim's own repository is refused: evidence you wrote yourself is
circular.

- The own repository is the `origin` remote (fetch and push URLs) of the git repository holding the declaring crate
  (Rust) or file (TypeScript, Python, Ruby), as `git remote get-url` gives it. So `insteadOf`, `pushurl` and linked
  worktrees count.
- A URL matches on host and path prefix, ignoring case and a trailing `.git`. `raw.githubusercontent.com/<owner>/<repo>`
  matches a `github.com` repository, `ssh.github.com` is `github.com`, and `www.` is ignored.
- Refused in the fast tier, before any fetch in the real tier, and after a redirect into it.
- Other remotes (an `upstream` pointing at the subject) and your other repositories are not "own".
- Nothing is refused when git isn't installed, the code is in no repository, or there is no `origin`. Any other git
  failure is red in both tiers: `can't tell this claim's own repo…`, with git's first stderr line unless it could hold
  a URL. The message names host and path, never the remote URL, which can hold a token.
- git runs with your config, in English (`LC_ALL=C`), and without the variables git exports to hooks, so a gate run
  from a hook asks about the right directory.

**Output:** one block per claim, after every source is checked: the statement with its scope, version and
dependencies; then each URL (as written, as fetched, as redirected), its exact quote and its result, so you can check
it with a browser's find. For GitHub code, the blob URL carries the matched lines as a `#L<a>-L<b>` anchor.

**Declaring one:**

- Rust: `nmax::source!(name, about = "…", statement = "…", scope = "…", version = …, [depends_on = […],]
  sources = [(url = "…", quote = "…"), …])`. Needs nmax's `source` feature, which brings in the HTTP client, TLS and
  the HTML parser; without it nmax depends on none of them. An empty list, a duplicate pair, an unpinned code URL, an
  `http` URL, an empty quote, statement or scope, a refused version, and a missing, repeated or unknown key fail to
  compile.
- TypeScript: `source("name", { about, statement, scope, version, dependsOn?, sources: [{ url, quote }, …],
  timeout? })`. The same rules, refused when the declaration runs. `timeout` is the generated tests' vitest timeout in
  milliseconds; vitest's 5 s default can be shorter than the fetches.
- Python and Ruby: `nmax.source(…)` and `Nmax.source(…)`, with the same fields.

Every language fetches through the same Rust code, so the HTTP client, TLS, HTML text and fetch-once cache are the
same. A source claim's `version` records which versions the quoted pages describe (`exact("<sha>")` for code at a
commit); nothing compares it with the pin. Source claims take no `clauses`.

**What a quote proves:** those exact words appear, exactly once, at that URL, when the real tier ran. Not that they
support the claim, not that the subject behaves as documented, not that a pinned commit matches the version you run.
A quote on SHA-pinned code records where a fact came from; it can fail only on a fetch error and never detects drift.

A tested claim whose wrong-world stand-in costs too much to build may become a source claim instead. A faithful
stand-in has no such way out: one that can't pass the claim's test disagrees with the claim, so fix the stand-in,
narrow the claim, or stop using that stand-in.

## 4a. Assumptions

An assumption is a belief no test checks and no source states. It has an `id`, `about`, `statement` and `context`,
all non-empty. The `context` says how the belief was formed: where it was seen (a log, a transcript, a manual run),
with the date and version where known. It has no evidence and no links, is never a test, never green, and never
counts as evidence. Declare it in test code next to what relies on it.

Only facts that some code, stand-in or setup relies on are triaged. Claims, source claims and stand-ins may name the
assumptions they depend on with `depends_on`; the assumption still shows on its own and counts once.

**The report.** Each assumption generates one test that is reported, never passed:

- Rust: `nmax::assumption!(name, about = "…", statement = "…", context = "…")` generates an ignored test,
  `<name>::nmax_assumption`, whose reason is the report:

  ```
  test geo::quota_error::nmax_assumption ... ignored, nmax: assumption (a report, not a check)
    about:     cargo:googlemaps
    statement: quota exhaustion returns OVER_QUERY_LIMIT
    context:   seen in the toy's logs, toy API v3
  ```

  A custom harness (`harness = false`) prints `ASSUMPTION.report()` itself and, under `--list`,
  `ASSUMPTION.list_line()`.
- TypeScript: `assumption("name", { about, statement, context })` registers `<name> > nmax_assumption`, which writes
  the report to stderr and is skipped with the report as the note.
- Python: `nmax.assumption(…)`; the `nmax_assumption` item is skipped with the report as its reason, also printed in
  the summary section `nmax`.
- Ruby: `Nmax.assumption(…)`; the `nmax_assumption` example ends pending with the report under "Pending:".

**The ratchet.** A count file, `nmax-assumptions`, holds one number and nothing else (missing: 0). The ratchet counts
the assumptions the test runner lists and fails unless the count equals the number, naming both ("1 assumption",
"N assumptions"). It also fails if the listing fails (its last 20 lines shown), lists no test at all, or the file isn't
one number. Adding an assumption raises the number in the same change; removing one lowers it.

| Language | Command | Counts | Default count file |
|---|---|---|---|
| Rust | `nmax ratchet [--file F] [cargo test args…]` | `::nmax_assumption: test` lines of `cargo test --workspace -- --list --format terse` | the workspace root |
| TypeScript | `nmax-ratchet [--file F] [--] [vitest list args]` | names ending ` > nmax_assumption` from `vitest list` | beside the nearest `package.json` |
| Python | `nmax-ratchet [--file F] [--] [pytest args]` | IDs ending `::nmax_assumption` from `pytest --collect-only` | at the nearest `pyproject.toml` |
| Ruby | `nmax-ratchet [--file F] [-- rspec args]` | examples tagged as assumptions in `rspec --dry-run` | beside the `Gemfile` |

Rust's `nmax` binary is installed per repository at the revision `Cargo.lock` pins; [rust.md](rust.md) has the
recipe. A repository with assumptions in more than one language gives each ratchet its own `--file`. Each ratchet
misses what its runner doesn't list: in Rust, examples, features not passed, cfg-gated modules (and a file compiled
into two test binaries counts twice); elsewhere, files the arguments or the project config leave out.

**Converting an old `observed` entry** from `vendor-claims.toml` (every known repository has done so): write the test if you can, else find a source, else
declare an assumption whose context points at the committed evidence (a log excerpt, a transcript) and its date. See
[migrating-from-vendor-claims.md](migrating-from-vendor-claims.md).

---

## 5. Example

Rust, from `crates/nmax/tests/claims.rs`, abridged. The same example in TypeScript, Python and Ruby follows it.

```rust
pub enum Kind { Faithful, FaithfulCached, AlwaysOk, AlwaysZero, Denied, Down }

pub struct Geo { kind: Kind }

impl Geo {
    fn geocode(&self, address: &str) -> &'static str {
        match self.kind {
            Kind::Faithful | Kind::FaithfulCached if address == "nowhere" => "ZERO_RESULTS",
            Kind::Faithful | Kind::FaithfulCached => "OK",
            Kind::AlwaysOk => "OK",
            Kind::AlwaysZero => "ZERO_RESULTS",
            Kind::Denied => "REQUEST_DENIED",
            Kind::Down => panic!("connection refused"),
        }
    }
}

nmax::interface! {
    GEO: Geo,
    about = "toy:geocoder",
    real = || Ok(Geo { kind: Kind::Faithful }),
    unreachable = || Geo { kind: Kind::Down },
}

mod geo {
    use super::{Geo, Kind};
    use nmax::{asserting, claim, clause, stand_in};

    #[stand_in(super::GEO)]
    fn faithful_geo() -> Geo { Geo { kind: Kind::Faithful } }
    // cached_geo, always_ok_geo, always_zero_geo, denied_geo: same shape

    #[claim(super::GEO,
        statement = "a known address returns OK",
        scope = "a toy subject in this test process: no real subject",
        version = any,
        control = none,
        faithful = [faithful_geo, cached_geo],
        fails_if = [always_zero_geo, denied_geo])]
    fn known_address(g: &Geo) {
        let status = g.geocode("1600 Amphitheatre Parkway");
        asserting(|| assert_eq!(status, "OK"));
    }

    #[claim(super::GEO,
        statement = "an impossible address returns ZERO_RESULTS",
        scope = "a toy subject in this test process: no real subject",
        version = any,
        control = known_address,
        faithful = [faithful_geo, cached_geo],
        fails_if = [always_ok_geo, denied_geo])]
    fn impossible_address(g: &Geo) {
        let status = g.geocode("nowhere");
        asserting(|| assert_eq!(status, "ZERO_RESULTS"));
    }

    /// Two clauses; the second needs the first, and a helper asserts it
    /// through the claim's module.
    #[claim(super::GEO,
        clauses = [
            KNOWN = "a known address returns OK",
            IMPOSSIBLE = "an impossible address returns ZERO_RESULTS",
        ],
        scope = "a toy subject in this test process: no real subject",
        version = any,
        needs = [IMPOSSIBLE: [KNOWN]],
        control = none,
        faithful = [faithful_geo, cached_geo],
        fails_if = [KNOWN: [always_zero_geo], IMPOSSIBLE: [always_ok_geo]])]
    fn both_addresses(g: &Geo) {
        let status = g.geocode("1600 Amphitheatre Parkway");
        let Some(()) = clause(KNOWN, || assert_eq!(status, "OK")) else {
            return;
        };
        impossible_clause(g);
    }

    fn impossible_clause(g: &Geo) {
        let status = g.geocode("nowhere");
        clause(both_addresses::IMPOSSIBLE, || {
            assert_eq!(status, "ZERO_RESULTS")
        });
    }

    /// The real geocoder set up to answer every address OK; it reads the
    /// real value and builds another.
    #[nmax::perturbation(super::GEO)]
    fn answers_ok(real: &Geo) -> Result<Geo, Box<dyn std::error::Error>> {
        assert_eq!(real.kind, Kind::Faithful);
        Ok(Geo { kind: Kind::AlwaysOk })
    }

    #[claim(super::GEO,
        clauses = [
            KNOWN = "a known address returns OK",
            IMPOSSIBLE = "an impossible address returns ZERO_RESULTS",
        ],
        scope = "a toy subject in this test process: no real subject",
        version = any,
        control = none,
        faithful = [faithful_geo],
        fails_if = [KNOWN: [always_zero_geo], IMPOSSIBLE: [answers_ok]])]
    fn perturbed(g: &Geo) {
        let (known, nowhere) = (g.geocode("1600 Amphitheatre Parkway"), g.geocode("nowhere"));
        clause(KNOWN, || assert_eq!(known, "OK"));
        clause(IMPOSSIBLE, || assert_eq!(nowhere, "ZERO_RESULTS"));
    }

    nmax::assumption!(
        answers_are_stateless,
        about = "toy:geocoder",
        statement = "the toy geocoder answers each address the same way every time",
        context = "a toy belief for the macros' field-by-field test (2026-12-07); nothing real relies on it"
    );

    /// A stand-in that depends on an assumption.
    #[stand_in(super::GEO, depends_on = [answers_are_stateless])]
    fn stateless_geo() -> Geo { Geo { kind: Kind::Faithful } }

    #[claim(super::GEO,
        statement = "a known address returns OK, with a range and a dependency",
        scope = "the toy geocoder in this process: no network, no quota",
        version = ">= 1.2, <2",
        depends_on = [answers_are_stateless],
        control = none,
        faithful = [stateless_geo],
        fails_if = [always_zero_geo])]
    fn ranged(g: &Geo) {
        let status = g.geocode("1600 Amphitheatre Parkway");
        asserting(|| assert_eq!(status, "OK"));
    }
}
```

What this declares and runs:

- `impossible_address` passes on an absence-shaped answer, so it names a control, `known_address`, which tries the
  allowed case on the same value. Its faithful stand-ins are a subset of the control's (rule 9).
- `known_address` has `control = none`, so it also runs against the unreachable stand-in. Its `geocode` panics outside
  `asserting`: an error, which the unreachable run accepts.
- `both_addresses` has two clauses, each with its own wrong world. `always_zero_geo` must fail `KNOWN`; since
  `IMPOSSIBLE` needs `KNOWN`, it may leave `IMPOSSIBLE` not reached (the body returns early). `always_ok_geo` must fail
  `IMPOSSIBLE` while `KNOWN` passes. `denied_geo` breaks both clauses: filed under `KNOWN` it would work, but filed
  under `IMPOSSIBLE` it makes the claim red, because `KNOWN` fails too.
- The macro puts `const KNOWN` and `const IMPOSSIBLE` at the top of the body and in `mod both_addresses`, which the
  helper names. A clause constant shadows any outer constant of the same name, so pick names that don't collide.
  Called directly, outside a run, `clause` panics.
- `perturbed`'s `IMPOSSIBLE` clause has one wrong world, the perturbation `answers_ok`. Its fast tier runs the faithful
  stand-in, `always_zero_geo` and the unreachable stand-in, and prints
  `nmax: geo::perturbed: clause IMPOSSIBLE: wrong world only in the real tier`. Its real tier runs the real value,
  then the body on what `answers_ok` makes from it, where `IMPOSSIBLE` must fail and `KNOWN` pass.
- `ranged` records a range and depends on an assumption; its stand-in `stateless_geo` depends on one too. The
  dependency changes no verdict, and `answers_are_stateless` still shows as an ignored test, counted once by the
  ratchet. Its red text is the example under "What a run prints" in §3.
- Each claim gets `geo::<claim>::nmax_fast` and, with `--features real`, `geo::<claim>::nmax_real`.
- The `real` here is an in-process toy; there is no real subject behind it.

**In TypeScript**: the same example, declared with `@techycorp/nmax`'s vitest entry, is
`bindings/node/ts/tests/integration/product-example.test.ts`, whose tests check what the bullets above say of each
claim. Abridged:

```ts
const GEO = subject<Geo>({ about: "toy:geocoder", real: () => geo("faithful"), unreachable: () => geo("down") });
const faithfulGeo = standIn(GEO, "faithful_geo", () => geo("faithful"));
// cachedGeo, alwaysOkGeo, alwaysZeroGeo, deniedGeo: same shape

const knownAddress = claim(GEO, "known_address", {
  statement: "a known address returns OK",
  scope: "a toy subject in this test process: no real subject",
  version: "any",
  control: "none",
  faithful: [faithfulGeo, cachedGeo],
  failsIf: [alwaysZeroGeo, deniedGeo],
}, (g, t) => {
  const status = g.geocode("1600 Amphitheatre Parkway");
  t.asserting(() => expect(status).toBe("OK"));
});

// A helper that asserts a clause takes the run handle.
const impossibleClause = (g: Geo, t: ClausesRun<"KNOWN" | "IMPOSSIBLE">): void => {
  const status = g.geocode("nowhere");
  t.clause("IMPOSSIBLE", () => expect(status).toBe("ZERO_RESULTS"));
};

claim(GEO, "both_addresses", {
  clauses: { KNOWN: "a known address returns OK", IMPOSSIBLE: "an impossible address returns ZERO_RESULTS" },
  scope: "a toy subject in this test process: no real subject",
  version: "any",
  needs: { IMPOSSIBLE: ["KNOWN"] },
  control: "none",
  faithful: [faithfulGeo, cachedGeo],
  failsIf: { KNOWN: [alwaysZeroGeo], IMPOSSIBLE: [alwaysOkGeo] },
}, (g, t) => {
  const status = g.geocode("1600 Amphitheatre Parkway");
  if (!t.clause("KNOWN", () => expect(status).toBe("OK")).passed) return;
  impossibleClause(g, t);
});

const answersOk = perturbation(GEO, "answers_ok", (real) => {
  if (real.kind !== "faithful") throw new Error(`answers_ok: the real value is ${real.kind}`);
  return geo("alwaysOk");
});
```

IDs are the names given, with no module path (`wrong-world stand-in always_zero_geo`). Each claim registers
`<name> > nmax_fast`, and `<name> > nmax_real` under `NMAX_REAL=1`. A thrown error's cause reads
`threw: <name>: <message>` (Rust: `panicked: <message>`).

**In Python**: the same example, declared with `nmax`'s decorators, is
`bindings/python/tests/integration/test_product_example.py`, whose tests check what the bullets above say of each
claim. Each line below that isn't a comment is one of that file's (a test checks it). Abridged:

```python
GEO = nmax.subject(
    about="toy:geocoder", real=lambda: Geo("faithful"), unreachable=lambda: Geo("down")
)


@nmax.stand_in(GEO)
def faithful_geo() -> Geo:
    return Geo("faithful")
# cached_geo, always_ok_geo, always_zero_geo, denied_geo: same shape


@nmax.claim(
    GEO,
    statement="a known address returns OK",
    scope="a toy subject in this test process: no real subject",
    version="any",
    control=None,
    faithful=[faithful_geo, cached_geo],
    fails_if=[always_zero_geo, denied_geo],
)
def known_address(g: Geo, t: nmax.Run) -> None:
    status = g.geocode("1600 Amphitheatre Parkway")
    with t.asserting():
        assert status == "OK"
# impossible_address: the same shape, "nowhere" and ZERO_RESULTS; BOTH: the two clauses' statements


def both_body(g: Geo, t: nmax.Run) -> None:
    status = g.geocode("1600 Amphitheatre Parkway")
    with t.clause("KNOWN") as known:
        assert status == "OK"
    if not known.passed:
        return
    impossible_clause(g, t)


# A helper that asserts a clause takes the run handle.
def impossible_clause(g: Geo, t: nmax.Run) -> None:
    status = g.geocode("nowhere")
    with t.clause("IMPOSSIBLE"):
        assert status == "ZERO_RESULTS"


@nmax.claim(
    GEO,
    clauses=BOTH,
    scope="a toy subject in this test process: no real subject",
    version="any",
    needs={"IMPOSSIBLE": ["KNOWN"]},
    control=None,
    faithful=[faithful_geo, cached_geo],
    fails_if={"KNOWN": [always_zero_geo], "IMPOSSIBLE": [always_ok_geo]},
)
def both_addresses(g: Geo, t: nmax.Run) -> None:
    both_body(g, t)


@nmax.perturbation(GEO)
def answers_ok(real: Geo) -> Geo:
    assert real.kind == "faithful"
    return Geo("always_ok")
# perturbed: a claim whose IMPOSSIBLE clause's wrong world is answers_ok


answers_are_stateless = nmax.assumption(
    "answers_are_stateless",
    about="toy:geocoder",
    statement="the toy geocoder answers each address the same way every time",
    context="a toy belief for product.md's example (2026-12-10); nothing real relies on it",
)


@nmax.stand_in(GEO, depends_on=[answers_are_stateless])
def stateless_geo() -> Geo:
    return Geo("faithful")
```

IDs are `<module>::<name>`. Each claim registers `<file>::<name>::nmax_fast`, and `<file>::<name>::nmax_real` under
`NMAX_REAL=1`. A raised exception's cause reads `raised: <TypeName>: <message>`. A clause's block is a `with`: an
assertion failure inside it fails the clause and the body goes on, and `known.passed` after the block is how
`both_body` returns early.

**In Ruby**: the same example is `bindings/ruby/spec/support/product_example.rb`.
`bindings/ruby/spec/claims/product_example_spec.rb` loads it under `nmax/rspec`, as a consumer's suite would, and
`bindings/ruby/spec/integration/product_example_spec.rb` checks what the bullets above say of each claim. Abridged:

```ruby
GEO = Nmax.subject(about: "toy:geocoder", real: -> { Geo.new(:faithful) }, unreachable: -> { Geo.new(:down) })
FAITHFUL_GEO = Nmax.stand_in(GEO, :faithful_geo) { Geo.new(:faithful) }
# CACHED_GEO, ALWAYS_OK_GEO, ALWAYS_ZERO_GEO, DENIED_GEO: same shape

KNOWN_ADDRESS = Nmax.claim(GEO, :known_address,
                           statement: "a known address returns OK",
                           scope: "a toy subject in this test process: no real subject",
                           version: :any, control: :none,
                           faithful: [FAITHFUL_GEO, CACHED_GEO], fails_if: [ALWAYS_ZERO_GEO, DENIED_GEO]) do |g, t|
  status = g.geocode("1600 Amphitheatre Parkway")
  t.asserting { expect(status).to eq("OK") }
end

# A helper that asserts a clause takes the run handle, and the example `expect` runs on.
def self.impossible_clause(example, geo, run)
  status = geo.geocode("nowhere")
  run.clause(:IMPOSSIBLE) { example.expect(status).to example.eq("ZERO_RESULTS") }
end

Nmax.claim(GEO, :both_addresses,
           clauses: { KNOWN: "a known address returns OK", IMPOSSIBLE: "an impossible address returns ZERO_RESULTS" },
           scope: "a toy subject in this test process: no real subject",
           version: :any, needs: { IMPOSSIBLE: [:KNOWN] }, control: :none,
           faithful: [FAITHFUL_GEO, CACHED_GEO],
           fails_if: { KNOWN: [ALWAYS_ZERO_GEO], IMPOSSIBLE: [ALWAYS_OK_GEO] }) do |g, t|
  status = g.geocode("1600 Amphitheatre Parkway")
  next unless t.clause(:KNOWN) { expect(status).to eq("OK") }.passed?

  ProductExample.impossible_clause(self, g, t)
end

ANSWERS_OK = Nmax.perturbation(GEO, :answers_ok) do |real|
  raise "answers_ok: the real value is #{real.kind}, not faithful" unless real.kind == :faithful

  Geo.new(:always_ok)
end
```

IDs are the names given. Each claim registers `<name> nmax_fast`, and `<name> nmax_real` under `NMAX_REAL=1`. The
body runs on the example (`instance_exec`), so `expect` works in it; a helper outside it is handed the example. A
raised exception's cause reads `raised: <Class>: <message>`.

### More Rust

**An async claim** (the TypeScript port is `bindings/node/ts/tests/integration/async-examples.test.ts`). Share one
process-wide runtime between `real()`, the stand-ins and `block_on`; a fresh runtime per call breaks any value whose
IO is registered in another. nmax's own async tests run on a test-local executor
(`crates/nmax/tests/async_bodies.rs`); nothing here checks this pattern on tokio.

```text
static RT: LazyLock<tokio::runtime::Runtime> =
    LazyLock::new(|| tokio::runtime::Runtime::new().unwrap());

nmax::interface! {
    API: Client,
    about = "http:api",
    real = || Ok(RT.block_on(Client::connect())?),
    unreachable = || Client::refusing(),
    block_on = |f| RT.block_on(f),
}

#[nmax::claim(API,
    clauses = [STATUS = "GET / answers 200", BODY = "its body is the index"],
    scope = "the toy's test API; one account",
    version = any,
    control = none,
    faithful = [healthy],
    fails_if = [STATUS: [answers_500], BODY: [empty_body]])]
async fn index(c: &Client) {
    let r = c.get("/").await;
    clause(STATUS, || assert_eq!(r.status(), 200));
    let body = r.text().await;
    clause(BODY, || assert!(body.contains("index")));
}
```

**What fails to compile.** References are Rust paths the compiler resolves, so a wrong kind of reference fails to
compile, each at the offending name: a control naming a stand-in, a `faithful` entry naming a claim or a
perturbation, a `depends_on` entry that isn't an assumption. So do a missing, unknown or repeated key, a misspelt
`none`, a malformed `clauses`, `needs` or `fails_if` (rules 12 to 17, `statement` and `clauses` both or neither,
lowercase or reserved clause names), a blank `scope`, a refused `version`, `clauses` on `source!`, a perturbation
that is `async` or takes `&mut T`, and an async claim on an interface without `block_on`.
The cases are in `crates/nmax-negative`.

A crate whose `[features]` still has the old `vendor` feature fails to compile and is told to rename it `real`. A
crate whose own `vendor` feature is unrelated declares and enables `nmax-allow-vendor`.

**Selecting tests.** libtest filters match substrings of the full name. Fast tier only: build without `real`, or
filter `::nmax_fast`. Real tier only: `--features real -- ::nmax_real`. Everything but the real tier:
`-- --skip ::nmax_real`. One claim: `-- geo::<claim>::`. `--exact` needs the full path
(`-- --exact geo::<claim>::nmax_real`).

**The empty-run guard.** A stale filter or a missing feature lists nothing, runs nothing and passes. So a real-tier
recipe must fail when it would run no claims: list with the run's own arguments and filter, count
`::nmax_real: test$` and require at least one (or the exact expected number). nmax's `just real` has this shape:

```just
real:
    #!/usr/bin/env bash
    set -euo pipefail
    args=(--features real)                # plus any --test selection
    filter=::nmax_real
    listing=$(cargo test "${args[@]}" -- --list "$filter")
    n=$(grep -c '::nmax_real: test$' <<<"$listing" || true)
    [ "$n" -ge 1 ] || { echo "real: no real-tier tests listed" >&2; exit 1; }
    cargo test "${args[@]}" -- "$filter"
```

Never pipe the listing into `grep -q`: `cargo test -- --list` lists one binary after another, and once grep has
matched and exited, a later writer fails on a broken pipe, so the pipeline fails under `pipefail`. A `harness = false`
binary lists only what its `main` prints under `--list`; guard it separately, or have it print
`<id>::nmax_real: test` per real-tier claim.

TypeScript, Python and Ruby ship the guard as a command, `nmax-real-guard`. It lists the real-tier tests with the
same arguments and fails before running anything if there are none; runs them; exits with the runner's own code on
red; and after a green run fails unless every listed `nmax_real` actually ran, naming those that didn't (a hook's
skip, a deselection). Details per language are in its guide.

**Custom harnesses** (`harness = false`). No `#[test]` items are compiled there, so the generated tests don't exist.
The target's `main` calls the runner and exits non-zero on any red (kept working by
`crates/nmax/tests/custom_harness.rs`):

```rust
fn main() {
    let mut red = 0;
    for tier in [nmax::Tier::Fast, nmax::Tier::Real] {
        if let Err(f) = nmax::run_claim(&geo::impossible_address::CLAIM, tier) {
            eprintln!("{tier:?}: {f}");
            red += 1;
        }
    }
    std::process::exit(red);
}
```

`nmax::run_source(&<name>::SOURCE)` runs a source claim.

---

## 6. Architecture

```
crates/nmax-core          pure logic, no I/O: model, validation, plan, verdict, report texts,
                          declaration checks, assertion events, neighbourhood, real-tier
                          scheduling, the ratchet's verdict, quote rules
crates/nmax-html          HTML to text (html5ever's tree builder)
crates/nmax-fetch         HTTP calls and the per-process cache: the I/O edge
crates/nmax-source        source claims' sequencing: own-repo check, URL rules, fetch, match
crates/nmax               the Rust wrapper: run_claim, asserting, clause, interface!, source!,
                          assumption!
crates/nmax-macros        #[claim], #[stand_in], #[perturbation]
crates/nmax-negative      red claims and compile-fail cases
bindings/node             the Node binding (napi-rs) and the TypeScript package (bindings/node/ts)
bindings/python           the Python package (pyo3, maturin)
bindings/ruby             the Ruby gem (magnus, rb-sys)
spec/lean                 the Lean 4 model, theorems and fixtures
src/                      the `nmax` binary: `nmax ratchet`, and the old `nmax check` CLI over
                          vendor-claims.toml (no known user)
```

- **One Rust core, thin wrappers.** Each language's package is made with its own FFI tool, never a reimplementation.
  Rust users take the crates directly. One version for all. rustls only. The rules, the plan and the verdict are
  shared by construction; how an assertion failure is told from an error is per language.
- **Each language's own style and runner.** A Rust attribute and libtest; a vitest test; a pytest decorator; RSpec
  metadata. nmax is not a test runner: it generates ordinary tests on the runner you already use.
- **The tests are the inventory.** There is no manifest, no claim listing or export, no static parsing, no claims
  CLI and no run records.
- **No central list of claims.** Each claim's test builds its neighbourhood and validates it with the core. In Rust, IDs are unique
  by construction within a test binary (module path plus name), and every interface has an unreachable stand-in.
  `about` agreement isn't by construction: two interfaces of one type are caught at run time (rules 7a and 7b). Two
  interfaces may share an `about`; rule 1c then refuses only a claim whose neighbourhood uses both.
- **The core stays pure.** I/O lives at the edge (`nmax-fetch`, `nmax-source`). The fetch rules are pure functions in
  the core, so every language applies the same ones.
- **Shared, expensive real setups** are yours to manage. `real()` may return a handle to a resource booted once per
  process (a `OnceLock` holding a VM). Each claim is still judged on its own; order effects between claims sharing it
  (state left behind, quota used up) are yours.
- **Rust: not supported**: generated tests in `harness = false` targets (call the runner, §5), claims generated by
  `macro_rules!`, `panic = "abort"`, trait-object interfaces, a renamed `nmax` dependency, references across test
  binaries, declarations inside a function body, and state outside the injected value that carries over between
  runs.

---

## 7. Dogfooding and the trusted base

nmax checks its own outside facts with nmax: claims in its own test suites, with faithful and wrong-world stand-ins,
an unreachable stand-in, and a control where the rules call for one.

- `crates/nmax/tests/github.rs`: the raw URL nmax derives from a GitHub blob URL answers 200, without a redirect,
  as plain UTF-8 text holding the file (wrong worlds: an HTML answer, a 404, a cross-origin redirect); and a source
  claim quoting two lines of tokio at a pinned SHA. The same source claim is declared in TypeScript
  (`bindings/node/ts/tests/claims/github.test.ts`), Python and Ruby.
- `crates/nmax/tests/git.rs`: five claims about `git remote get-url` that the own-repo rule relies on: `insteadOf`
  from the global config is applied, the push URL, linked worktrees, exit 128 with "not a git repository" outside a
  repository, exit 2 with no `origin`. `crates/nmax/tests/git_hook_vars.rs` checks hook variables can't redirect it.
- `crates/nmax/tests/cargo.rs`: a source claim quoting Cargo's docs on SSH and `net.git-fetch-with-cli`, which a git
  dependency on nmax relies on.
- `crates/nmax/tests/registries.rs`: the answers of crates.io, npm, PyPI and RubyGems that the release scripts read
  (200 for a published version, 404 for a missing one), asked through Bun's fetch as the scripts ask.
- `crates/nmax/tests/github_actions.rs`: source claims quoting GitHub's docs on dispatching a workflow, which the
  release workflow's dry run relies on.
- `crates/nmax/tests/mise.rs`: what the workflows rely on about mise's lockfile (`mise install --locked` refuses a
  changed sha256, a tool with no entry and a missing lock), with source claims quoting mise and mise-action.
- Each wrapper has its own claims about its runner and libraries, in its `trusted/` and `claims/` test directories.

Of the claims listed here, the GitHub, GitHub Actions and registry ones are about hosted subjects. git, Cargo, mise
and the wrappers' runners and libraries are local programs and in-process libraries, which §2 gives ordinary tests.
nmax keeps them as claims anyway: they are its own dogfood, and since nmax accepts any subject, they exercise its
checks on facts it really relies on.

`just real` runs the real tiers.

The [trusted base](glossary.md#trusted-base), the code nmax runs as the judge, stays plain tests with a
[claim header](glossary.md#claim-header): libtest; unwinding and `catch_unwind`
(`crates/nmax/tests/toolchain.rs`); rustc's errors; the Lean kernel and `Init`; the HTTP client (against a local
server; TLS only through `just real`); the HTML parser and the NFC library (hand-written expected outputs); `std`'s
`OnceLock`; in TypeScript, that vitest's running test knows its own file. The subjects the quote check fetches from are
not in the trusted base.

---

## 8. Guarantees and limits

### What green means

- **Fast green:** every faithful stand-in passed (there may be none); every wrong-world stand-in ended in the test's
  own assertion failure; with `control = none`, the unreachable stand-in didn't pass; the claim's neighbourhood breaks
  no rule about this claim.
- **Real-tier green:** the real run passed; with a control, the control passed first on the same real value; every
  perturbation failed its clause's assertion in the claim's process; without a faithful stand-in, every wrong-world
  stand-in failed in the claim's process; with a version probe, the version check passed.
- **With clauses:** every clause was reached and passed on each faithful stand-in and the real subject; each wrong
  world failed its own clause and left every clause that doesn't need it passing.
- **Source claim:** every quote found exactly once.

Fast green says nothing about a clause whose only wrong world is a perturbation, and nothing about an assertion site
no wrong world of the tier failed. The notes in §3 say so, never red.

### What the model proves

In the Lean model (§9), not about the code:

- With a faithful stand-in: the assertion tells two observations apart, the test depends on the subject, and the
  stand-in runs' outcomes carry over to every healthy real setup, if healthy setups are interchangeable and broken ones
  ignore the subject.
- Without one, from the real tier alone: the test depends on the subject in the claim's process. The stand-in setup
  goes unchecked.
- With `control = none`, a sound test green in both tiers, and an honest world: the claim is true of the real subject.
- With a control: the real setup is healthy, if claim and control read one observation, expect different answers, and
  breakage hits every input alike.
- With clauses: a perturbation shows its clause depends on the subject; a careless wrong world is red.

### Accepted limits

| Limit | Kind |
|---|---|
| No check proves a test sound | outside the checks |
| A claim names a faithful stand-in whenever a stand-in takes the subject's place elsewhere; nothing checks that, and a stand-in left out of `faithful` goes unnoticed | your word |
| Without a faithful stand-in, the stand-in setup goes unchecked, and the in-process runs don't show the real setup is healthy | accepted |
| `control = none` covers only broken setups the unreachable stand-in looks like; one unreachable stand-in covers one shape (connection refused, say) | your word |
| The control assumes claim and control read one observation, expect different answers, run in the same setup, and that breakage hits every input alike; it misses per-endpoint scopes, sandbox inputs and quota the control used up | your word |
| A real setup stuck on a stale success (a caching proxy, a replayed recording): no control catches it | outside the checks |
| One `about` stands for one subject interface; state, nondeterminism, account, region and API version are outside the model | outside the model |
| `scope`, `needs`, `depends_on` and the triage order are your word; `needs` over-declared narrows isolation | your word |
| A perturbation is a wrong world, changes only what's behind the injection point, is deterministic and touches no shared state, all by your word (§3) | your word |
| Each part of an assertion has a real-tier world only it catches, by your word | your word |
| `version` is checked only with a probe, in the real tier; the probe's answer is your word (one reading another binary than `real()` drives passes) | your word |
| The own-repo rule misses forks, mirrors and docs sites under other names, SSH host aliases, other GitHub hosts (Pages) and percent-encoded paths; a crate in an untracked directory of another repository gets that repository's origin | outside the checks |
| Self-hosted code hosts can't be recognised, so their unpinned URLs pass; a same-origin redirect from a pinned raw URL is followed and named, not refused | outside the checks |
| A quote shows the words are there, not that they support the claim, and never detects drift in pinned code | outside the checks |
| Claims sharing one real resource can affect each other through it | yours |
| The real tier is opt-in: a claim whose real tier never runs is judged on its fast tier only | open |
| Proofs are about the model; the fixtures check only validation and the verdict, not the macros or the runners. That checking each claim's neighbourhood misses nothing a whole-model check would report (apart from rule 1c and duplicate IDs outside one neighbourhood) is argued, not proved | model-reality gap |

### Per-language limits

**Rust**

- A claim's process is the whole test binary. A stand-in factory that changes process-wide state can turn another
  claim's real run green. A lock `real()` holds that a factory or the body also takes hangs the test; there is no
  timeout.
- `clause` and `asserting` count only on the body's own thread. A clause asserted on a spawned thread is not reached
  (red); a failure passed on with `resume_unwind` errors a claim with clauses.
- Async: `clause` counts only in the body's own future, not in `tokio::spawn` or `spawn_blocking` tasks; tasks the
  body polls inside its own poll (a `LocalSet` it owns) count. A sync body that drives a shared `current_thread`
  runtime itself isn't poll-scoped; use an async body.
- Async, an assumption: `block_on` polls the future on the calling thread (enforced: the boxed future isn't `Send`),
  polls no other task there inside one of its polls, and lets panics unwind out. Observed with tokio 1.54.1 and 1.50.0,
  not tested.
- An assumption shows only where libtest shows ignored tests: not under `-q`, filters, `--test` for another target,
  nextest's defaults, or binaries cargo skips after a failing one. `--ignored` runs its empty body and shows `ok`.
- Notes and run names show only under `-- --nocapture` or beside a failing test's output.
- Site identity is the call's `file:line`. A helper calling `clause` without `#[track_caller]` is one site for every
  caller; a closure holding several checks is one site; a `macro_rules!` invocation is one site; calls on one line are
  one site. Sites asserted on a spawned thread aren't recorded.

**TypeScript**

- nmax needs Node 24 or later (`Error.isError`); loading it on an older Node throws, naming the minimum. nmax's gate
  tests it on Node 26 and Bun 1.4.4 with vitest 5.1.0, on darwin-arm64 and, in CI, on Linux x86_64 and arm64
  (ubuntu-24.04, glibc 2.39). 0.6.0 from npm has been seen running on Node 24, Linux x64 and
  macOS arm64, in a consumer's CI (2026-12-13; [typescript.md](typescript.md), "Install"). Bun's differences are in
  [typescript.md](typescript.md).
- A claim, source claim or assumption registers its tests only in the file that declares it, at its top level, while
  vitest collects that file. It is refused when declared in a helper module, from `eval`'d code, while a test runs,
  after collection, inside a `describe` of a test file another imports, or from another test file (naming both
  files). One imported into another test file registers nothing there. This relies on vitest's and Node's internal
  file names (vitest 5.1.0, Node 26.13.0): an upgrade that renames one refuses a legitimate import loudly. Under Bun's
  global-cache layout or Yarn PnP a legitimate import may be refused (not tested).
- Not caught: a function another test file exports, called from the collected file with nothing below it, registers
  nowhere. `queueMicrotask(f)` likewise.
- A declaration in a file no vitest project includes registers nowhere; only the ratchet's and the guard's counts can
  show it.
- Names aren't unique by construction. A clash inside one claim's neighbourhood is reported; elsewhere it is harmless.
- Types are erased, so every rule a type checks is checked again when the declaration runs.
- An assertion through a handle after its body settled throws and records nothing. An un-awaited continuation that
  asserts before the body settles counts, depending on timing. A handle passed to another live run
  (`test.concurrent`) writes into its own run, unseen.
- There is no `&T`: a body or factory can mutate the real value. A perturbation whose value is the real value, or
  shares its dispose function (a spread, `Object.assign`, `Object.create(real)`, a Proxy), is refused as
  `factory failed`. Mutating the real value and returning a copy isn't detected.
- No per-run timeout: a hang hits vitest's test timeout (the config's `testTimeout`, or the claim's `timeout`). The run
  in flight can't be cancelled. A source claim's fetch keeps running after a timeout (at most 60 s a page).
- An unhandled rejection from a stand-in fails the vitest run with vitest's report, not nmax's.
- vitest's `forks` pool is tested; `threads` is an assumption, declared as `addon_loads_under_vitest_threads` in
  `bindings/node/ts/tests/assumptions.test.ts`.
- `expect.soft` and `expect.assertions` aren't supported; both fail closed. A snapshot mismatch or an `expect.extend`
  matcher's failure (named `Error`) errors the run.
- vitest's `minimal` reporter, its default under an AI agent, hides a passing test's output: notes, the green real
  tier's block of runs, and an assumption's report. Use `--reporter=default`.
- A source claim's own repository is asked of git in the declaring file's directory.

**Python**

- Supported: CPython 3.10 to 3.14, on the wheels' platforms: macOS arm64 and Linux x86_64 and aarch64 (glibc 2.28
  or later). Above 3.14, `import nmax` raises `ImportError`. Where each has been seen running: [python.md](python.md).
- A claim, source claim or assumption registers only where a module body declares it. One declared in a function
  another module exports, a class body, a lambda, a callback, a fixture, a hook, a comprehension (3.10 and 3.11), or
  after collection is refused. At the end of collection, a declaration that wasn't collected (rebound, two of one
  name, made in a loop or, on 3.12 and later, a comprehension) or one in a file outside `python_files` (a helper,
  `conftest.py`) fails the session (exit 4). Subjects, stand-ins and perturbations may be declared in any module.
- With nmax's plugin not loaded, a declaration is refused: "nmax's pytest plugin isn't loaded: plugin autoload is off
  or `-p no:nmax` is set; add `-p nmax`". Outside pytest, declarations are accepted, for `nmax.run_claim`.
- `NMAX_REAL` must be `"1"`, unset or `""`. Any other value (`" 1"` included) is refused before collection (exit 4).
- `pytest.skip`, `pytest.importorskip` and `pytest.xfail` inside a run error that run. `pytest.exit`,
  `KeyboardInterrupt` and `SystemExit` end the session after the run's value is torn down. A skip of an `nmax_fast` or
  `nmax_real` item from outside its run fails the item.
- A module skipped at collection is missing from the listing: `nmax-real-guard` refuses it, naming the module;
  `nmax-ratchet` shows only a lower count.
- A run's handle used after the body returned raises `nmax.RunError` and records nothing. A thread the body starts
  that asserts before the body returns counts, depending on timing.
- No per-run timeout: a hang hangs the session.
- There is no `&T`. A perturbation whose value is the real value itself is refused as `factory failed`, unless the
  real value is immutable (`None`, `bool`, `int`, `float`, `complex`, `str`, `bytes`, or a `tuple` or `frozenset` of
  those). Mutating the real value and returning a copy isn't detected.
- Notes, version notes and a green real tier's block go to the terminal summary section `nmax`.
- Strict mode on `responses` (0.26.3 tested): it hooks `FirstMatchRegistry.add` and `.replace`, and checks on import
  that it covers every entry point of the installed version, else it fails the import. A refusal fails its test even
  when caught, skipped or marked `xfail`. Known bypasses: a registry class of your own outside `responses.registries`
  whose `add` or `replace` doesn't call `FirstMatchRegistry`'s; writing to `registered` or the registry's list
  directly; patching `responses` after import; a copy of `responses` loaded under another name; other mocking
  libraries. On free-threaded 3.14t, a thread the factory starts may inherit the allowance (not tested).
- Source claims release the GIL around git and the fetches. Ctrl-C ends a call between fetches; a fetch in flight runs
  to its end (at most 60 s), which is an assumption.

**Ruby**

- Ruby 3.1 to 4.0, on the platform gems' platforms: arm64-darwin, and x86_64-linux and aarch64-linux (glibc 2.31 or
  later). rspec-core `>= 3.13, < 4`. Where each has been seen running: [ruby.md](ruby.md).
- Each declaration defines its own top-level group, keyed by its file's real path, line, kind and ID, so a support file
  loaded twice registers once. This uses a private rspec-core API, `loaded_spec_files` (tested on rspec-core 3.13.7);
  without it nmax refuses the declaration. The `--only-failures` check is in [ruby.md](ruby.md).
- A body runs on its generated example, so `expect` and `config.include` helpers work; an enclosing `describe`'s
  `let`s and hooks don't reach it.
- A declaration with neither `nmax/rspec` nor `nmax/runner` loaded is refused.
- A run's value ends with `close`, if it has one; a `close` that raises leaves no row. No timeout: a hang hangs.
- A generated test carrying `:aggregate_failures`, `:pending` or `:skip` is refused when it starts. A retried one fails
  ("ran a second time"). A `skip` or `pending` in its body or a `before` hook fails it; one in an `around` or `after`
  hook fails the run in nmax's `after(:suite)` hook.
- There is no `&T`. A perturbation whose value is the real value itself is refused as `factory failed`, unless nothing
  can mutate it (`nil`, `true`, `false`, an `Integer`, a `Float`, a `Symbol`, or a frozen `String` with no instance
  variables or singleton methods).
- An assumption's report shows under "Pending:"; `pending_failure_output = :skip` hides it.
- `rspec spec/x_spec.rb:N` also runs every claim of the support files `spec_helper` requires.
- `nmax-real-guard` checks only what the dry-run listing holds.
- Strict mode on webmock (3.42.0 is the floor; the inventory must match 3.42.0's, else it refuses, naming each name):
  it hooks `stub_request` and `WebMock.globally_stub_request`. A refusal fails its example even when rescued, skipped or
  pending; one outside any example fails the run. Each run's stubs and requests are put back after it, and net connect
  is allowed only around the real-tier steps. Known bypasses: writing to `WebMock::StubRegistry`'s lists directly;
  stubs through other libraries (rspec-mocks). VCR installs a global stub outside any allowance, so it is refused.
- Source claims release the GVL. `Thread#raise` ends a call at the next fetch, after the fetch in flight returns.

---

## 9. The Lean model

`spec/lean`: Lean 4, no mathlib. It models the tested-claim part (control, faithful, fails_if, runs, verdict) and the
validation rules. It doesn't model sources beyond an ID, an `about` and one real run, nor assumptions, `scope`,
`version`, `depends_on`, the version check, the own-repo rule or strict mode. None of those changes a verdict.

The model's files are in `spec/lean/Nullius`: `Setup.lean` and `Model.lean` (setups, tests, claims),
`Validate.lean` and `Rules.lean` (the rules), `Run.lean` and `Verdict.lean` (runs and the verdict), `Control.lean`
and `Transfer.lean` (what a control and a stand-in run show), `NonVacuous.lean`, and `Fixture.lean` (the exported
fixtures).

**Main theorems.**

| Theorem | File | Meaning |
|---|---|---|
| `validate_eq_nil_iff` | `Validate.lean` | the checker reports an error iff it holds: `validate m = [] <-> WF m` |
| `all_live`, `base_wf` | `Rules.lean` | each rule can be broken alone; every allowed shape is well formed |
| `verdictFast_iff`, `verdictRealTier_iff` | `Verdict.lean` | the checker's verdict equals the spec, per tier |
| `isolation_semantic`, `careless_world_red`, `perturbation_in_process` | `Verdict.lean` | what isolation and a perturbation show |
| `bridge_none`, `bridge_assertion`, `bridge_control`, `green_none_proves_claim` | `Verdict.lean` | a green verdict discharges the control theorems' premises |
| `bridge_in_process`, `no_faithful_leaves_stand_in_setup_unchecked` | `Verdict.lean` | what the in-process runs show without a faithful stand-in, and what they don't |
| `assertion_discriminates`, `pass_proves_claim_iff`, `counterproof_sound` | `Control.lean` | the matched pair discriminates; when a pass proves the claim; what a control proves |
| `checks_do_not_prove_soundness` and the other counterexamples | `Control.lean` | each guarantee fails without its assumption |
| `stand_in_runs_transfer` | `Transfer.lean` | stand-in outcomes carry over to healthy real setups |
| `nonVacuous` | `NonVacuous.lean` | every well-formed model has an honest world where every claim is green |
| `tabulate_fast`, `tabulate_real_tier` | `Fixture.lean` | the exported fixtures give the same verdict as the full run |

**Trust in the proofs.** `just spec` builds with warnings as errors and a gate that rejects any module outside
`Init` and `Nullius`, any axiom beyond `propext`, `Classical.choice` and `Quot.sound`, and anything `unsafe`,
`opaque`, `@[extern]` or `@[implemented_by]`. `leanchecker` re-checks every declaration; the negative modules must be
rejected; the fixtures must regenerate byte for byte. `just mutants` plants deliberate bugs, each of which must break
its named theorem. Neither runs in `just check`, which is too slow for them; `just check` only checks that the Rust
core agrees with the committed fixtures.

**Lean to Rust.** `spec/lean/fixtures/validate.json` and `verdict.json` (format v5). `nmax-core`'s tests read both,
refuse any other format, and must agree on every case. The fixtures cover two-clause claims (one with `needs`, one with
a perturbation-only clause). A three-clause `needs` chain is covered in Lean by `fast_live` and in Rust by unit tests.

---

## 10. Status and roadmap

| Piece | Status |
|---|---|
| Rules, model, verdict, Lean proofs and fixtures | built |
| Rust wrapper: claims, clauses, perturbations, async bodies, version probes, source claims, assumptions, `nmax ratchet` | built |
| TypeScript wrapper, on vitest under Node and Bun | built |
| Python wrapper, on pytest | built |
| Ruby wrapper, on RSpec | built |
| Strict mode and own-code stand-ins | built in Python and Ruby; Rust and TypeScript have none |
| Stand-in arguments | not built |
| Platforms | packages for darwin-arm64 and for Linux x86_64 and arm64 (glibc); nmax's gate runs on darwin-arm64 and, in CI, on Linux x86_64 and arm64; 0.6.0's x86_64 Linux wheel, gem and npm package seen running in a consumer's CI (2026-12-13: [python.md](python.md), [ruby.md](ruby.md), [typescript.md](typescript.md)); Windows not supported |
| Packages | on crates.io, npm, PyPI and RubyGems since 0.6.0 (2026-12-13); install as the [README](../README.md#install) says |
| Old CLI (`nmax check` over `vendor-claims.toml`) | still ships, with no known user: every known repository moved off `vendor-claims.toml` by 2026-12-14 ([migrating-from-vendor-claims.md](migrating-from-vendor-claims.md)) |
| CI | pull requests and the merge queue run the gate's [suites](glossary.md#suite) a change needs on GitHub-hosted Linux (x86_64, arm64) and macOS (the [macOS halves](glossary.md#macos-half)); the merge queue's run checks the PR applied to master and the entries ahead of it; `just check` runs the gate locally ([building.md](building.md)); the [slow tier](glossary.md#slow-tier) and the real tier run weekly on GitHub (`.github/workflows/slow-tiers.yml`) |
| TLA+ | not scheduled |

Each release is in [CHANGELOG.md](../CHANGELOG.md).

**Next:**

1. Retire the old CLI (`nmax check`, `vendor-claims.toml`): every known repository has moved off it (2026-12-14), so
   nothing needs it; not scheduled, the user decides.

**Backlog** (recorded, not scheduled):

1. **Every claim names the product code that relies on it** (the user, 2026-12-13).
   - Each [claim](glossary.md#claim) names its relying code: the function, method or other unique qualifier in the
     consumer's codebase that depends on the fact.
   - The field is required: `nmax check` refuses a claim with no relying code.
   - Ideally the check confirms the named symbol exists.
   - Why: in a survey of 14 repos' legacy tests and claims, many claims that sounded valuable (e.g. Stripe "a canceled
     subscription refuses a card update") had no product code relying on them, because the product guards against
     both outcomes. That stays invisible until someone reads the code, and it misled both the user and the reviewers
     about what to keep.
   - It reverses Decision 2, which dropped `relied_on_by`
     ([migrating-from-vendor-claims.md §4](migrating-from-vendor-claims.md#4-reliance-that-isnt-a-test)). Today nmax
     refuses a claim through the validation rules (§2); `nmax check` is the old CLI. The intended answers to that
     decision's two reasons:
     - Drift: `nmax check` fails when the named function or symbol no longer exists in the consumer's repo, so a
       rename breaks the check instead of leaving a stale link.
     - Annotations in product code: the link lives only in the claim. The claim points at the code; the code never
       points back. Product code carries no nmax markers.
   - Known limit: the check proves the symbol exists, not that it actually depends on the fact. That stays the
     [author's word](glossary.md#authors-word), but having to name the code forces the author to look.

2. **A version-bump command.** A release's version is edited by hand in every place `scripts/version-check` reads
   ([releasing.md](releasing.md), step 2.1). A bump tool would be a new technology, to be approved first.
