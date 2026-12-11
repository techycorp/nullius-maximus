//! nmax: the Rust wrapper. Runs a claim's test against its stand-ins and unreachable
//! stand-in (fast tier) or the real system (real tier), as the core's `plan`
//! says, and judges it with the core's verdict.
//!
//! Declarations are `static`s: the runner tells them apart by address.
//!
//! - Assertions go inside [`asserting`]; a panic there is an assertion
//!   failure, any other panic is an error. Keep probes outside it and
//!   outside [`clause`]: a probe that crashes inside either counts as an
//!   assertion failure, which can turn a wrong-world run green. The
//!   dependent pattern's `r.unwrap()` inside `clause(K, …)` is fine only
//!   because "r is `Some`" is K's own assertion. Every run must reach the assertion
//!   (writer's call 5): a body that ends without calling `asserting` is
//!   red, its clause "not reached". `asserting` counts on the body's own
//!   thread only.
//! - Clauses (Decision 37): a claim declared with `clauses = [K = "…", …]`
//!   instead of `statement` has named clauses, each with its own wrong
//!   worlds (`fails_if = [K: [paths], …]`). The macro puts a constant per
//!   clause at the top of the body and in `mod <claim>` (for helpers:
//!   `<claim>::K`). Assert each with [`clause`]`(K, || …)`: soft, so a
//!   failure is recorded and the run goes on; it returns `None` when the
//!   clause failed. Every clause must be reached on every run, and each
//!   wrong world must fail its own clause while every other clause passes
//!   (isolation), unless that clause `needs` it: `needs = [J: [K]]` exempts
//!   J in K's worlds only (direct, not transitive; no cycles). A dependent
//!   clause returns early on its premise: `let Some(v) = nmax::clause(K,
//!   || r.unwrap()) else { return };` (J is then not reached, which `needs`
//!   allows in K's worlds); a probe after a failed clause that panics
//!   (`clause(K, …); r.unwrap()`) errors the run. In a claim with clauses,
//!   an unnamed `asserting`, a `clause` inside a `clause`, another claim's
//!   clause, or an assertion passed on from a spawned thread with
//!   `resume_unwind` errors the run. `clause` on a thread the body spawns
//!   panics there (no record): with the join ignored the clause is not
//!   reached, with `.join().unwrap()` the run errors. A body with clauses
//!   can't be called directly: `clause` panics outside a run. The control
//!   runs under its own record. The block of runs lists, under every run
//!   of a claim with more than one clause (green runs too), each clause's
//!   state: passed, failed (its first failure's cause and place), or not
//!   reached. A run that didn't error but left a clause not reached says
//!   so (its run line; its reason's `got not reached`, or for a whole run
//!   such as a control the run line's words), never "an error", though the
//!   model still projects it to one (writer's call 1). A run that didn't happen (`real()` failing, a factory
//!   failing, a run skipped) gives one reason, not one per clause.
//! - Async bodies (writer's call 7): `#[nmax::claim]` on an `async fn(&T)`
//!   writes a sync adapter, the declaration's body, that boxes the
//!   function's future and runs it through the interface's `block_on`
//!   ([`BlockOn`]: `for<'a> fn(Pin<Box<dyn Future<Output = ()> + 'a>>)`,
//!   declared as `nmax::interface! { …, block_on = path }`; an async claim
//!   on an interface without one fails to compile). Every run (faithful,
//!   wrong-world, unreachable, control, real, in-process) goes through it. nmax
//!   depends on no async crate: `block_on` is the consumer's. Its type
//!   makes it poll the future on the calling thread (the boxed future isn't
//!   `Send`). nmax assumes it polls no other task on the calling thread
//!   inside one of the future's polls (from `wake()`, say), and lets panics
//!   unwind out; tasks on other threads may run during a poll, and the
//!   thread-local record doesn't see them. A `block_on` that swallows panics
//!   only turns a non-assertion panic's cause into "not reached". About
//!   tokio's `Runtime::block_on` these are observations, not tested claims
//!   (the M7 pilot, 2026-12-07, tokio 1.54.1 and 1.50.0): panics unwind out
//!   with their payload and the body is polled on the calling thread, both
//!   flavours; on a multi-thread runtime spawned tasks run during the
//!   body's poll on worker threads, on a current-thread runtime never inside
//!   it. Share one
//!   process-wide runtime between `real()`, the stand-ins and `block_on`: a
//!   fresh runtime per call breaks any value whose IO is registered in
//!   another. The run's record is poll-scoped: it is set only while the
//!   body's own future is polled, so a `clause` counts only there, not in a
//!   task the runtime polls between those polls (`tokio::spawn`,
//!   `spawn_blocking`, or a task left over from an earlier run on a shared
//!   runtime): there it panics inside the task, and its clause stays not
//!   reached. Tasks the body polls inside its own poll (a `LocalSet` or
//!   `spawn_local` it owns) count. Another claim's `clause` there errors the
//!   run (a `Clause` carries its claim's ID); another claim's `asserting`
//!   there counts as this claim's, since it carries no claim ID. A sync body that drives a shared
//!   `current_thread` runtime itself isn't poll-scoped: make it async.
//!   Panic capture is per run, not per poll: a stray task's panic, polled
//!   during another run, is kept quiet with that run's panics instead of
//!   printed. Kept panics feed only a red run's reported location, never
//!   the verdict, so such a panic can at most misplace that location. A hand-built [`ClaimDecl`] calls [`run_async`] from its sync
//!   `body`. An async claim, run by this doctest on a toy client whose
//!   futures are ready at once and a `block_on` that polls on the calling
//!   thread (a consumer passes its runtime's). Its wrong world `down`
//!   answers 503: a wrong world must fail the assertion, and one that
//!   panics instead makes the claim red ("needs an assertion failure, got
//!   an error").
//!
//!   ```
//!   use std::future::Future;
//!   use std::pin::Pin;
//!   use std::task::{Context, Waker};
//!
//!   pub struct Client { status: u16 }
//!   pub struct Response { status: u16 }
//!
//!   impl Response {
//!       fn status(&self) -> u16 { self.status }
//!   }
//!
//!   impl Client {
//!       async fn connect() -> Client { Client { status: 200 } }
//!       fn refusing() -> Client { Client { status: 0 } }
//!       async fn get(&self, _path: &str) -> Response {
//!           assert!(self.status != 0, "connection refused");
//!           Response { status: self.status }
//!       }
//!   }
//!
//!   /// Polls `f` on the calling thread until it is ready.
//!   fn block_on(mut f: Pin<Box<dyn Future<Output = ()> + '_>>) {
//!       let mut cx = Context::from_waker(Waker::noop());
//!       while f.as_mut().poll(&mut cx).is_pending() {}
//!   }
//!
//!   /// `real()` is sync: it drives `connect` through the same `block_on`.
//!   fn connect() -> Client {
//!       let mut made = None;
//!       block_on(Box::pin(async { made = Some(Client::connect().await) }));
//!       made.expect("connect is ready at once")
//!   }
//!
//!   nmax::interface! {
//!       API: Client,
//!       about = "http:api",
//!       real = || Ok(connect()),
//!       unreachable = || Client::refusing(),
//!       block_on = |f| block_on(f),
//!   }
//!
//!   #[nmax::stand_in(API)]
//!   fn healthy() -> Client { Client { status: 200 } }
//!
//!   #[nmax::stand_in(API)]
//!   fn down() -> Client { Client { status: 503 } }
//!
//!   #[nmax::claim(API, statement = "GET / answers 200",
//!       scope = "a toy client in this process: no real API", version = any,
//!       control = none, faithful = [healthy], fails_if = [down])]
//!   async fn answers(c: &Client) {
//!       let r = c.get("/").await;
//!       nmax::asserting(|| assert_eq!(r.status(), 200));
//!   }
//!
//!   fn main() {
//!       for tier in [nmax::Tier::Fast, nmax::Tier::Real] {
//!           if let Err(f) = nmax::run_claim(&answers::CLAIM, tier) {
//!               panic!("{tier:?}: {f}");
//!           }
//!       }
//!   }
//!   ```
//!
//!   With tokio (the M7 pilot ran this shape in outpunch, fast and real
//!   tier, an observation; tokio is the consumer's dependency, not nmax's):
//!   one process-wide runtime, `static RT: LazyLock<Runtime>`, with
//!   `real = || Ok(RT.block_on(Client::connect())?)` and
//!   `block_on = |f| RT.block_on(f)`.
//! - Perturbations (Decision 37, writer's call 10): `#[nmax::perturbation(GEO)]
//!   fn name(real: &T) -> Result<T, Box<dyn Error>>` makes a wrong world from
//!   the real value: the real subject configured or started differently,
//!   behind the injection point (a flag, a variable in the environment of a
//!   child it starts, an empty data directory), never the test's own setup
//!   (the test process's environment, the network, credentials): a wrong
//!   world made by changing the setup shows nothing (Lean
//!   `wrong_world_needs_same_setup`). List it in `fails_if` like a stand-in:
//!   `fails_if` names `path::WRONG_WORLD`, which stand-ins and perturbations both
//!   have, while `faithful` names `path::STAND_IN` and `control` `path::CLAIM`,
//!   so a perturbation there fails to compile. It runs in the real tier
//!   only, in the claim's process, while the real value is alive: after the
//!   control and the real run, each perturbation once (the factory, on the
//!   real value; the body, sync or through the async adapter; the drop),
//!   judged as a wrong world with isolation; then the in-process stand-ins. A
//!   factory's `Err` or panic, or a perturbed value whose `Drop` panics,
//!   leaves no row: red. `real()` failing skips them all. Each perturbed
//!   value is dropped before the next factory call and before the real
//!   value, whose panicking `Drop` spoils only the control and real runs.
//!   The fast tier never runs a perturbation. For a clause whose only wrong
//!   world is one, it prints `nmax: <claim>: clause K: wrong world only in
//!   the real tier` to stderr (`nmax: <claim>: wrong world only in the real
//!   tier` for a one-clause claim) and isn't red: its fast green says
//!   nothing about that clause. libtest captures a passing test's output, so
//!   the note shows only under `-- --nocapture` (or beside a failing test's
//!   output), like the run names below. Factories are sync: one for an async
//!   subject calls its own runtime's `block_on`. Two rules nmax doesn't
//!   check (review does): a perturbation is deterministic (one whose outcome
//!   depends on timing or test order isn't declared), and it touches no
//!   state other claims share, not even temporarily. The factory reads `&T`
//!   and never mutates through it (interior mutability and `Arc`s
//!   included), keeps nothing of the real value after it returns, and
//!   neither it nor the perturbed value's `Drop` changes what the real value
//!   shares: the real value may be a handle other claims share (Decision
//!   34's `OnceLock`), and a change there would let a later perturbation or
//!   claim pass for the wrong reason; isolation doesn't see a change made
//!   at drop time. Exclusive resources the real value holds (a fixed port,
//!   a lock, one VM) are shared state too: build the variant without
//!   taking or pausing them, or don't declare the perturbation. So are the
//!   subject's own state, cache and log directories, which it writes as a
//!   side effect (a throwaway config that leaves the tool's state dir at the
//!   user's real one writes into it): point each at the perturbation's own
//!   scratch. A wrong world shows the assertion catches it, not that every
//!   part of it is needed: each part of an assertion needs a real-tier
//!   world only it catches, or the real tier checks less than the body
//!   looks like it does (review checks this, not nmax).
//! - The site note (Decision 41), report-only: [`clause`] and [`asserting`]
//!   are `#[track_caller]`, so each call is an assertion site, its caller's
//!   `file:line`. Each run records, per clause, every site reached and
//!   whether the clause failed there. After the block of runs, for each
//!   clause with a wrong-world run in the tier that happened, each site it
//!   reached in the tier's faithful or real runs that passed (faithful
//!   stand-ins, fast; the real run, real) that none of its wrong-world runs
//!   failed prints `nmax: <claim>: clause K:
//!   the assertion at <file:line> failed in no wrong world of this tier`
//!   (no clause for a one-clause claim) to stderr, shown under
//!   `-- --nocapture`. Never red. A helper calling `clause` or `asserting`
//!   without `#[track_caller]`, a closure, one `macro_rules!` invocation (at
//!   its line), and calls on one line are each one site; in an async body
//!   a site is the call's own line; a check inside a bundled closure shows
//!   only on the run lines (where it panicked).
//! - Each run's name is printed to stderr before it starts. libtest shows
//!   it with a failing test's output; to find a hang, run with
//!   `-- --nocapture` (a hang stays a hang). Panics inside a run print
//!   nothing: once every run is done, one block lists each run's outcome,
//!   cause and where its ending panic happened (with a backtrace, trimmed
//!   to the run's own frames, for an error that made the claim red, when
//!   `RUST_BACKTRACE` asks for one); the verdict's own panic prints last.
//!   If a destructor panics while a run unwinds, the process aborts; the
//!   run's panics are printed first. nmax installs a panic hook for this,
//!   wrapping the one before it; a hook installed later replaces it
//!   (locations are then absent), and panics on threads a body spawns
//!   print as usual.
//! - A value whose `Drop` panics leaves its runs unrecorded: red.
//! - An assertion failing on a spawned thread counts only if the body
//!   passes the join error on with `resume_unwind`; `.join().unwrap()`
//!   makes it an error.
//! - A control's own declarations are judged by the control's own test;
//!   a claim's test judges the claim, its link to the control, and
//!   duplicates.
//! - Declarations: [`interface!`], `#[nmax::stand_in(GEO[, depends_on =
//!   [assumptions]])]`, `#[nmax::perturbation(GEO)]` and
//!   `#[nmax::claim(GEO, statement = "…", scope = "…", version = …,
//!   [depends_on = [assumptions],] control = none | path, faithful = [paths],
//!   fails_if = [paths])]` (`fails_if`: stand-ins and perturbations), or with
//!   clauses `#[nmax::claim(GEO, clauses = [K = "…", …], scope = …, version =
//!   …, needs = [J: [K]], control = …, faithful = […], fails_if = [K: [paths],
//!   …])]` (`needs` optional; clause names are
//!   uppercase, and `CLAIM`, `STAND_IN`, `WRONG_WORLD`, `PERTURBATION`,
//!   `ASSUMPTION` and `SOURCE` are reserved). A claim function takes one argument,
//!   `&T`. `faithful` may be left out (or `[]`): a claim needs a faithful
//!   stand-in only when some stand-in takes the subject's place in other tests
//!   (Q52 b). Without one, the fast tier no longer shows the test can
//!   pass (a body that always fails its assertion is fast-green) and
//!   nothing checks the stand-ins' setup; the real tier then also runs each
//!   wrong-world stand-in in this process after the real run (Decision 33),
//!   where its assertion must fail, so a body reading process state
//!   instead of the value is red. Those stand-ins' factories run in the
//!   real-tier process too, beside other claims' real runs: they must
//!   leave process-wide state alone, and must not take a lock `real()`'s
//!   value holds (the in-process runs happen while it is alive). Each claim
//!   gets a `<claim>::nmax_fast` test, and a `<claim>::nmax_real` test
//!   when the crate's own `real` feature is on: declare `[features] real =
//!   []` in the consuming crate (nmax can't declare it for you; a missing
//!   declaration shows as
//!   an `unexpected_cfgs` warning, fatal under `-D warnings`). The feature
//!   was `vendor` before Decision 35: a crate enabling `vendor` without
//!   `real` fails to compile, once per claim and source claim, so a stale
//!   setup can't run no real-tier tests in silence; a crate whose own
//!   `vendor` feature means something else declares and enables
//!   `nmax-allow-vendor`. A control
//!   must name a claim, `faithful` stand-ins, and `fails_if` stand-ins or
//!   perturbations: anything else fails to compile. IDs are module paths
//!   without the crate.
//! - A stand-in can be one item: for an interface that is a struct of
//!   function pointers, a non-capturing closure in the struct literal
//!   coerces to the field's `fn` type, e.g. `#[nmax::stand_in(MISE)] fn
//!   refuses() -> Mise { Mise { exec: |_, _| Ok(Ran { code: 1, out:
//!   String::new() }) } }`.
//! - Two interfaces may share an `about` (two handles on one subject):
//!   rule 1c (one unreachable stand-in per `about`) is checked per claim's
//!   neighbourhood, so only a claim whose neighbourhood (the claim, its
//!   control, the stand-ins and perturbations either names) uses both is
//!   refused (`dup_unreachable`).
//! - Unsupported declarations: inside a function body; trait-object
//!   interfaces (use a concrete type or a newtype); a renamed `nmax`
//!   dependency (the generated code names `::nmax`). A stand-in no claim names
//!   is not detected. A crate that doesn't declare `real` gets an
//!   `unexpected_cfgs` warning per claim, and no real tests.
//! - Not supported: `panic = "abort"` (every assertion would abort); state
//!   outside the injected value that carries over between runs; clauses on
//!   source claims (one implicit clause, their statement).
//! - Scope, version and dependencies (Decisions 37 and 39), on every claim
//!   and source claim: `scope = "…"` (required, non-empty: where the test's
//!   setup differs from real use, or that it doesn't), `version` (required:
//!   which versions of the subject the claim is about: a range such as
//!   `">=1.2, <2"`, `any` for a subject with no version, or `exact("…", …)`
//!   for opaque values such as digests, SHAs and dated API versions) and
//!   `depends_on = [assumptions]` (optional; stand-ins take it too,
//!   perturbations don't). A version is dot-separated digit parts after an
//!   optional lowercase `v`; a range is comparisons (`>=`, `>`, `<`, `<=`,
//!   `=`) joined by `,`, each version read as a prefix block (`=1.2` is every
//!   `1.2.*`); the macro parses it with `nmax_core::version` and refuses bad
//!   syntax, a range no version meets, and `exact` on a version, at compile
//!   time.
//! - The version probe (Decision 43): `nmax::interface! { …, unreachable = …,
//!   version_probe = path, block_on = … }` (`block_on` last), a function or
//!   non-capturing closure `fn(&T) -> Result<String, Box<dyn Error>>`. The
//!   real tier calls it once, on the value `real()` made, before the runs;
//!   never in the fast tier or on a perturbation's value. Its answer is
//!   used exactly as returned: a range parses it (no trimming; a pre-release
//!   or build suffix doesn't parse, so strip it in the probe or declare
//!   `exact`), `exact` compares it byte for byte, `any` takes anything. An
//!   answer outside the range or equal to no `exact` value, an answer that
//!   isn't a version (for a range), an `Err` or a panic make the claim red
//!   ("read the changelog, then update the claim's version"); every run
//!   still runs, and the check never changes a run's verdict. The real tier
//!   prints `nmax: <claim>: version: <about> is <answer>; …` before the
//!   block, or `version not checked` for a claim whose version isn't `any`
//!   on an interface with no probe. A red claim's header then states the
//!   version found: `version: >=2.1.339 (claude-code:cli is 2.1.340)`. A
//!   source claim's `version` stays a record. A red claim's panic
//!   prints, under its statement, `scope: …`, `version: …` and `depends on
//!   assumption <id>: <statement>` per dependency (see
//!   [`ClaimDecl::header`]); each run on a stand-in with dependencies lists
//!   them under its line in the block of runs. A dependency is never
//!   evidence: no verdict reads it, and the assumption still shows as an
//!   ignored test. A `depends_on` entry that isn't an assumption has no
//!   `ASSUMPTION` to name and fails to compile.
//! - Source claims, behind the `source` feature (it brings in the HTTP
//!   client, TLS and the HTML parser): `nmax::source!(name, about = "…",
//!   statement = "…", scope = "…", version = …, [depends_on = […],] sources
//!   = [(url = "…", quote = "…"), …])`: a
//!   `nmax_fast` test (no network: a source into the claim's own repo, its
//!   git `origin`, is refused) and a `nmax_real` test. Each page is
//!   fetched once per process; each quote must appear on it exactly once,
//!   as browser find sees it (see `run_source_with`).
//! - Assumptions (Decision 32), beliefs nothing checks: `nmax::assumption!(
//!   name, about = "…", statement = "…", context = "…")`, in `tests/` or a
//!   `#[cfg(test)]` module. One ignored test, `<name>::nmax_assumption`,
//!   whose reason is the report: every `cargo test` shows it, none counts
//!   it as passed. `nmax ratchet` holds the repo to its count in
//!   `nmax-assumptions`.

// The async doctest needs its own `fn main`: the claim macro's module
// names the declaration through `super::`, which a body rustdoc wraps in
// `main` can't reach.
#![allow(clippy::needless_doctest_main)]

use std::any::Any;
use std::error::Error;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

pub use assumption::AssumptionDecl;
pub use async_body::{BlockOn, run_async};
use nmax_core::neighbourhood as nb;
pub use nmax_core::quote::SourceError;
use nmax_core::real_tier;
pub(crate) use nmax_core::report::implicit_clause;
use nmax_core::report::{Dependency, Done as Judging, Errored, NoRow, Ran, fast_tier_notes, judge};
pub use nmax_core::report::{Failure, Red};
use nmax_core::version::{self, Observed};
use nmax_core::{ClaimId, ClauseId, Model, Vocabulary, WorldId, plan, validate_claim};
pub use nmax_core::{Outcome, Reason, RunId, Tier, ValidationError};
#[cfg(feature = "source")]
pub use nmax_macros::source;
pub use nmax_macros::{assumption, claim, perturbation, stand_in};
pub use nmax_source::git;
#[cfg(feature = "source")]
pub use source::{
    Source, SourceDecl, run_source, run_source_fast, run_source_fast_with, run_source_with,
};

mod assumption;
mod async_body;
mod clause;
mod quiet;
#[cfg(feature = "source")]
mod source;

use clause::{Active, Site, with_record};
pub use clause::{Clause, clause};
use quiet::{Caught, caught, quietly};

/// Declares an interface: `nmax::interface! { GEO: GeoClient, about =
/// "cargo:googlemaps", real = || Ok(GeoClient::from_env()?), unreachable = ||
/// GeoClient::refusing() }`. `real` and `unreachable` are non-capturing closures
/// or functions; `real`'s error converts into `Box<dyn Error>` through `?`.
/// An optional `version_probe = path` (Decision 43) answers the real
/// value's version: a function or non-capturing closure of type
/// `fn(&T) -> Result<String, Box<dyn Error>>`, called once per real tier
/// on the value `real` made; the claim's `version` is checked against it.
/// Async claims need `block_on = path` last: a function or non-capturing
/// closure of type [`BlockOn`], e.g. `block_on = |f| RT.block_on(f)`.
#[macro_export]
macro_rules! interface {
    ($(#[$attr:meta])* $vis:vis $name:ident : $t:ty, about = $about:expr, real = $real:expr, unreachable = $unreachable:expr $(, version_probe = $probe:expr)? $(, block_on = $block_on:expr)? $(,)?) => {
        $(#[$attr])*
        $vis static $name: $crate::Interface<$t> = $crate::Interface {
            about: $about,
            real: $real,
            unreachable: $unreachable,
            version_probe: {
                #[allow(unused_mut)]
                let mut probe: ::core::option::Option<$crate::VersionProbe<$t>> = ::core::option::Option::None;
                $(probe = ::core::option::Option::Some($probe);)?
                probe
            },
            block_on: {
                #[allow(unused_mut)]
                let mut block_on: ::core::option::Option<$crate::BlockOn> = ::core::option::Option::None;
                $(block_on = ::core::option::Option::Some($block_on);)?
                block_on
            },
        };
    };
}

/// A declaration's ID without its leading crate segment: the macros write
/// `module_path!()`, and a claim's ID is its `cargo test` filter.
fn core_id(id: &str) -> &str {
    id.split_once("::").map_or(id, |(_, rest)| rest)
}

/// A subject interface: the type every run of its claims receives.
pub struct Interface<T> {
    pub about: &'static str,
    /// The real system, for the real tier.
    pub real: fn() -> Result<T, Box<dyn Error>>,
    /// The unreachable stand-in: a value on which no claim's test should pass.
    pub unreachable: fn() -> T,
    /// Answers the real value's version (Decision 43), checked against each
    /// claim's `version` in the real tier; `None`: the version isn't
    /// checked.
    pub version_probe: Option<VersionProbe<T>>,
    /// Runs an async claim's body to completion on the consumer's runtime;
    /// required by async claims (`None`: the interface has none).
    pub block_on: Option<BlockOn>,
}

/// A version probe: the real value's version, exactly as the checks
/// compare it (strip a trailing newline, a pre-release or a build suffix
/// here, or declare `exact`).
pub type VersionProbe<T> = fn(&T) -> Result<String, Box<dyn Error>>;

/// A claim's `version` as declared (Decision 39): `any`, a range as written
/// (`">=1.2, <2"`), or `exact`'s values. The macro checks it; a
/// hand-built range isn't, and is red at the version check if it doesn't
/// parse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeclaredVersion {
    Any,
    Range(&'static str),
    Exact(&'static [&'static str]),
}

impl DeclaredVersion {
    /// The core's declared version.
    pub fn to_core(self) -> nmax_core::version::DeclaredVersion {
        use nmax_core::version::DeclaredVersion as Core;
        match self {
            Self::Any => Core::Any,
            Self::Range(text) => Core::Range(text.to_owned()),
            Self::Exact(values) => Core::Exact(values.iter().map(|v| (*v).to_owned()).collect()),
        }
    }
}

/// A stand-in of an interface.
pub struct StandInDecl<T: 'static> {
    /// `crate::module::name`, as `concat!(module_path!(), "::", name)`
    /// writes it; the runner drops the leading crate segment.
    pub id: &'static str,
    pub interface: &'static Interface<T>,
    pub make: fn() -> T,
    /// The assumptions the stand-in's behaviour rests on (Decision 37): never
    /// evidence; printed on the run lines of every claim using it.
    pub depends_on: &'static [&'static AssumptionDecl],
}

/// A perturbation (Decision 37): a wrong world made from the real value,
/// run in the real tier only, in the claim's process (writer's call 10).
pub struct PerturbationDecl<T: 'static> {
    /// `crate::module::name`, as for [`StandInDecl::id`].
    pub id: &'static str,
    pub interface: &'static Interface<T>,
    /// Builds the perturbed subject from the real value, which it only
    /// reads.
    pub make: fn(&T) -> Result<T, Box<dyn Error>>,
}

/// A wrong world a claim lists in `fails_if`: a stand-in or a perturbation.
/// `&StandInDecl` and `&PerturbationDecl` coerce to `&dyn WrongWorld`; the
/// macros name either as `path::WRONG_WORLD`.
pub trait WrongWorld<T: 'static>: Sync + sealed::Sealed {
    /// Which of the two it is.
    fn kind(&self) -> WrongWorldKind<'_, T>;
}

/// A wrong world's kind.
#[non_exhaustive]
pub enum WrongWorldKind<'a, T: 'static> {
    /// A stand-in: run in the fast tier, and in process in the real tier when
    /// the claim has no faithful stand-in.
    StandIn(&'a StandInDecl<T>),
    /// A perturbation: run in the real tier only.
    Perturbation(&'a PerturbationDecl<T>),
}

mod sealed {
    /// Only nmax's two declarations are wrong worlds.
    pub trait Sealed {}
}

impl<T: 'static> sealed::Sealed for StandInDecl<T> {}
impl<T: 'static> sealed::Sealed for PerturbationDecl<T> {}

impl<T: 'static> WrongWorld<T> for StandInDecl<T> {
    fn kind(&self) -> WrongWorldKind<'_, T> {
        WrongWorldKind::StandIn(self)
    }
}

impl<T: 'static> WrongWorld<T> for PerturbationDecl<T> {
    fn kind(&self) -> WrongWorldKind<'_, T> {
        WrongWorldKind::Perturbation(self)
    }
}

/// A claim: its test (`body`) and its evidence.
pub struct ClaimDecl<T: 'static> {
    /// `crate::module::name`, as for [`StandInDecl::id`].
    pub id: &'static str,
    pub interface: &'static Interface<T>,
    /// Where the test's setup differs from real use, or that it doesn't
    /// (Decision 37, Q69 b): the author's word, printed with the statement.
    pub scope: &'static str,
    /// Which version of the subject the claim is about (Decision 39): a
    /// range (`>=1.2, <2`), `any`, or `exact("…", …)`. The macro parses it;
    /// a hand-built declaration's isn't parsed. Checked in the real tier
    /// against the interface's `version_probe`, when it has one.
    pub version: DeclaredVersion,
    /// The assumptions the claim depends on (Decision 37): never evidence,
    /// no effect on the verdict; printed with the statement.
    pub depends_on: &'static [&'static AssumptionDecl],
    pub control: Option<&'static ClaimDecl<T>>,
    pub faithful: &'static [&'static StandInDecl<T>],
    pub clauses: Clauses<T>,
    pub body: fn(&T),
}

/// A claim's clauses (Decision 37) and the wrong worlds (stand-ins and
/// perturbations) listed under each.
pub enum Clauses<T: 'static> {
    /// `statement = "…"`: one implicit clause, `statement`, which
    /// [`asserting`] asserts; its wrong worlds.
    Statement {
        fails_if: &'static [&'static dyn WrongWorld<T>],
    },
    /// `clauses = [K = "…", …]`: named clauses, which [`clause`] asserts.
    Named(&'static [ClauseDecl<T>]),
}

/// One named clause: its name and text, the clauses it needs (it is exempt
/// from isolation in their wrong worlds, writer's call 3), and its
/// wrong worlds.
pub struct ClauseDecl<T: 'static> {
    pub name: &'static str,
    pub text: &'static str,
    pub needs: &'static [&'static str],
    pub fails_if: &'static [&'static dyn WrongWorld<T>],
}

impl<T> ClaimDecl<T> {
    /// What a red claim's panic prints: its statement, then its scope,
    /// version and each assumption it depends on.
    pub fn header(&self, statement: &str) -> String {
        let version = self.version.to_core().to_string();
        header(statement, self.scope, &version, self.depends_on)
    }

    /// A red claim's panic message: its header, its version field stating
    /// what the version probe came to when `failure` carries the check,
    /// then `failure`.
    pub fn red_text(&self, statement: &str, failure: &Failure) -> String {
        let version = nmax_core::report::version_field(&self.version.to_core(), failure);
        let header = header(statement, self.scope, &version, self.depends_on);
        nmax_core::report::red_text(&header, failure)
    }

    /// Every wrong world with its clause, clause by clause, in declaration
    /// order.
    fn wrong_worlds(&self) -> Vec<(ClauseId, &'static dyn WrongWorld<T>)> {
        match &self.clauses {
            Clauses::Statement { fails_if } => {
                fails_if.iter().map(|w| (implicit_clause(), *w)).collect()
            }
            Clauses::Named(cs) => cs
                .iter()
                .flat_map(|c| c.fails_if.iter().map(|w| (ClauseId::from(c.name), *w)))
                .collect(),
        }
    }

    /// Every wrong-world stand-in, clause by clause, in declaration order; the
    /// perturbations `fails_if` also lists are [`Self::perturbations`].
    pub fn wrong_world_stand_ins(&self) -> Vec<&'static StandInDecl<T>> {
        self.wrong_worlds()
            .into_iter()
            .filter_map(|(_, w)| match w.kind() {
                WrongWorldKind::StandIn(f) => Some(f),
                WrongWorldKind::Perturbation(_) => None,
            })
            .collect()
    }

    /// Every perturbation, clause by clause, in declaration order.
    pub fn perturbations(&self) -> Vec<&'static PerturbationDecl<T>> {
        self.wrong_worlds()
            .into_iter()
            .filter_map(|(_, w)| match w.kind() {
                WrongWorldKind::Perturbation(p) => Some(p),
                WrongWorldKind::StandIn(_) => None,
            })
            .collect()
    }
}

/// The core's texts in Rust's words.
pub(crate) const RUST: &Vocabulary = &Vocabulary::RUST;

/// A statement, then, indented under it, its scope, its version and each
/// assumption it depends on: the core's header.
pub(crate) fn header(
    statement: &str,
    scope: &str,
    version: &str,
    depends_on: &[&AssumptionDecl],
) -> String {
    nmax_core::report::header(statement, scope, version, &dependencies(depends_on))
}

/// The assumptions as the core's plain data, their IDs without the crate.
fn dependencies(depends_on: &[&AssumptionDecl]) -> Vec<Dependency> {
    depends_on
        .iter()
        .map(|a| Dependency {
            id: core_id(a.id).to_owned(),
            statement: a.statement.to_owned(),
        })
        .collect()
}

/// The payload a panic inside [`asserting`] carries out.
struct AssertPanic(Box<dyn Any + Send>);

/// Runs `f`, marking a panic inside it as the test's assertion failing, and
/// passes the panic on: the run ends. In a claim declared with `statement`,
/// it asserts the claim's one clause. In a claim declared with `clauses`,
/// assert with [`clause`] instead: an `asserting` there errors the run.
/// Its caller's `file:line` is the assertion's site (`#[track_caller]`).
#[track_caller]
pub fn asserting<R>(f: impl FnOnce() -> R) -> R {
    let site = Site::of(std::panic::Location::caller());
    let implicit = clause::asserting_starts();
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(r) => {
            if implicit {
                clause::asserting_ends(site, None);
            }
            r
        }
        Err(payload) => {
            if implicit {
                clause::asserting_ends(site, Some(message(payload.as_ref())));
            }
            resume_unwind(Box::new(AssertPanic(payload)))
        }
    }
}

/// `asserting`'s unwinding without its recording: for a `clause` inside a
/// `clause`.
fn assert_raw<R>(f: impl FnOnce() -> R) -> R {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(r) => r,
        Err(payload) => resume_unwind(Box::new(AssertPanic(payload))),
    }
}

/// The claim's clauses' IDs, in declaration order.
pub(crate) fn clause_ids<T>(c: &ClaimDecl<T>) -> Vec<ClauseId> {
    match &c.clauses {
        Clauses::Statement { .. } => vec![implicit_clause()],
        Clauses::Named(cs) => cs.iter().map(|k| ClauseId::from(k.name)).collect(),
    }
}

/// A declaration's or interface's identity for the core's neighbourhood:
/// its static's address.
enum Key<T: 'static> {
    Claim(&'static ClaimDecl<T>),
    StandIn(&'static StandInDecl<T>),
    Perturbation(&'static PerturbationDecl<T>),
    Interface(&'static Interface<T>),
}

impl<T> Clone for Key<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Key<T> {}

impl<T> PartialEq for Key<T> {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Claim(a), Self::Claim(b)) => std::ptr::eq(*a, *b),
            (Self::StandIn(a), Self::StandIn(b)) => std::ptr::eq(*a, *b),
            (Self::Perturbation(a), Self::Perturbation(b)) => std::ptr::eq(*a, *b),
            (Self::Interface(a), Self::Interface(b)) => std::ptr::eq(*a, *b),
            _ => false,
        }
    }
}

fn interface_data<T>(i: &'static Interface<T>) -> nb::Interface<Key<T>> {
    nb::Interface {
        key: Key::Interface(i),
        about: i.about.into(),
    }
}

fn stand_in_data<T>(f: &'static StandInDecl<T>) -> nb::World<Key<T>> {
    nb::World {
        key: Key::StandIn(f),
        id: core_id(f.id).into(),
        interface: interface_data(f.interface),
        depends_on: dependencies(f.depends_on),
    }
}

fn wrong_world_data<T>(w: &'static dyn WrongWorld<T>) -> nb::WrongWorld<Key<T>> {
    match w.kind() {
        WrongWorldKind::StandIn(f) => nb::WrongWorld::StandIn(stand_in_data(f)),
        WrongWorldKind::Perturbation(p) => nb::WrongWorld::Perturbation(nb::World {
            key: Key::Perturbation(p),
            id: core_id(p.id).into(),
            interface: interface_data(p.interface),
            depends_on: Vec::new(),
        }),
    }
}

/// A claim's declaration as the core's plain data.
fn claim_data<T>(c: &'static ClaimDecl<T>) -> nb::ClaimData<Key<T>> {
    let wrong = |ws: &'static [&'static dyn WrongWorld<T>]| {
        ws.iter().map(|w| wrong_world_data(*w)).collect()
    };
    nb::ClaimData {
        key: Key::Claim(c),
        id: core_id(c.id).into(),
        interface: interface_data(c.interface),
        control: c.control.map(|k| ClaimId::from(core_id(k.id))),
        faithful: c.faithful.iter().map(|f| stand_in_data(f)).collect(),
        form: match &c.clauses {
            Clauses::Statement { fails_if } => nb::Form::Statement {
                fails_if: wrong(fails_if),
            },
            Clauses::Named(cs) => nb::Form::Named(
                cs.iter()
                    .map(|k| nb::NamedClause {
                        name: k.name.into(),
                        needs: k.needs.iter().map(|j| (*j).into()).collect(),
                        fails_if: wrong(k.fails_if),
                    })
                    .collect(),
            ),
        },
    }
}

/// The claim, its control, the stand-ins and perturbations either names, and an
/// unreachable stand-in per interface any of them uses (the core's neighbourhood);
/// and the stand-ins and perturbations, to run them by ID.
fn neighbourhood<T>(
    data: &nb::ClaimData<Key<T>>,
    claim: &'static ClaimDecl<T>,
) -> (Model, Worlds<T>) {
    let control = claim.control.map(claim_data);
    let n = nb::neighbourhood(data, control.as_ref());
    let worlds = Worlds {
        stand_ins: n
            .stand_ins
            .iter()
            .filter_map(|k| match k {
                Key::StandIn(f) => Some(*f),
                _ => None,
            })
            .collect(),
        perturbations: n
            .perturbations
            .iter()
            .filter_map(|k| match k {
                Key::Perturbation(p) => Some(*p),
                _ => None,
            })
            .collect(),
        depends_on: n.depends_on,
    };
    (n.model, worlds)
}

/// The stand-ins and perturbations a claim's runs use, and the stand-ins'
/// dependencies.
struct Worlds<T: 'static> {
    stand_ins: Vec<&'static StandInDecl<T>>,
    perturbations: Vec<&'static PerturbationDecl<T>>,
    depends_on: Vec<(WorldId, Vec<Dependency>)>,
}

fn message(payload: &(dyn Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_owned()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else if let Some(AssertPanic(inner)) = payload.downcast_ref::<AssertPanic>() {
        message(inner.as_ref())
    } else {
        "a panic with no message".to_owned()
    }
}

/// Runs `claim`'s body on `value` quietly, under a record of its own;
/// what it recorded, and where its ending panic happened. A panic that
/// reaches the runner fails the implicit clause if it is an assertion's,
/// in a claim declared with `statement`; else it errors the run (in a
/// claim with clauses, an assertion's too: one passed on from a spawned
/// thread names no clause).
fn run_body<T>(claim: &ClaimDecl<T>, value: &T) -> (Ran<Site>, Caught) {
    let ((r, kept), mut active) = with_record(Active::new(claim), || {
        quietly(|| catch_unwind(AssertUnwindSafe(|| (claim.body)(value))))
    });
    let ending = match r {
        Ok(()) => Caught::default(),
        Err(p) => {
            let m = message(p.as_ref());
            let at = caught(&kept, &m);
            if !p.is::<AssertPanic>() {
                // A refused `clause` flagged its own cause before panicking.
                if !active.run.errors().contains(&m) {
                    active.error(Errored::Ended(&m).cause(RUST));
                }
            } else if active.is_named() {
                active.error(format!(
                    "an assertion outside nmax::clause reached the runner (passed on from a \
                     spawned thread?): {m}"
                ));
            } else {
                active.note(&implicit_clause(), None, Some((m, None)));
            }
            at
        }
    };
    active.run.fill_places(|m| caught(&kept, m).at);
    (clause::ran(claim, active), ending)
}

/// Drops `value` quietly; a panicking `Drop` gives its message.
fn drop_value<T>(value: T) -> Option<(String, Caught)> {
    let (r, kept) = quietly(|| catch_unwind(AssertUnwindSafe(move || drop(value))));
    r.err().map(|p| {
        let m = message(p.as_ref());
        let at = caught(&kept, &m);
        (m, at)
    })
}

/// Calls a factory quietly; a panic or an `Err` is its cause.
fn make<T>(factory: impl FnOnce() -> Result<T, String>) -> (Result<T, String>, Caught) {
    let (r, kept) = quietly(|| catch_unwind(AssertUnwindSafe(factory)));
    match r {
        Ok(r) => (r, Caught::default()),
        Err(p) => {
            let m = message(p.as_ref());
            let at = caught(&kept, &m);
            (Err(NoRow::FactoryEnded(&m).cause(RUST)), at)
        }
    }
}

/// What a run came to: a record, or no row and why.
type RunResult = Result<Ran<Site>, String>;

/// A run, what it came to, and where it last panicked.
type Done = Judging<Site>;

/// `run`, what it came to, and where it last panicked.
fn done(run: &RunId, result: RunResult, caught: Caught) -> Done {
    Judging {
        run: run.clone(),
        result,
        at: caught.at,
        backtrace: caught.backtrace,
    }
}

fn announce(claim: &str, run: &RunId) {
    eprintln!("{}", nmax_core::report::announce(claim, run));
}

/// The later of two steps' panics: a run reports where it last panicked.
fn later(first: Caught, then: Caught) -> Caught {
    if then.at.is_some() { then } else { first }
}

/// The fast tier: each run on a fresh value.
fn run_fast<T>(claim: &ClaimDecl<T>, stand_ins: &[&StandInDecl<T>], runs: &[RunId]) -> Vec<Done> {
    runs.iter()
        .map(|run| {
            announce(core_id(claim.id), run);
            let (ran, caught) = match run {
                RunId::Faithful(g) | RunId::WrongWorld(g) => {
                    run_on(claim, find_stand_in(stand_ins, g))
                }
                RunId::Unreachable(_) => run_on(claim, claim.interface.unreachable),
                RunId::Control(_) | RunId::Real | RunId::InProcess(_) | RunId::Perturbation(_) => {
                    unreachable!("plan: no real-tier run in the fast tier")
                }
            };
            done(run, ran, caught)
        })
        .collect()
}

/// The planned stand-in `g`'s factory, among the neighbourhood's.
fn find_stand_in<T>(stand_ins: &[&StandInDecl<T>], g: &nmax_core::WorldId) -> fn() -> T {
    stand_ins
        .iter()
        .find(|f| core_id(f.id) == g.as_str())
        .expect("a planned stand-in is in the neighbourhood")
        .make
}

/// A run on a fresh value `factory` makes: the body, then the drop. A
/// factory failure or a panicking drop leaves no row.
fn run_on<T>(claim: &ClaimDecl<T>, factory: fn() -> T) -> (RunResult, Caught) {
    run_made(claim, || Ok(factory()))
}

/// A run on the value `factory` makes, or no row with its cause: the body,
/// then the drop. A panicking drop leaves no row.
fn run_made<T>(
    claim: &ClaimDecl<T>,
    factory: impl FnOnce() -> Result<T, String>,
) -> (RunResult, Caught) {
    let (value, made) = make(factory);
    match value {
        Err(cause) => (Err(cause), made),
        Ok(v) => {
            let (ran, ran_caught) = run_body(claim, &v);
            match drop_value(v) {
                Some((m, dropped)) => (
                    Err(real_tier::spoiled(&Ok(ran), &m, RUST)),
                    later(ran_caught, dropped),
                ),
                None => (Ok(ran), ran_caught),
            }
        }
    }
}

/// What the interface's version probe gives on the real value `value`
/// (Decision 43): its answer, or its `Err`'s text or its panic's message
/// and place, caught as a factory's are.
fn probe_version<T>(probe: VersionProbe<T>, value: &T) -> Observed {
    let (r, kept) = quietly(|| catch_unwind(AssertUnwindSafe(|| probe(value))));
    match r {
        Ok(Ok(answer)) => Observed::Answered(answer),
        Ok(Err(e)) => Observed::Failed {
            cause: e.to_string(),
            at: None,
        },
        Err(p) => {
            let m = message(p.as_ref());
            let at = caught(&kept, &m).at;
            Observed::Failed { cause: m, at }
        }
    }
}

/// The real tier: one real value; its version probe, if the interface has
/// one (never on a perturbation's value); the control first, then the
/// claim only if the control passed; then each perturbation, on a value its
/// factory makes from the real one (Decision 37); then, for a claim with no
/// faithful stand-in, each wrong-world stand-in in this process (Decision 33); all
/// while the real value is still alive, whatever the control, the real run
/// and the version check gave. Each perturbed or stand-in value is dropped
/// before the next run. The real value's panicking drop spoils only the
/// runs that used it.
fn run_real_tier<T>(
    claim: &ClaimDecl<T>,
    worlds: &Worlds<T>,
    runs: &[RunId],
) -> (Vec<Done>, Observed) {
    let probe = claim.interface.version_probe;
    let (real, made) = make(|| {
        (claim.interface.real)().map_err(|e| NoRow::RealFailed(&e.to_string()).cause(RUST))
    });
    let value = match real {
        Ok(v) => v,
        Err(cause) => {
            let done = real_tier::without_real_value(
                runs,
                &cause,
                made.at.as_deref(),
                made.backtrace.as_deref(),
                RUST,
            );
            return (done, probe.map_or(Observed::NoProbe, |_| Observed::NotRun));
        }
    };
    let observed = probe.map_or(Observed::NoProbe, |p| probe_version(p, &value));
    let mut out: Vec<Done> = Vec::new();
    for run in runs {
        if let Some(cause) = real_tier::skipped(run, &out, RUST) {
            out.push(done(run, Err(cause), Caught::default()));
            continue;
        }
        announce(core_id(claim.id), run);
        let (ran, caught) = match run {
            RunId::Control(_) => {
                let control = claim.control.expect("plan: a control run has a control");
                let (ran, caught) = run_body(control, &value);
                (Ok(ran), caught)
            }
            RunId::Real => {
                let (ran, caught) = run_body(claim, &value);
                (Ok(ran), caught)
            }
            RunId::InProcess(g) => run_on(claim, find_stand_in(&worlds.stand_ins, g)),
            RunId::Perturbation(g) => {
                let p = worlds
                    .perturbations
                    .iter()
                    .find(|p| core_id(p.id) == g.as_str())
                    .expect("a planned perturbation is in the neighbourhood");
                run_made(claim, || {
                    (p.make)(&value).map_err(|e| NoRow::FactoryFailed(&e.to_string()).cause(RUST))
                })
            }
            RunId::Faithful(_) | RunId::WrongWorld(_) | RunId::Unreachable(_) => {
                unreachable!("plan: no fast run in the real tier")
            }
        };
        out.push(done(run, ran, caught));
    }
    let done = match drop_value(value) {
        Some((m, dropped)) => real_tier::after_real_value_end(
            out,
            &m,
            dropped.at.as_deref(),
            dropped.backtrace.as_deref(),
            RUST,
        ),
        None => out,
    };
    (done, observed)
}

/// Runs `claim`'s test in `tier` and judges it.
pub fn run_claim<T>(claim: &'static ClaimDecl<T>, tier: Tier) -> Result<(), Failure> {
    let data = claim_data(claim);
    let (model, worlds) = neighbourhood(&data, claim);
    let errs: Vec<ValidationError> = validate_claim(&model, &data.id);
    if !errs.is_empty() {
        return Err(Failure::Invalid(errs));
    }
    let core = nb::claim_of(&data);
    let runs = plan(&core, tier);
    if tier == Tier::Fast {
        for note in fast_tier_notes(&core) {
            eprintln!("{note}");
        }
    }
    let (results, observed) = match tier {
        Tier::Fast => (run_fast(claim, &worlds.stand_ins, &runs), None),
        Tier::Real => {
            let (done, observed) = run_real_tier(claim, &worlds, &runs);
            (done, Some(observed))
        }
    };
    let judged = judge(&core, tier, &results, &worlds.depends_on, RUST);
    let check =
        observed.map(|o| version::check(claim.interface.about, &claim.version.to_core(), o));
    if let Some(note) = check.as_ref().and_then(|c| c.note(core_id(claim.id))) {
        eprintln!("{note}");
    }
    eprintln!("{}", judged.block);
    for note in &judged.site_notes {
        eprintln!("{note}");
    }
    match check {
        Some(check) => real_tier::join(judged.verdict, check),
        None => judged.verdict.map_err(Failure::Red),
    }
}
