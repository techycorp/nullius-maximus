//! Claims whose evidence doesn't hold. `scripts/negative-check` runs each
//! test alone and requires it to fail with output containing these lines
//! (`expect: <test> | <line>`) and none of the `never:` lines, and the
//! green one to pass.
//!
//! expect: red::wrong_passes::nmax_fast | an impossible address returns ZERO_RESULTS
//! expect: red::wrong_passes::nmax_fast | wrong-world stand-in red::faithful_too: needs an assertion failure, got a pass
//! expect: red::control_fails::nmax_real | a claim whose control fails on the real system
//! expect: red::control_fails::nmax_real | control red::bad_control: needs a pass, got an assertion failure
//! expect: red::control_fails::nmax_real | the real system: needs a pass, didn't run (skipped: the control failed)
//! expect: red::real_errs::nmax_real | a claim whose real system can't be reached
//! expect: red::real_errs::nmax_real | the real system: needs a pass, didn't run (real() failed: no credentials)
//! expect: red::version_outside::nmax_real | a claim whose subject's version moved on
//! expect: red::version_outside::nmax_real |   version: =2.1.339 (toy:probed is 2.1.340)
//! expect: red::version_outside::nmax_real | the version check failed:
//! expect: red::version_outside::nmax_real |   toy:probed is 2.1.340, the claim says =2.1.339: read the changelog, then update the claim's version
//! never: red::version_outside::nmax_real | the claim's evidence doesn't hold
//! expect: red::version_probe_fails::nmax_real | a claim whose subject's version probe fails
//! expect: red::version_probe_fails::nmax_real |   version: >=1 (its version probe failed)
//! expect: red::version_probe_fails::nmax_real | the version check failed:
//! expect: red::version_probe_fails::nmax_real |   toy:probe-fails's version probe failed (no such file)
//! never: red::version_probe_fails::nmax_real | the claim's evidence doesn't hold
//! expect: red::cross::nmax_fast | a claim naming a stand-in of another interface
//! expect: red::cross::nmax_fast | about_via_faithful: stand-in red::faithful_unreached in claim red::cross's faithful has another about
//! expect: red::noisy::nmax_fast | faithful stand-in red::down: needs a pass, got an error (panicked: connection refused) at crates/nmax-negative/src/toy.rs:
//! expect: red::noisy::nmax_fast |   faithful stand-in red::down: an error at crates/nmax-negative/src/toy.rs:
//! expect: red::careless::nmax_fast | ZERO: an impossible address returns ZERO_RESULTS
//! expect: red::careless::nmax_fast | KNOWN: a known address returns OK
//! expect: red::careless::nmax_fast | wrong-world stand-in red::denied (for clause ZERO), clause KNOWN: needs a pass, got an assertion failure at crates/nmax-negative/src/red.rs:
//! expect: red::careless::nmax_fast |   wrong-world stand-in red::denied: an assertion failure
//! expect: red::careless::nmax_fast |     clause ZERO: failed at crates/nmax-negative/src/red.rs:
//! expect: red::careless::nmax_fast |     clause KNOWN: failed at crates/nmax-negative/src/red.rs:
//! expect: red::unreached::nmax_fast | faithful stand-in red::faithful, clause KNOWN: needs a pass, got not reached
//! expect: red::unreached::nmax_fast |     clause ZERO: passed
//! expect: red::unreached::nmax_fast |     clause KNOWN: not reached
//! expect: red::unreached::nmax_fast |   faithful stand-in red::faithful: a clause not reached
//! never: red::unreached::nmax_fast | got an error
//! expect: red::lively_unreachable::nmax_fast | unreachable stand-in of toy:lively: needs an assertion failure or an error, got a pass
//! expect: red::cross_perturbed::nmax_fast | a claim naming a perturbation of another interface
//! expect: red::cross_perturbed::nmax_fast | about_via_perturb: perturbation red::other_about in claim red::cross_perturbed's perturbs has another about
//! expect: red::depends::nmax_fast | a red claim that depends on an assumption
//! expect: red::depends::nmax_fast |   scope: the toy geocoder in this process: no real subject
//! expect: red::depends::nmax_fast |   version: >=1.2, <2
//! expect: red::depends::nmax_fast |   depends on assumption assumptions::quota_error: quota exhaustion returns OVER_QUERY_LIMIT
//! expect: red::depends::nmax_fast |   wrong-world stand-in red::faithful_too: needs an assertion failure, got a pass
//! expect: red::depends::nmax_fast |     depends on assumption assumptions::retry_after: a 429 carries Retry-After in seconds
//! never: red::depends::nmax_fast | verified by
//! never: red::depends::nmax_fast | proven by
//! green: red::green::nmax_fast
//! quiet: red::noisy::nmax_fast

use crate::assumptions::{quota_error, retry_after};
use crate::toy::{GEO, Geo, Kind};
use nmax::{Clause, asserting, claim, clause, stand_in};

#[stand_in(GEO)]
fn faithful() -> Geo {
    Geo::new(Kind::Faithful)
}

/// Answers like the real one: as a wrong-world stand-in it passes.
#[stand_in(GEO)]
fn faithful_too() -> Geo {
    Geo::new(Kind::Faithful)
}

#[stand_in(GEO)]
fn denied() -> Geo {
    Geo::new(Kind::Denied)
}

#[stand_in(GEO)]
fn always_ok() -> Geo {
    Geo::new(Kind::AlwaysOk)
}

/// A stand-in that depends on an assumption: every claim using it prints
/// the dependency on its runs.
#[stand_in(GEO, depends_on = [retry_after])]
fn denied_assumed() -> Geo {
    Geo::new(Kind::Denied)
}

/// Unreachable: the probe panics, an error inside the run.
#[stand_in(GEO)]
fn down() -> Geo {
    Geo::new(Kind::Down)
}

fn zero_results(g: &Geo) {
    let status = g.geocode("nowhere");
    asserting(|| assert_eq!(status, "ZERO_RESULTS"));
}

#[claim(GEO,
    statement = "an impossible address returns ZERO_RESULTS",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [faithful],
    fails_if = [denied, faithful_too])]
fn wrong_passes(g: &Geo) {
    zero_results(g);
}

/// The green control: `depends_on` on a claim and on a stand-in compiles
/// and changes no verdict.
#[claim(GEO,
    statement = "the same claim, with honest stand-ins",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    depends_on = [quota_error],
    control = none,
    faithful = [faithful],
    fails_if = [denied_assumed, always_ok])]
fn green(g: &Geo) {
    zero_results(g);
}

/// Red: a wrong-world stand-in passes. Its panic prints its scope, version and
/// dependency under the statement; the stand-in's run line, the stand-in's.
#[claim(GEO,
    statement = "a red claim that depends on an assumption",
    scope = "the toy geocoder in this process: no real subject",
    version = ">=1.2, <2",
    depends_on = [quota_error],
    control = none,
    faithful = [faithful],
    fails_if = [denied_assumed, faithful_too])]
fn depends(g: &Geo) {
    zero_results(g);
}

/// Each run panics twice (one panic the body catches itself, then the
/// faithful stand-in's error, the wrong-world stand-in's assertion failure or the
/// unreachable stand-in's error); run alone, its
/// output has one block of runs and one panic line, the verdict's
/// (`quiet:` in `scripts/negative-check`).
#[claim(GEO,
    statement = "a claim whose faithful stand-in errors",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [down],
    fails_if = [denied])]
fn noisy(g: &Geo) {
    let _ = std::panic::catch_unwind(|| panic!("caught inside the body"));
    zero_results(g);
}

#[claim(GEO,
    statement = "a control that fails on the real system",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [faithful],
    fails_if = [always_ok])]
fn bad_control(g: &Geo) {
    let status = g.geocode("nowhere");
    asserting(|| assert_eq!(status, "OK"));
}

#[claim(GEO,
    statement = "a claim whose control fails on the real system",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = bad_control,
    faithful = [faithful],
    fails_if = [always_ok])]
fn control_fails(g: &Geo) {
    zero_results(g);
}

nmax::interface! {
    NO_CREDS: Geo,
    about = "toy:no-credentials",
    real = || Err("no credentials".into()),
    unreachable = || Geo::new(Kind::Down),
}

#[stand_in(NO_CREDS)]
fn faithful_unreached() -> Geo {
    Geo::new(Kind::Faithful)
}

#[stand_in(NO_CREDS)]
fn always_ok_unreached() -> Geo {
    Geo::new(Kind::AlwaysOk)
}

#[claim(NO_CREDS,
    statement = "a claim whose real system can't be reached",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [faithful_unreached],
    fails_if = [always_ok_unreached])]
fn real_errs(g: &Geo) {
    zero_results(g);
}

nmax::interface! {
    PROBED: Geo,
    about = "toy:probed",
    real = || Ok(Geo::new(Kind::Faithful)),
    unreachable = || Geo::new(Kind::Down),
    version_probe = |_: &Geo| Ok("2.1.340".to_owned()),
}

#[stand_in(PROBED)]
fn probed_faithful() -> Geo {
    Geo::new(Kind::Faithful)
}

#[stand_in(PROBED)]
fn probed_always_ok() -> Geo {
    Geo::new(Kind::AlwaysOk)
}

/// The evidence holds; the probe answers a version outside the claim's.
#[claim(PROBED,
    statement = "a claim whose subject's version moved on",
    scope = "a toy subject in this test process: no real subject",
    version = "=2.1.339",
    control = none,
    faithful = [probed_faithful],
    fails_if = [probed_always_ok])]
fn version_outside(g: &Geo) {
    zero_results(g);
}

nmax::interface! {
    PROBE_FAILS: Geo,
    about = "toy:probe-fails",
    real = || Ok(Geo::new(Kind::Faithful)),
    unreachable = || Geo::new(Kind::Down),
    version_probe = |_: &Geo| Err("no such file".into()),
}

#[stand_in(PROBE_FAILS)]
fn probe_fails_faithful() -> Geo {
    Geo::new(Kind::Faithful)
}

#[stand_in(PROBE_FAILS)]
fn probe_fails_always_ok() -> Geo {
    Geo::new(Kind::AlwaysOk)
}

/// The evidence holds; the probe fails.
#[claim(PROBE_FAILS,
    statement = "a claim whose subject's version probe fails",
    scope = "a toy subject in this test process: no real subject",
    version = ">=1",
    control = none,
    faithful = [probe_fails_faithful],
    fails_if = [probe_fails_always_ok])]
fn version_probe_fails(g: &Geo) {
    zero_results(g);
}

#[claim(GEO,
    statement = "a claim naming a stand-in of another interface",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [faithful_unreached],
    fails_if = [always_ok])]
fn cross(g: &Geo) {
    zero_results(g);
}

/// Of the same type as GEO's values, but another interface's `about`.
#[nmax::perturbation(NO_CREDS)]
fn other_about(_: &Geo) -> Result<Geo, Box<dyn std::error::Error>> {
    Ok(Geo::new(Kind::AlwaysOk))
}

#[claim(GEO,
    statement = "a claim naming a perturbation of another interface",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [faithful],
    fails_if = [denied, other_about])]
fn cross_perturbed(g: &Geo) {
    zero_results(g);
}

#[stand_in(GEO)]
fn always_zero() -> Geo {
    Geo::new(Kind::AlwaysZero)
}

/// ZERO: the impossible address; KNOWN: a known one.
fn both(g: &Geo, zero: Clause, known: Clause) {
    let (nowhere, known_status) = (g.geocode("nowhere"), g.geocode("1600 Amphitheatre Parkway"));
    clause(zero, || assert_eq!(nowhere, "ZERO_RESULTS"));
    clause(known, || assert_eq!(known_status, "OK"));
}

/// `denied` breaks both clauses, filed under ZERO: isolation names KNOWN.
#[claim(GEO,
    clauses = [
        ZERO = "an impossible address returns ZERO_RESULTS",
        KNOWN = "a known address returns OK",
    ],
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [faithful],
    fails_if = [ZERO: [denied], KNOWN: [always_zero]])]
fn careless(g: &Geo) {
    both(g, ZERO, KNOWN);
}

/// KNOWN is never asserted.
#[claim(GEO,
    clauses = [
        ZERO = "an impossible address returns ZERO_RESULTS",
        KNOWN = "a known address returns OK",
    ],
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [faithful],
    fails_if = [ZERO: [always_ok], KNOWN: [always_zero]])]
fn unreached(g: &Geo) {
    let nowhere = g.geocode("nowhere");
    clause(ZERO, || assert_eq!(nowhere, "ZERO_RESULTS"));
}

nmax::interface! {
    LIVELY: Geo,
    about = "toy:lively",
    real = || Ok(Geo::new(Kind::Faithful)),
    unreachable = || Geo::new(Kind::Faithful),
}

#[stand_in(LIVELY)]
fn lively_faithful() -> Geo {
    Geo::new(Kind::Faithful)
}

#[stand_in(LIVELY)]
fn lively_always_ok() -> Geo {
    Geo::new(Kind::AlwaysOk)
}

#[stand_in(LIVELY)]
fn lively_always_zero() -> Geo {
    Geo::new(Kind::AlwaysZero)
}

/// The unreachable stand-in passes every clause.
#[claim(LIVELY,
    clauses = [
        ZERO = "an impossible address returns ZERO_RESULTS",
        KNOWN = "a known address returns OK",
    ],
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [lively_faithful],
    fails_if = [ZERO: [lively_always_ok], KNOWN: [lively_always_zero]])]
fn lively_unreachable(g: &Geo) {
    both(g, ZERO, KNOWN);
}

nmax::source!(
    a_source,
    about = "github:tokio-rs/tokio",
    statement = "a source claim: no wrong-world or unreachable runs",
    scope = "tokio's source at one commit, quoted as an example",
    version = exact("d64421a1fcd56d17b6a6347935246fbd22052b74"),
    sources = [(
        url = "https://github.com/tokio-rs/tokio/blob/d64421a1fcd56d17b6a6347935246fbd22052b74/tokio/src/sync/oneshot.rs",
        quote = "The `Sender` handle is used by the producer to send the value."
    )],
);

/// Hand-written tests named as nmax's generated tests were before Q64: listed,
/// and not counted as claims by `::nmax_fast` / `::nmax_real`.
mod decoy {
    #[test]
    fn fast() {}

    #[test]
    fn real() {}
}
