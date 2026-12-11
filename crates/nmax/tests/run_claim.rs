//! `run_claim` over hand-built declarations of a toy geocoder. Each test has
//! its own statics and counters: libtest runs tests in parallel.

use std::collections::BTreeSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

use nmax::{
    ClaimDecl, Clauses, Failure, Interface, Outcome, Reason, Red, RunId, StandInDecl, Tier,
    ValidationError,
};
use nmax::{asserting, run_claim};

/// The answer a geocoder gives an impossible address, and what the test
/// bodies saw.
struct Geo {
    answer: &'static str,
    log: Mutex<Vec<&'static str>>,
}

fn geo(answer: &'static str) -> Geo {
    Geo {
        answer,
        log: Mutex::new(Vec::new()),
    }
}

fn faithful() -> Geo {
    geo("ZERO_RESULTS")
}
fn always_ok() -> Geo {
    geo("OK")
}
fn refusing() -> Geo {
    geo("")
}
fn real_faithful() -> Result<Geo, Box<dyn std::error::Error>> {
    Ok(faithful())
}

/// The claim's test: the probe outside `asserting`, the assertion inside.
fn zero_results(g: &Geo) {
    let answer = g.answer;
    asserting(|| assert_eq!(answer, "ZERO_RESULTS"));
}

fn run(run: RunId, got: Option<Outcome>, cause: Option<&str>) -> Red {
    Red {
        reason: Reason::Run {
            run,
            clause: None,
            got,
        },
        got_shown: None,
        cause: cause.map(str::to_owned),
        at: None,
    }
}

/// The reds, without where each run panicked (`located` checks that).
fn reds(r: Result<(), Failure>) -> Vec<Red> {
    match r {
        Err(Failure::Red(reds)) => reds.into_iter().map(|r| Red { at: None, ..r }).collect(),
        other => panic!("expected red, got {other:?}"),
    }
}

/// Each broken rule, as the failure prints it.
fn invalid(r: Result<(), Failure>) -> BTreeSet<String> {
    match r {
        Err(f @ Failure::Invalid(_)) => f
            .to_string()
            .lines()
            .skip(1)
            .map(|l| l.trim_start().to_owned())
            .collect(),
        other => panic!("expected invalid, got {other:?}"),
    }
}

use Outcome::{AssertFail, Error, Pass};

mod green_fast {
    use super::*;
    pub static MAKES: AtomicUsize = AtomicUsize::new(0);
    pub static CONTROL_RUNS: AtomicUsize = AtomicUsize::new(0);
    pub static CLAIM_RUNS: AtomicUsize = AtomicUsize::new(0);
    fn control_body(g: &Geo) {
        CONTROL_RUNS.fetch_add(1, SeqCst);
        fresh_zero_results(g);
    }
    fn claim_body(g: &Geo) {
        CLAIM_RUNS.fetch_add(1, SeqCst);
        fresh_zero_results(g);
    }
    fn counted_faithful() -> Geo {
        MAKES.fetch_add(1, SeqCst);
        faithful()
    }
    fn counted_always_ok() -> Geo {
        MAKES.fetch_add(1, SeqCst);
        always_ok()
    }
    /// Fails with an error if a value carried a write over from another run.
    fn fresh_zero_results(g: &Geo) {
        let mut log = g.log.lock().unwrap();
        assert!(log.is_empty(), "a value was reused");
        log.push("ran");
        drop(log);
        zero_results(g);
    }
    pub static GEO: Interface<Geo> = Interface {
        about: "geo",
        real: real_faithful,
        unreachable: refusing,
        version_probe: None,
        block_on: None,
    };
    pub static OK: StandInDecl<Geo> = StandInDecl {
        id: "faithful",
        interface: &GEO,
        make: counted_faithful,
        depends_on: &[],
    };
    pub static BAD: StandInDecl<Geo> = StandInDecl {
        id: "always_ok",
        interface: &GEO,
        make: counted_always_ok,
        depends_on: &[],
    };
    pub static K: ClaimDecl<Geo> = ClaimDecl {
        id: "control",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[&OK],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body: control_body,
    };
    pub static C: ClaimDecl<Geo> = ClaimDecl {
        id: "claim",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: Some(&K),
        faithful: &[&OK, &OK],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body: claim_body,
    };
}

#[test]
fn a_green_claim_runs_each_fast_run_on_a_fresh_value() {
    assert_eq!(run_claim(&green_fast::C, Tier::Fast), Ok(()));
    assert_eq!(
        green_fast::MAKES.load(SeqCst),
        2,
        "one value per planned run"
    );
    assert_eq!(green_fast::CLAIM_RUNS.load(SeqCst), 2);
    assert_eq!(
        green_fast::CONTROL_RUNS.load(SeqCst),
        0,
        "the fast tier doesn't run the control"
    );
}

mod green_real_tier {
    use super::*;
    pub static REALS: AtomicUsize = AtomicUsize::new(0);
    pub static CONTROL_RUNS: AtomicUsize = AtomicUsize::new(0);
    pub static CLAIM_RUNS: AtomicUsize = AtomicUsize::new(0);
    fn counted_real() -> Result<Geo, Box<dyn std::error::Error>> {
        REALS.fetch_add(1, SeqCst);
        real_faithful()
    }
    fn control_body(g: &Geo) {
        CONTROL_RUNS.fetch_add(1, SeqCst);
        g.log.lock().unwrap().push("control");
        zero_results(g);
    }
    /// Errors unless the control ran first, on this same value.
    fn claim_body(g: &Geo) {
        CLAIM_RUNS.fetch_add(1, SeqCst);
        assert_eq!(*g.log.lock().unwrap(), ["control"]);
        zero_results(g);
    }
    pub static GEO: Interface<Geo> = Interface {
        about: "geo",
        real: counted_real,
        unreachable: refusing,
        version_probe: None,
        block_on: None,
    };
    static OK: StandInDecl<Geo> = StandInDecl {
        id: "faithful",
        interface: &GEO,
        make: faithful,
        depends_on: &[],
    };
    static BAD: StandInDecl<Geo> = StandInDecl {
        id: "always_ok",
        interface: &GEO,
        make: always_ok,
        depends_on: &[],
    };
    static K: ClaimDecl<Geo> = ClaimDecl {
        id: "control",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[&OK],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body: control_body,
    };
    pub static C: ClaimDecl<Geo> = ClaimDecl {
        id: "claim",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: Some(&K),
        faithful: &[&OK],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body: claim_body,
    };
}

#[test]
fn the_real_tier_runs_control_then_claim_on_one_real_value() {
    assert_eq!(run_claim(&green_real_tier::C, Tier::Real), Ok(()));
    assert_eq!(green_real_tier::REALS.load(SeqCst), 1);
    assert_eq!(green_real_tier::CONTROL_RUNS.load(SeqCst), 1);
    assert_eq!(green_real_tier::CLAIM_RUNS.load(SeqCst), 1);
}

/// One control-none claim over `GEO`, with bodies and factories to vary.
macro_rules! single {
    ($m:ident, body = $body:expr, ok = $ok:expr, bad = $bad:expr, unreachable = $unreachable:expr, real = $real:expr) => {
        mod $m {
            use super::*;
            static GEO: Interface<Geo> = Interface {
                about: "geo",
                real: $real,
                unreachable: $unreachable,
                version_probe: None,
                block_on: None,
            };
            static OK: StandInDecl<Geo> = StandInDecl {
                id: "faithful",
                interface: &GEO,
                make: $ok,
                depends_on: &[],
            };
            static BAD: StandInDecl<Geo> = StandInDecl {
                id: "wrong",
                interface: &GEO,
                make: $bad,
                depends_on: &[],
            };
            pub static C: ClaimDecl<Geo> = ClaimDecl {
                id: "claim",
                interface: &GEO,
                scope: "a toy subject in this test process",
                version: nmax::DeclaredVersion::Any,
                depends_on: &[],
                control: None,
                faithful: &[&OK],
                clauses: Clauses::Statement { fails_if: &[&BAD] },
                body: $body,
            };
        }
    };
}

single!(
    wrong_passes,
    body = zero_results,
    ok = faithful,
    bad = faithful,
    unreachable = refusing,
    real = real_faithful
);

#[test]
fn a_wrong_world_stand_in_the_test_passes_on_is_red() {
    assert_eq!(
        reds(run_claim(&wrong_passes::C, Tier::Fast)),
        [run(RunId::WrongWorld("wrong".into()), Some(Pass), None)]
    );
}

fn probe_crashes_on_ok(g: &Geo) {
    if g.answer == "OK" {
        panic!("probe crashed");
    }
    zero_results(g);
}

single!(
    wrong_errors,
    body = probe_crashes_on_ok,
    ok = faithful,
    bad = always_ok,
    unreachable = refusing,
    real = real_faithful
);

#[test]
fn a_panic_outside_asserting_is_an_error_not_the_assertion_failure() {
    assert_eq!(
        reds(run_claim(&wrong_errors::C, Tier::Fast)),
        [run(
            RunId::WrongWorld("wrong".into()),
            Some(Error),
            Some("panicked: probe crashed")
        )]
    );
}

single!(
    unreachable_passes,
    body = zero_results,
    ok = faithful,
    bad = always_ok,
    unreachable = faithful,
    real = real_faithful
);

#[test]
fn an_unreachable_stand_in_the_test_passes_on_is_red() {
    assert_eq!(
        reds(run_claim(&unreachable_passes::C, Tier::Fast)),
        [run(RunId::Unreachable("geo".into()), Some(Pass), None)]
    );
}

mod control_fails {
    use super::*;
    pub static CLAIM_RUNS: AtomicUsize = AtomicUsize::new(0);
    fn control_body(_: &Geo) {
        asserting(|| assert_eq!(1, 2, "control's assertion"));
    }
    fn claim_body(g: &Geo) {
        CLAIM_RUNS.fetch_add(1, SeqCst);
        zero_results(g);
    }
    static GEO: Interface<Geo> = Interface {
        about: "geo",
        real: real_faithful,
        unreachable: refusing,
        version_probe: None,
        block_on: None,
    };
    static OK: StandInDecl<Geo> = StandInDecl {
        id: "faithful",
        interface: &GEO,
        make: faithful,
        depends_on: &[],
    };
    static BAD: StandInDecl<Geo> = StandInDecl {
        id: "wrong",
        interface: &GEO,
        make: always_ok,
        depends_on: &[],
    };
    static K: ClaimDecl<Geo> = ClaimDecl {
        id: "control",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[&OK],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body: control_body,
    };
    pub static C: ClaimDecl<Geo> = ClaimDecl {
        id: "claim",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: Some(&K),
        faithful: &[&OK],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body: claim_body,
    };
}

#[test]
fn a_failing_control_skips_the_claim_and_both_are_reasons() {
    let r = reds(run_claim(&control_fails::C, Tier::Real));
    assert_eq!(r.len(), 2, "{r:?}");
    assert_eq!(
        r[0].reason,
        Reason::Run {
            clause: None,
            run: RunId::Control("control".into()),
            got: Some(AssertFail)
        }
    );
    assert!(
        r[0].cause
            .as_deref()
            .unwrap()
            .contains("control's assertion"),
        "{r:?}"
    );
    assert_eq!(
        r[1],
        run(RunId::Real, None, Some("skipped: the control failed"))
    );
    assert_eq!(control_fails::CLAIM_RUNS.load(SeqCst), 0);
}

mod real_fails {
    use super::*;
    pub static RUNS: AtomicUsize = AtomicUsize::new(0);
    fn body(g: &Geo) {
        RUNS.fetch_add(1, SeqCst);
        zero_results(g);
    }
    fn unreachable_real() -> Result<Geo, Box<dyn std::error::Error>> {
        Err("no credentials".into())
    }
    static GEO: Interface<Geo> = Interface {
        about: "geo",
        real: unreachable_real,
        unreachable: refusing,
        version_probe: None,
        block_on: None,
    };
    static OK: StandInDecl<Geo> = StandInDecl {
        id: "faithful",
        interface: &GEO,
        make: faithful,
        depends_on: &[],
    };
    static BAD: StandInDecl<Geo> = StandInDecl {
        id: "wrong",
        interface: &GEO,
        make: always_ok,
        depends_on: &[],
    };
    static K: ClaimDecl<Geo> = ClaimDecl {
        id: "control",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[&OK],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body,
    };
    pub static C: ClaimDecl<Geo> = ClaimDecl {
        id: "claim",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: Some(&K),
        faithful: &[&OK],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body,
    };
}

#[test]
fn a_failing_real_leaves_every_real_tier_run_missing_with_its_cause() {
    let cause = Some("real() failed: no credentials");
    assert_eq!(
        reds(run_claim(&real_fails::C, Tier::Real)),
        [
            run(RunId::Control("control".into()), None, cause),
            run(RunId::Real, None, cause)
        ]
    );
    assert_eq!(real_fails::RUNS.load(SeqCst), 0);
}

fn panicking_unreachable() -> Geo {
    panic!("no unreachable stand-in today")
}

single!(
    unreachable_panics,
    body = zero_results,
    ok = faithful,
    bad = always_ok,
    unreachable = panicking_unreachable,
    real = real_faithful
);

#[test]
fn a_panicking_unreachable_stand_in_is_a_missing_run_not_an_accepted_error() {
    assert_eq!(
        reds(run_claim(&unreachable_panics::C, Tier::Fast)),
        [run(
            RunId::Unreachable("geo".into()),
            None,
            Some("factory panicked: no unreachable stand-in today")
        )]
    );
}

/// Panics when dropped.
struct Grenade(Geo);
impl Drop for Grenade {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            panic!("boom on drop");
        }
    }
}

mod drop_panics {
    use super::*;
    fn body(g: &Grenade) {
        zero_results(&g.0);
    }
    fn ok() -> Grenade {
        Grenade(faithful())
    }
    fn bad() -> Grenade {
        Grenade(always_ok())
    }
    fn real() -> Result<Grenade, Box<dyn std::error::Error>> {
        Ok(ok())
    }
    fn unreachable() -> Grenade {
        Grenade(refusing())
    }
    static GEO: Interface<Grenade> = Interface {
        about: "geo",
        real,
        unreachable,
        version_probe: None,
        block_on: None,
    };
    static OK: StandInDecl<Grenade> = StandInDecl {
        id: "faithful",
        interface: &GEO,
        make: ok,
        depends_on: &[],
    };
    static BAD: StandInDecl<Grenade> = StandInDecl {
        id: "wrong",
        interface: &GEO,
        make: bad,
        depends_on: &[],
    };
    pub static C: ClaimDecl<Grenade> = ClaimDecl {
        id: "claim",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[&OK],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body,
    };
}

#[test]
fn a_panicking_drop_leaves_its_run_unrecorded() {
    let drop = Some("drop panicked: boom on drop");
    let r = reds(run_claim(&drop_panics::C, Tier::Fast));
    assert_eq!(r.len(), 3, "{r:?}");
    assert_eq!(r[0], run(RunId::Faithful("faithful".into()), None, drop));
    assert_eq!(
        r[1].reason,
        Reason::Run {
            clause: None,
            run: RunId::WrongWorld("wrong".into()),
            got: None
        }
    );
    let cause = r[1].cause.as_deref().unwrap();
    assert!(
        cause.starts_with("assertion `left == right` failed")
            && cause.ends_with("; then drop panicked: boom on drop"),
        "{cause}"
    );
    assert_eq!(
        r[2].reason,
        Reason::Run {
            clause: None,
            run: RunId::Unreachable("geo".into()),
            got: None
        }
    );
    assert_eq!(
        reds(run_claim(&drop_panics::C, Tier::Real)),
        [run(RunId::Real, None, drop)]
    );
}

mod unreachable_drop_panics {
    use super::*;
    /// Passes everywhere but on the wrong-world stand-in: vacuous on the unreachable stand-in.
    fn body(g: &Grenade) {
        let answer = g.0.answer;
        asserting(|| assert_ne!(answer, "OK"));
    }
    fn ok() -> Grenade {
        Grenade(faithful())
    }
    fn bad() -> Grenade {
        Grenade(always_ok())
    }
    fn real() -> Result<Grenade, Box<dyn std::error::Error>> {
        Ok(ok())
    }
    fn unreachable() -> Grenade {
        Grenade(refusing())
    }
    static GEO: Interface<Grenade> = Interface {
        about: "geo",
        real,
        unreachable,
        version_probe: None,
        block_on: None,
    };
    static OK: StandInDecl<Grenade> = StandInDecl {
        id: "faithful",
        interface: &GEO,
        make: ok,
        depends_on: &[],
    };
    static BAD: StandInDecl<Grenade> = StandInDecl {
        id: "wrong",
        interface: &GEO,
        make: bad,
        depends_on: &[],
    };
    pub static C: ClaimDecl<Grenade> = ClaimDecl {
        id: "claim",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[&OK],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body,
    };
}

#[test]
fn an_unreachable_stand_in_passing_is_red_even_when_its_drop_panics() {
    let r = reds(run_claim(&unreachable_drop_panics::C, Tier::Fast));
    assert!(
        r.iter().any(|x| x.reason
            == Reason::Run {
                clause: None,
                run: RunId::Unreachable("geo".into()),
                got: None
            }),
        "{r:?}"
    );
}

/// `RUNS` counts only the bodies of the claims the invalid-neighbourhood
/// test runs; `SHARED_STAND_IN` and `K_WIDER`, run by another test in parallel,
/// use `zero_results`.
mod hood {
    use super::*;
    pub static RUNS: AtomicUsize = AtomicUsize::new(0);
    fn body(g: &Geo) {
        RUNS.fetch_add(1, SeqCst);
        zero_results(g);
    }
    static GEO: Interface<Geo> = Interface {
        about: "geo",
        real: real_faithful,
        unreachable: refusing,
        version_probe: None,
        block_on: None,
    };
    static OK: StandInDecl<Geo> = StandInDecl {
        id: "faithful",
        interface: &GEO,
        make: faithful,
        depends_on: &[],
    };
    static OK_AGAIN: StandInDecl<Geo> = StandInDecl {
        id: "faithful",
        interface: &GEO,
        make: faithful,
        depends_on: &[],
    };
    static BAD: StandInDecl<Geo> = StandInDecl {
        id: "wrong",
        interface: &GEO,
        make: always_ok,
        depends_on: &[],
    };
    static OTHER_BAD: StandInDecl<Geo> = StandInDecl {
        id: "other_wrong",
        interface: &GEO,
        make: always_ok,
        depends_on: &[],
    };
    pub static NO_FAILS_IF: ClaimDecl<Geo> = ClaimDecl {
        id: "no_fails_if",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[&OK],
        clauses: Clauses::Statement { fails_if: &[] },
        body,
    };
    pub static SELF_CONTROL: ClaimDecl<Geo> = ClaimDecl {
        id: "self_control",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: Some(&SELF_CONTROL),
        faithful: &[&OK],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body,
    };
    static K2: ClaimDecl<Geo> = ClaimDecl {
        id: "k2",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[&OK],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body,
    };
    static K: ClaimDecl<Geo> = ClaimDecl {
        id: "k",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: Some(&K2),
        faithful: &[&OK],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body,
    };
    pub static CHAINED: ClaimDecl<Geo> = ClaimDecl {
        id: "chained",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: Some(&K),
        faithful: &[&OK],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body,
    };
    /// The control names a wrong-world stand-in the claim doesn't.
    static K_WIDER: ClaimDecl<Geo> = ClaimDecl {
        id: "k_wider",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[&OK],
        clauses: Clauses::Statement {
            fails_if: &[&BAD, &OTHER_BAD],
        },
        body: zero_results,
    };
    pub static SHARED_STAND_IN: ClaimDecl<Geo> = ClaimDecl {
        id: "shared_stand_in",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: Some(&K_WIDER),
        faithful: &[&OK],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body: zero_results,
    };
    static GEO_TWIN: Interface<Geo> = Interface {
        about: "geo",
        real: real_faithful,
        unreachable: refusing,
        version_probe: None,
        block_on: None,
    };
    static OK_ON_TWIN: StandInDecl<Geo> = StandInDecl {
        id: "faithful_on_twin",
        interface: &GEO_TWIN,
        make: faithful,
        depends_on: &[],
    };
    pub static TWIN_INTERFACES: ClaimDecl<Geo> = ClaimDecl {
        id: "twin_interfaces",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[&OK_ON_TWIN],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body,
    };
    static MAIL: Interface<Geo> = Interface {
        about: "mail",
        real: real_faithful,
        unreachable: refusing,
        version_probe: None,
        block_on: None,
    };
    static OK_ON_MAIL: StandInDecl<Geo> = StandInDecl {
        id: "faithful_on_mail",
        interface: &MAIL,
        make: faithful,
        depends_on: &[],
    };
    static BAD_ON_MAIL: StandInDecl<Geo> = StandInDecl {
        id: "wrong_on_mail",
        interface: &MAIL,
        make: always_ok,
        depends_on: &[],
    };
    /// On `MAIL`, its control on `GEO`: one type, two `about`s (rule 11).
    pub static CONTROL_ELSEWHERE: ClaimDecl<Geo> = ClaimDecl {
        id: "control_elsewhere",
        interface: &MAIL,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: Some(&K_NARROW),
        faithful: &[],
        clauses: Clauses::Statement {
            fails_if: &[&BAD_ON_MAIL],
        },
        body,
    };
    pub static STAND_IN_ON_MAIL: ClaimDecl<Geo> = ClaimDecl {
        id: "stand_in_on_mail",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[&OK_ON_MAIL],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body,
    };
    static K_NARROW: ClaimDecl<Geo> = ClaimDecl {
        id: "k_narrow",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[&OK],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body,
    };
    pub static NOT_IN_CONTROL: ClaimDecl<Geo> = ClaimDecl {
        id: "not_in_control",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: Some(&K_NARROW),
        faithful: &[&OK, &OK_AGAIN_ID2],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body,
    };
    static OK_AGAIN_ID2: StandInDecl<Geo> = StandInDecl {
        id: "faithful2",
        interface: &GEO,
        make: faithful,
        depends_on: &[],
    };
    pub static TWO_WITH_ONE_ID: ClaimDecl<Geo> = ClaimDecl {
        id: "two_with_one_id",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[&OK, &OK_AGAIN],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body,
    };
}

fn set(errs: &[&str]) -> BTreeSet<String> {
    errs.iter().map(|&e| e.to_owned()).collect()
}

#[test]
fn an_invalid_neighbourhood_runs_nothing_and_names_the_rule() {
    let before = hood::RUNS.load(SeqCst);
    assert_eq!(
        invalid(run_claim(&hood::NO_FAILS_IF, Tier::Fast)),
        set(&["clause_no_wrong_world: claim no_fails_if lists no wrong world in fails_if"])
    );
    let self_control = invalid(run_claim(&hood::SELF_CONTROL, Tier::Fast));
    assert_eq!(
        self_control
            .iter()
            .map(|e| e.split(':').next().unwrap())
            .collect::<BTreeSet<_>>(),
        BTreeSet::from(["bad_control", "control_has_control"])
    );
    assert_eq!(
        invalid(run_claim(&hood::CHAINED, Tier::Fast)),
        set(&["control_has_control: claim chained's control k has a control of its own"])
    );
    assert_eq!(
        invalid(run_claim(&hood::TWO_WITH_ONE_ID, Tier::Fast)),
        set(&["dup_world: two stand-ins or perturbations have the ID faithful"])
    );
    assert_eq!(
        invalid(run_claim(&hood::TWIN_INTERFACES, Tier::Fast)),
        set(&["dup_unreachable: two unreachable stand-ins for geo"])
    );
    let mail = invalid(run_claim(&hood::STAND_IN_ON_MAIL, Tier::Fast));
    assert!(
        mail.contains("about_via_faithful: stand-in faithful_on_mail in claim stand_in_on_mail's faithful has another about"),
        "{mail:?}"
    );
    assert_eq!(
        invalid(run_claim(&hood::NOT_IN_CONTROL, Tier::Fast)),
        set(&[
            "control_not_faithful: claim not_in_control names stand-in faithful2 as faithful and its control k_narrow doesn't"
        ])
    );
    assert_eq!(
        invalid(run_claim(&hood::CONTROL_ELSEWHERE, Tier::Fast)),
        set(&["control_about: claim control_elsewhere's control k_narrow is about something else"])
    );
    assert_eq!(hood::RUNS.load(SeqCst), before, "no body ran");
}

mod no_faithful {
    use super::*;
    pub static RUNS: AtomicUsize = AtomicUsize::new(0);
    fn body(g: &Geo) {
        RUNS.fetch_add(1, SeqCst);
        zero_results(g);
    }
    static GEO: Interface<Geo> = Interface {
        about: "geo",
        real: real_faithful,
        unreachable: refusing,
        version_probe: None,
        block_on: None,
    };
    static BAD: StandInDecl<Geo> = StandInDecl {
        id: "wrong",
        interface: &GEO,
        make: always_ok,
        depends_on: &[],
    };
    static PASSING: StandInDecl<Geo> = StandInDecl {
        id: "passing",
        interface: &GEO,
        make: faithful,
        depends_on: &[],
    };
    pub static C: ClaimDecl<Geo> = ClaimDecl {
        id: "no_faithful",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body,
    };
    pub static RED: ClaimDecl<Geo> = ClaimDecl {
        id: "no_faithful_red",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[],
        clauses: Clauses::Statement {
            fails_if: &[&PASSING],
        },
        body,
    };
}

/// Q52 b: a claim may name no faithful stand-in. Its fast tier is the
/// wrong-world stand-ins and the unreachable stand-in; its real tier the real run.
#[test]
fn a_claim_with_no_faithful_stand_in_runs_its_other_runs() {
    let before = no_faithful::RUNS.load(SeqCst);
    assert_eq!(run_claim(&no_faithful::C, Tier::Fast), Ok(()));
    assert_eq!(
        no_faithful::RUNS.load(SeqCst) - before,
        2,
        "wrong world and unreachable"
    );
    assert_eq!(run_claim(&no_faithful::C, Tier::Real), Ok(()));
    assert_eq!(
        reds(run_claim(&no_faithful::RED, Tier::Fast)),
        vec![run(RunId::WrongWorld("passing".into()), Some(Pass), None)]
    );
}

#[test]
fn a_stand_in_named_by_claim_and_control_is_one_stand_in() {
    assert_eq!(run_claim(&hood::SHARED_STAND_IN, Tier::Fast), Ok(()));
}

/// A claim with a control, over `GEO`, with the control's body, the claim's
/// body and the factories to vary.
macro_rules! with_control {
    ($m:ident, control_body = $cb:expr, body = $body:expr, ok = $ok:expr, bad = $bad:expr, real = $real:expr) => {
        mod $m {
            use super::*;
            static GEO: Interface<Geo> = Interface {
                about: "geo",
                real: $real,
                unreachable: refusing,
                version_probe: None,
                block_on: None,
            };
            static OK: StandInDecl<Geo> = StandInDecl {
                id: "faithful",
                interface: &GEO,
                make: $ok,
                depends_on: &[],
            };
            static BAD: StandInDecl<Geo> = StandInDecl {
                id: "wrong",
                interface: &GEO,
                make: $bad,
                depends_on: &[],
            };
            static K: ClaimDecl<Geo> = ClaimDecl {
                id: "control",
                interface: &GEO,
                scope: "a toy subject in this test process",
                version: nmax::DeclaredVersion::Any,
                depends_on: &[],
                control: None,
                faithful: &[&OK],
                clauses: Clauses::Statement { fails_if: &[&BAD] },
                body: $cb,
            };
            pub static C: ClaimDecl<Geo> = ClaimDecl {
                id: "claim",
                interface: &GEO,
                scope: "a toy subject in this test process",
                version: nmax::DeclaredVersion::Any,
                depends_on: &[],
                control: Some(&K),
                faithful: &[&OK],
                clauses: Clauses::Statement { fails_if: &[&BAD] },
                body: $body,
            };
        }
    };
}

static ERRORING_CONTROL_CLAIM_RUNS: AtomicUsize = AtomicUsize::new(0);
fn erroring_control(_: &Geo) {
    panic!("control crashed");
}
fn counted_claim(g: &Geo) {
    ERRORING_CONTROL_CLAIM_RUNS.fetch_add(1, SeqCst);
    zero_results(g);
}

with_control!(
    control_errors,
    control_body = erroring_control,
    body = counted_claim,
    ok = faithful,
    bad = always_ok,
    real = real_faithful
);

#[test]
fn a_control_that_errors_also_skips_the_claim() {
    assert_eq!(
        reds(run_claim(&control_errors::C, Tier::Real)),
        [
            run(
                RunId::Control("control".into()),
                Some(Error),
                Some("panicked: control crashed")
            ),
            run(RunId::Real, None, Some("skipped: the control failed")),
        ]
    );
    assert_eq!(ERRORING_CONTROL_CLAIM_RUNS.load(SeqCst), 0);
}

fn panicking_make() -> Geo {
    panic!("stand-in broke")
}
fn panicking_real() -> Result<Geo, Box<dyn std::error::Error>> {
    panic!("no network")
}

single!(
    make_panics,
    body = zero_results,
    ok = panicking_make,
    bad = always_ok,
    unreachable = refusing,
    real = panicking_real
);

#[test]
fn a_panicking_stand_in_or_real_is_a_missing_run() {
    assert_eq!(
        reds(run_claim(&make_panics::C, Tier::Fast)),
        [run(
            RunId::Faithful("faithful".into()),
            None,
            Some("factory panicked: stand-in broke")
        )]
    );
    assert_eq!(
        reds(run_claim(&make_panics::C, Tier::Real)),
        [run(RunId::Real, None, Some("factory panicked: no network"))]
    );
}

mod real_drop_panics {
    use super::*;
    fn body(g: &Grenade) {
        zero_results(&g.0);
    }
    fn ok() -> Grenade {
        Grenade(faithful())
    }
    fn bad() -> Grenade {
        Grenade(always_ok())
    }
    fn real() -> Result<Grenade, Box<dyn std::error::Error>> {
        Ok(ok())
    }
    fn unreachable() -> Grenade {
        Grenade(refusing())
    }
    static GEO: Interface<Grenade> = Interface {
        about: "geo",
        real,
        unreachable,
        version_probe: None,
        block_on: None,
    };
    static OK: StandInDecl<Grenade> = StandInDecl {
        id: "faithful",
        interface: &GEO,
        make: ok,
        depends_on: &[],
    };
    static BAD: StandInDecl<Grenade> = StandInDecl {
        id: "wrong",
        interface: &GEO,
        make: bad,
        depends_on: &[],
    };
    static K: ClaimDecl<Grenade> = ClaimDecl {
        id: "control",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[&OK],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body,
    };
    pub static C: ClaimDecl<Grenade> = ClaimDecl {
        id: "claim",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: Some(&K),
        faithful: &[&OK],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body,
    };
}

#[test]
fn a_panicking_drop_of_the_real_value_leaves_every_run_on_it_unrecorded() {
    let drop = Some("drop panicked: boom on drop");
    assert_eq!(
        reds(run_claim(&real_drop_panics::C, Tier::Real)),
        [
            run(RunId::Control("control".into()), None, drop),
            run(RunId::Real, None, drop)
        ]
    );
}

mod more_hood {
    use super::*;
    static GEO: Interface<Geo> = Interface {
        about: "geo",
        real: real_faithful,
        unreachable: refusing,
        version_probe: None,
        block_on: None,
    };
    static MAPS: Interface<Geo> = Interface {
        about: "maps",
        real: real_faithful,
        unreachable: refusing,
        version_probe: None,
        block_on: None,
    };
    static OK: StandInDecl<Geo> = StandInDecl {
        id: "faithful",
        interface: &GEO,
        make: faithful,
        depends_on: &[],
    };
    static BAD: StandInDecl<Geo> = StandInDecl {
        id: "wrong",
        interface: &GEO,
        make: always_ok,
        depends_on: &[],
    };
    static BAD_ON_MAPS: StandInDecl<Geo> = StandInDecl {
        id: "wrong_on_maps",
        interface: &MAPS,
        make: always_ok,
        depends_on: &[],
    };
    static BAD_AGAIN: StandInDecl<Geo> = StandInDecl {
        id: "wrong",
        interface: &GEO,
        make: always_ok,
        depends_on: &[],
    };
    pub static WRONG_ON_MAPS: ClaimDecl<Geo> = ClaimDecl {
        id: "wrong_on_maps",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[&OK],
        clauses: Clauses::Statement {
            fails_if: &[&BAD, &BAD_ON_MAPS],
        },
        body: zero_results,
    };
    static K: ClaimDecl<Geo> = ClaimDecl {
        id: "control",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[&OK],
        clauses: Clauses::Statement {
            fails_if: &[&BAD_AGAIN],
        },
        body: zero_results,
    };
    pub static SPLIT_DUP: ClaimDecl<Geo> = ClaimDecl {
        id: "split_dup",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: Some(&K),
        faithful: &[&OK],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body: zero_results,
    };
}

#[test]
fn a_wrong_world_stand_in_on_another_interface_and_a_dup_across_the_control() {
    let maps = invalid(run_claim(&more_hood::WRONG_ON_MAPS, Tier::Fast));
    assert!(
        maps.contains("about_via_fails_if: stand-in wrong_on_maps in claim wrong_on_maps's fails_if has another about"),
        "{maps:?}"
    );
    assert_eq!(
        invalid(run_claim(&more_hood::SPLIT_DUP, Tier::Fast)),
        set(&["dup_world: two stand-ins or perturbations have the ID wrong"])
    );
}

mod located {
    use super::*;
    pub static LINE: AtomicUsize = AtomicUsize::new(0);
    fn body(g: &Geo) {
        let answer = g.answer;
        LINE.store(line!() as usize + 1, SeqCst);
        asserting(|| assert_eq!(answer, "ZERO_RESULTS"));
    }
    static GEO: Interface<Geo> = Interface {
        about: "geo",
        real: real_faithful,
        unreachable: refusing,
        version_probe: None,
        block_on: None,
    };
    static OK: StandInDecl<Geo> = StandInDecl {
        id: "faithful",
        interface: &GEO,
        make: always_ok,
        depends_on: &[],
    };
    /// Passes, as a wrong-world stand-in shouldn't.
    static BAD: StandInDecl<Geo> = StandInDecl {
        id: "wrong",
        interface: &GEO,
        make: faithful,
        depends_on: &[],
    };
    pub static C: ClaimDecl<Geo> = ClaimDecl {
        id: "located",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[&OK],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body,
    };
}

/// A run that didn't pass reports where it panicked; a run that passed
/// reports no location.
#[test]
fn a_red_run_names_where_it_panicked() {
    let Err(Failure::Red(reds)) = run_claim(&located::C, Tier::Fast) else {
        panic!("expected red")
    };
    let at = format!("{}:{}:", file!(), located::LINE.load(SeqCst));
    let faithful = &reds[0];
    assert_eq!(
        faithful.reason,
        Reason::Run {
            clause: None,
            run: RunId::Faithful("faithful".into()),
            got: Some(AssertFail)
        }
    );
    assert!(
        faithful.at.as_deref().is_some_and(|a| a.starts_with(&at)),
        "{:?}, wanted {at}…",
        faithful.at
    );
    let wrong = &reds[1];
    assert_eq!(
        wrong.reason,
        Reason::Run {
            clause: None,
            run: RunId::WrongWorld("wrong".into()),
            got: Some(Pass)
        }
    );
    assert_eq!(wrong.at, None);
}

mod caught_inside {
    use super::*;
    use std::panic::catch_unwind;
    pub static LINE: AtomicUsize = AtomicUsize::new(0);
    /// Catches a panic of its own, then errors with another.
    fn errs_after_a_caught_panic(_: &Geo) {
        let _ = catch_unwind(|| panic!("caught inside the body"));
        LINE.store(line!() as usize + 1, SeqCst);
        panic!("the run's own error");
    }
    /// Catches a panic of its own, then passes.
    fn passes_after_a_caught_panic(g: &Geo) {
        let _ = catch_unwind(|| panic!("caught inside the body"));
        zero_results(g);
    }
    static GEO: Interface<Geo> = Interface {
        about: "geo",
        real: real_faithful,
        unreachable: refusing,
        version_probe: None,
        block_on: None,
    };
    static OK: StandInDecl<Geo> = StandInDecl {
        id: "faithful",
        interface: &GEO,
        make: faithful,
        depends_on: &[],
    };
    static BAD: StandInDecl<Geo> = StandInDecl {
        id: "wrong",
        interface: &GEO,
        make: always_ok,
        depends_on: &[],
    };
    pub static ERRS: ClaimDecl<Geo> = ClaimDecl {
        id: "errs_after_a_caught_panic",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[&OK],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body: errs_after_a_caught_panic,
    };
    pub static PASSES: ClaimDecl<Geo> = ClaimDecl {
        id: "passes_after_a_caught_panic",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[&OK],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body: passes_after_a_caught_panic,
    };
}

/// The location is the panic that ended the run, not an earlier one the
/// body caught; a body that caught a panic and passed is green.
#[test]
fn a_run_is_located_at_its_own_ending_panic() {
    assert_eq!(run_claim(&caught_inside::PASSES, Tier::Fast), Ok(()));
    let Err(Failure::Red(reds)) = run_claim(&caught_inside::ERRS, Tier::Fast) else {
        panic!("expected red")
    };
    let at = format!("{}:{}:", file!(), caught_inside::LINE.load(SeqCst));
    let faithful = &reds[0];
    assert_eq!(
        faithful.reason,
        Reason::Run {
            clause: None,
            run: RunId::Faithful("faithful".into()),
            got: Some(Error)
        }
    );
    assert!(
        faithful.at.as_deref().is_some_and(|a| a.starts_with(&at)),
        "{:?}, wanted {at}…",
        faithful.at
    );
}

#[test]
fn a_failure_prints_one_line_per_error_or_reason() {
    // Rule 14 for a claim declared with `statement` names neither its
    // implicit clause nor perturbations; for a named clause, both.
    let invalid = Failure::Invalid(vec![
        ValidationError::ClauseNoWrongWorld {
            claim: "c".into(),
            clause: "statement".into(),
        },
        ValidationError::ClauseNoWrongWorld {
            claim: "d".into(),
            clause: "B".into(),
        },
    ]);
    assert_eq!(
        invalid.to_string(),
        "the claim's declarations break a rule:\n  clause_no_wrong_world: claim c lists no wrong world in fails_if\n  clause_no_wrong_world: clause B of claim d has no fails_if stand-in and no perturbation"
    );
    let red = Failure::Red(vec![
        run(RunId::WrongWorld("bad".into()), Some(Pass), None),
        run(RunId::Real, None, Some("real() failed: no credentials")),
        Red {
            at: Some("src/x.rs:3:5".into()),
            ..run(RunId::Unreachable("geo".into()), Some(Pass), None)
        },
        Red {
            at: Some("src/x.rs:4:5".into()),
            ..run(
                RunId::Faithful("ok".into()),
                Some(Error),
                Some("panicked: boom"),
            )
        },
    ]);
    assert_eq!(
        red.to_string(),
        "the claim's evidence doesn't hold:\n  wrong-world stand-in bad: needs an assertion failure, got a pass\n  the real system: needs a pass, didn't run (real() failed: no credentials)\n  unreachable stand-in of geo: needs an assertion failure or an error, got a pass at src/x.rs:3:5\n  faithful stand-in ok: needs a pass, got an error (panicked: boom) at src/x.rs:4:5"
    );
}

/// Decision 33: a claim with no faithful stand-in whose test reads a process
/// flag the real setup sets, not the injected value. Its fast tier is green
/// (the flag is unset there); its real tier is red, because the
/// wrong-world stand-in passes in the claim's process. One `#[test]` runs both
/// tiers in order: the flag is this module's alone.
mod reads_a_flag {
    use super::*;
    use std::sync::atomic::AtomicBool;
    static FLAG: AtomicBool = AtomicBool::new(false);
    fn body(_: &Geo) {
        let set = FLAG.load(SeqCst);
        asserting(|| assert!(set, "the flag is unset"));
    }
    fn real_sets_the_flag() -> Result<Geo, Box<dyn std::error::Error>> {
        FLAG.store(true, SeqCst);
        Ok(faithful())
    }
    static GEO: Interface<Geo> = Interface {
        about: "geo",
        real: real_sets_the_flag,
        unreachable: refusing,
        version_probe: None,
        block_on: None,
    };
    static BAD: StandInDecl<Geo> = StandInDecl {
        id: "wrong",
        interface: &GEO,
        make: always_ok,
        depends_on: &[],
    };
    pub static C: ClaimDecl<Geo> = ClaimDecl {
        id: "claim",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body,
    };
}

#[test]
fn a_test_reading_process_state_is_red_in_process() {
    assert_eq!(run_claim(&reads_a_flag::C, Tier::Fast), Ok(()));
    let reds = reds(run_claim(&reads_a_flag::C, Tier::Real));
    assert_eq!(reds.len(), 1, "{reds:?}");
    assert_eq!(
        reds[0].reason,
        Reason::Run {
            clause: None,
            run: RunId::InProcess("wrong".into()),
            got: Some(Pass)
        }
    );
    let cause = reds[0].cause.as_deref().expect("a cause");
    assert!(
        cause.contains("depends on something other than the injected value"),
        "{cause}"
    );
}

/// A no-faithful claim over a value that logs its own drop, with a control.
mod in_process_order {
    use super::*;
    pub static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());
    fn log(s: &str) {
        LOG.lock().unwrap().push(s.to_owned());
    }
    pub struct Logged(pub Geo, pub &'static str);
    impl Drop for Logged {
        fn drop(&mut self) {
            log(&format!("drop {}", self.1));
        }
    }
    fn control_body(g: &Logged) {
        log(&format!("control on {}", g.1));
        zero_results(&g.0);
    }
    fn body(g: &Logged) {
        log(&format!("claim on {}", g.1));
        zero_results(&g.0);
    }
    fn real() -> Result<Logged, Box<dyn std::error::Error>> {
        log("make real");
        Ok(Logged(faithful(), "real"))
    }
    fn bad() -> Logged {
        log("make wrong");
        Logged(always_ok(), "wrong")
    }
    fn other() -> Logged {
        log("make other");
        Logged(refusing(), "other")
    }
    fn unreachable() -> Logged {
        Logged(refusing(), "unreachable")
    }
    static GEO: Interface<Logged> = Interface {
        about: "geo",
        real,
        unreachable,
        version_probe: None,
        block_on: None,
    };
    static BAD: StandInDecl<Logged> = StandInDecl {
        id: "wrong",
        interface: &GEO,
        make: bad,
        depends_on: &[],
    };
    static OTHER: StandInDecl<Logged> = StandInDecl {
        id: "other",
        interface: &GEO,
        make: other,
        depends_on: &[],
    };
    static K: ClaimDecl<Logged> = ClaimDecl {
        id: "control",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body: control_body,
    };
    pub static C: ClaimDecl<Logged> = ClaimDecl {
        id: "claim",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: Some(&K),
        faithful: &[],
        clauses: Clauses::Statement {
            fails_if: &[&BAD, &OTHER, &BAD],
        },
        body,
    };
}

/// Control, real, then each distinct wrong-world stand-in once, each on a fresh
/// value, while the real value is still alive.
#[test]
fn in_process_runs_follow_the_real_run_while_the_real_value_lives() {
    assert_eq!(run_claim(&in_process_order::C, Tier::Real), Ok(()));
    assert_eq!(
        *in_process_order::LOG.lock().unwrap(),
        [
            "make real",
            "control on real",
            "claim on real",
            "make wrong",
            "claim on wrong",
            "drop wrong",
            "make other",
            "claim on other",
            "drop other",
            "drop real",
        ]
    );
}

mod with_faithful {
    use super::*;
    pub static RUNS: AtomicUsize = AtomicUsize::new(0);
    fn body(g: &Geo) {
        RUNS.fetch_add(1, SeqCst);
        zero_results(g);
    }
    static GEO: Interface<Geo> = Interface {
        about: "geo",
        real: real_faithful,
        unreachable: refusing,
        version_probe: None,
        block_on: None,
    };
    static OK: StandInDecl<Geo> = StandInDecl {
        id: "faithful",
        interface: &GEO,
        make: faithful,
        depends_on: &[],
    };
    static BAD: StandInDecl<Geo> = StandInDecl {
        id: "wrong",
        interface: &GEO,
        make: always_ok,
        depends_on: &[],
    };
    pub static C: ClaimDecl<Geo> = ClaimDecl {
        id: "claim",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[&OK],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body,
    };
}

/// A claim with a faithful stand-in has no in-process runs: its real tier
/// runs the body once, on the real value.
#[test]
fn a_claim_with_a_faithful_stand_in_runs_nothing_in_process() {
    assert_eq!(run_claim(&with_faithful::C, Tier::Real), Ok(()));
    assert_eq!(with_faithful::RUNS.load(SeqCst), 1);
}

mod in_process_red_real {
    use super::*;
    fn real_wrong() -> Result<Geo, Box<dyn std::error::Error>> {
        Ok(always_ok())
    }
    static GEO: Interface<Geo> = Interface {
        about: "geo",
        real: real_wrong,
        unreachable: refusing,
        version_probe: None,
        block_on: None,
    };
    static BAD: StandInDecl<Geo> = StandInDecl {
        id: "wrong",
        interface: &GEO,
        make: always_ok,
        depends_on: &[],
    };
    pub static C: ClaimDecl<Geo> = ClaimDecl {
        id: "claim",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body: zero_results,
    };
}

/// A red real run doesn't stop the in-process runs: the reds name the real
/// run alone, so the in-process run ran and failed its assertion.
#[test]
fn a_red_real_run_still_runs_in_process() {
    let got = reds(run_claim(&in_process_red_real::C, Tier::Real));
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(
        got[0].reason,
        Reason::Run {
            clause: None,
            run: RunId::Real,
            got: Some(AssertFail)
        }
    );
}

/// No faithful stand-in; the real setup, the control or the real value's drop
/// fail in turn.
mod in_process_skips {
    use super::*;
    fn body(g: &Geo) {
        zero_results(g);
    }
    fn failing_control(_: &Geo) {
        asserting(|| panic!("control fails"));
    }
    fn no_real() -> Result<Geo, Box<dyn std::error::Error>> {
        Err("no credentials".into())
    }
    static GEO: Interface<Geo> = Interface {
        about: "geo",
        real: no_real,
        unreachable: refusing,
        version_probe: None,
        block_on: None,
    };
    static GEO_UP: Interface<Geo> = Interface {
        about: "geo",
        real: real_faithful,
        unreachable: refusing,
        version_probe: None,
        block_on: None,
    };
    static BAD: StandInDecl<Geo> = StandInDecl {
        id: "wrong",
        interface: &GEO,
        make: always_ok,
        depends_on: &[],
    };
    static BAD_UP: StandInDecl<Geo> = StandInDecl {
        id: "wrong",
        interface: &GEO_UP,
        make: always_ok,
        depends_on: &[],
    };
    pub static NO_REAL: ClaimDecl<Geo> = ClaimDecl {
        id: "claim",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body,
    };
    static K: ClaimDecl<Geo> = ClaimDecl {
        id: "control",
        interface: &GEO_UP,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[],
        clauses: Clauses::Statement {
            fails_if: &[&BAD_UP],
        },
        body: failing_control,
    };
    pub static CONTROL_FAILS: ClaimDecl<Geo> = ClaimDecl {
        id: "claim",
        interface: &GEO_UP,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: Some(&K),
        faithful: &[],
        clauses: Clauses::Statement {
            fails_if: &[&BAD_UP],
        },
        body,
    };
}

#[test]
fn a_failing_real_skips_the_in_process_runs() {
    assert_eq!(
        reds(run_claim(&in_process_skips::NO_REAL, Tier::Real)),
        [
            run(RunId::Real, None, Some("real() failed: no credentials")),
            run(
                RunId::InProcess("wrong".into()),
                None,
                Some("skipped: real() made no value")
            )
        ]
    );
}

/// A failing control skips the claim's real run, not its in-process runs.
#[test]
fn a_failing_control_still_runs_in_process() {
    assert_eq!(
        reds(run_claim(&in_process_skips::CONTROL_FAILS, Tier::Real)),
        [
            run(
                RunId::Control("control".into()),
                Some(AssertFail),
                Some("control fails")
            ),
            run(RunId::Real, None, Some("skipped: the control failed")),
        ]
    );
}

mod in_process_drop_panics {
    use super::*;
    /// Panics when dropped, if armed.
    pub struct Mine(Geo, bool);
    impl Drop for Mine {
        fn drop(&mut self) {
            if self.1 && !std::thread::panicking() {
                panic!("boom on drop");
            }
        }
    }
    fn body(g: &Mine) {
        zero_results(&g.0);
    }
    fn real() -> Result<Mine, Box<dyn std::error::Error>> {
        Ok(Mine(faithful(), true))
    }
    fn unreachable() -> Mine {
        Mine(refusing(), false)
    }
    fn bad() -> Mine {
        Mine(always_ok(), false)
    }
    static GEO: Interface<Mine> = Interface {
        about: "geo",
        real,
        unreachable,
        version_probe: None,
        block_on: None,
    };
    static BAD: StandInDecl<Mine> = StandInDecl {
        id: "wrong",
        interface: &GEO,
        make: bad,
        depends_on: &[],
    };
    pub static C: ClaimDecl<Mine> = ClaimDecl {
        id: "claim",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[],
        clauses: Clauses::Statement { fails_if: &[&BAD] },
        body,
    };
}

/// The real value's panicking drop spoils the real run, not the in-process
/// run, which used a value of its own.
#[test]
fn a_panicking_real_drop_spoils_only_the_runs_on_the_real_value() {
    assert_eq!(
        reds(run_claim(&in_process_drop_panics::C, Tier::Real)),
        [run(RunId::Real, None, Some("drop panicked: boom on drop"))]
    );
}

/// No faithful stand-in: its wrong-world stand-in's factory panics, or its value's
/// drop panics. Either leaves the in-process run unrecorded: red.
mod in_process_stand_in_fails {
    use super::*;
    pub struct Mine(Geo, bool);
    impl Drop for Mine {
        fn drop(&mut self) {
            if self.1 && !std::thread::panicking() {
                panic!("boom on drop");
            }
        }
    }
    fn body(g: &Mine) {
        zero_results(&g.0);
    }
    fn real() -> Result<Mine, Box<dyn std::error::Error>> {
        Ok(Mine(faithful(), false))
    }
    fn unreachable() -> Mine {
        Mine(refusing(), false)
    }
    fn panics() -> Mine {
        panic!("no stand-in today")
    }
    fn armed() -> Mine {
        Mine(always_ok(), true)
    }
    static GEO: Interface<Mine> = Interface {
        about: "geo",
        real,
        unreachable,
        version_probe: None,
        block_on: None,
    };
    static PANICS: StandInDecl<Mine> = StandInDecl {
        id: "panics",
        interface: &GEO,
        make: panics,
        depends_on: &[],
    };
    static ARMED: StandInDecl<Mine> = StandInDecl {
        id: "armed",
        interface: &GEO,
        make: armed,
        depends_on: &[],
    };
    pub static MAKE: ClaimDecl<Mine> = ClaimDecl {
        id: "claim",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[],
        clauses: Clauses::Statement {
            fails_if: &[&PANICS],
        },
        body,
    };
    pub static DROP: ClaimDecl<Mine> = ClaimDecl {
        id: "claim",
        interface: &GEO,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[],
        clauses: Clauses::Statement {
            fails_if: &[&ARMED],
        },
        body,
    };
}

#[test]
fn a_failing_stand_in_leaves_its_in_process_run_unrecorded() {
    assert_eq!(
        reds(run_claim(&in_process_stand_in_fails::MAKE, Tier::Real)),
        [run(
            RunId::InProcess("panics".into()),
            None,
            Some("factory panicked: no stand-in today")
        )]
    );
    let got = reds(run_claim(&in_process_stand_in_fails::DROP, Tier::Real));
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(
        got[0].reason,
        Reason::Run {
            clause: None,
            run: RunId::InProcess("armed".into()),
            got: None
        }
    );
    let cause = got[0].cause.as_deref().expect("a cause");
    assert!(
        cause.ends_with("; then drop panicked: boom on drop"),
        "{cause}"
    );
}
