//! `run_claim` on claims with named clauses (Decision 37, writer's calls 1-5),
//! over hand-built declarations of a toy service: a status and a reply. Red
//! claims are hand-built so their failing verdicts are this file's
//! assertions, not failing generated tests.

use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::thread;

use Outcome::{AssertFail, Error, Pass};
use nmax::{
    ClaimDecl, ClauseDecl, Clauses, Failure, Interface, Outcome, Reason, Red, RunId, StandInDecl,
    Tier, WrongWorld,
};
use nmax::{Clause, asserting, clause, run_claim};

/// A service's answer: a status, and a reply (none: no reply at all).
struct Svc {
    status: u16,
    reply: Option<&'static str>,
}

fn svc(status: u16, reply: Option<&'static str>) -> Svc {
    Svc { status, reply }
}
fn honest() -> Svc {
    svc(200, Some("hi"))
}
fn bad_status() -> Svc {
    svc(500, Some("hi"))
}
fn bad_reply() -> Svc {
    svc(200, Some("no"))
}
fn no_reply() -> Svc {
    svc(200, None)
}
/// Careless: breaks both clauses.
fn broken() -> Svc {
    svc(500, Some("no"))
}
fn real_honest() -> Result<Svc, Box<dyn std::error::Error>> {
    Ok(honest())
}

/// Declares, in a module `$m`, an interface whose unreachable stand-in is `$unreachable`, a
/// stand-in per `$stand_in = $make`, and a claim `C` with ID `$m` and body `$body`,
/// whose clauses are `$clauses`. The body names its clauses through
/// `A` and `B` (`Clause`s of claim `$m`).
macro_rules! claim {
    ($m:ident, body = $body:path, unreachable = $unreachable:path, control = $control:expr,
     faithful = [$($ok:ident),*], stand_ins = [$($stand_in:ident = $make:path),*],
     clauses = $clauses:expr) => {
        mod $m {
            #[allow(unused_imports)]
            use super::*;
            #[allow(dead_code)]
            pub const A: Clause = Clause { claim: stringify!($m), name: "A" };
            #[allow(dead_code)]
            pub const B: Clause = Clause { claim: stringify!($m), name: "B" };
            pub static SVC: Interface<Svc> = Interface {
                about: "svc",
                real: real_honest,
                unreachable: $unreachable,
                version_probe: None,
                block_on: None,
            };
            $(
                #[allow(non_upper_case_globals)]
                pub static $stand_in: StandInDecl<Svc> = StandInDecl {
                    id: stringify!($stand_in),
                    interface: &SVC,
                    make: $make,
                    depends_on: &[],
                };
            )*
            pub static C: ClaimDecl<Svc> = ClaimDecl {
                id: stringify!($m),
                interface: &SVC,
                scope: "a toy subject in this test process",
                version: nmax::DeclaredVersion::Any,
                depends_on: &[],
                control: $control,
                faithful: &[$(&$ok),*],
                clauses: $clauses,
                body: $body,
            };
        }
    };
}

/// Clause `name` with `needs` and its wrong-world stand-ins.
const fn k(
    name: &'static str,
    needs: &'static [&'static str],
    fails_if: &'static [&'static dyn WrongWorld<Svc>],
) -> ClauseDecl<Svc> {
    ClauseDecl {
        name,
        text: "text",
        needs,
        fails_if,
    }
}

fn reds(r: Result<(), Failure>) -> Vec<Red> {
    match r {
        Err(Failure::Red(reds)) => reds.into_iter().map(|r| Red { at: None, ..r }).collect(),
        other => panic!("expected red, got {other:?}"),
    }
}

/// A run's own reason, on clause `clause` (none: a one-clause claim or a
/// whole run).
fn own(run: RunId, clause: Option<&str>, got: Option<Outcome>, cause: Option<&str>) -> Red {
    Red {
        reason: Reason::Run {
            run,
            clause: clause.map(Into::into),
            got,
        },
        got_shown: None,
        cause: cause.map(str::to_owned),
        at: None,
    }
}

/// `r`, its `Error` a clause not reached in a run that didn't error.
fn unreached(r: Red) -> Red {
    Red {
        got_shown: Some("not reached".to_owned()),
        ..r
    }
}

/// Isolation's reason: in `run`, filed under `filed`, clause `clause`.
fn isolation(run: RunId, filed: &str, clause: &str, got: Outcome, cause: Option<&str>) -> Red {
    Red {
        reason: Reason::Isolation {
            run,
            filed: filed.into(),
            clause: clause.into(),
            got: Some(got),
        },
        got_shown: None,
        cause: cause.map(str::to_owned),
        at: None,
    }
}

fn ww(g: &str) -> RunId {
    RunId::WrongWorld(g.into())
}
fn faithful(g: &str) -> RunId {
    RunId::Faithful(g.into())
}

/// The two-clause test: A, the status is 200; B, the reply is "hi".
macro_rules! two_body {
    ($name:ident, $m:ident) => {
        fn $name(s: &Svc) {
            use $m::{A, B};
            let (status, reply) = (s.status, s.reply);
            clause(A, || assert_eq!(status, 200));
            clause(B, || assert_eq!(reply, Some("hi")));
        }
    };
}

two_body!(isolated_body, isolated);
claim!(
    isolated,
    body = isolated_body,
    unreachable = broken,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, reply_no = bad_reply],
    clauses = Clauses::Named(&[k("A", &[], &[&status_500]), k("B", &[], &[&reply_no])])
);

#[test]
fn two_clauses_each_with_a_world_breaking_only_it_are_green() {
    assert_eq!(run_claim(&isolated::C, Tier::Fast), Ok(()));
    assert_eq!(run_claim(&isolated::C, Tier::Real), Ok(()));
}

two_body!(careless_body, careless);
claim!(
    careless,
    body = careless_body,
    unreachable = broken,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, both = broken, reply_no = bad_reply],
    clauses = Clauses::Named(&[k("A", &[], &[&both]), k("B", &[], &[&reply_no])])
);

#[test]
fn a_careless_world_breaking_both_clauses_is_red_naming_the_other() {
    assert_eq!(
        reds(run_claim(&careless::C, Tier::Fast)),
        [isolation(
            ww("both"),
            "A",
            "B",
            AssertFail,
            Some("assertion `left == right` failed\n  left: Some(\"no\")\n right: Some(\"hi\")")
        )]
    );
}

fn twice_body(s: &Svc) {
    use twice::{A, B};
    let (status, reply) = (s.status, s.reply);
    clause(A, || assert_eq!(status, 200));
    clause(A, || {
        assert_ne!(reply, Some("hi"), "the second assertion of A")
    });
    clause(B, || assert_eq!(reply, Some("hi")));
}
claim!(
    twice,
    body = twice_body,
    unreachable = broken,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, reply_no = bad_reply],
    clauses = Clauses::Named(&[k("A", &[], &[&status_500]), k("B", &[], &[&reply_no])])
);

#[test]
fn a_clause_passing_then_failing_is_failed() {
    assert_eq!(
        reds(run_claim(&twice::C, Tier::Fast)),
        [own(
            faithful("ok"),
            Some("A"),
            Some(AssertFail),
            Some(
                "assertion `left != right` failed: the second assertion of A\n  left: Some(\"hi\")\n right: Some(\"hi\")"
            )
        )]
    );
}

/// The line of A's first assertion in `first_fails_body`.
const FIRST_AT: u32 = line!() + 5;

fn first_fails_body(s: &Svc) {
    use first_fails::{A, B};
    let (status, reply) = (s.status, s.reply);
    clause(A, || assert_eq!(status, 200, "the first assertion of A"));
    clause(A, || assert_eq!(status, 200, "the second assertion of A"));
    clause(B, || assert_eq!(reply, Some("hi")));
}
claim!(
    first_fails,
    body = first_fails_body,
    unreachable = broken,
    control = None,
    faithful = [status_bad],
    stand_ins = [
        status_bad = bad_status,
        status_500 = bad_status,
        reply_no = bad_reply
    ],
    clauses = Clauses::Named(&[k("A", &[], &[&status_500]), k("B", &[], &[&reply_no])])
);

#[test]
fn a_clause_failing_twice_keeps_its_first_failure_and_location() {
    let Err(Failure::Red(reds)) = run_claim(&first_fails::C, Tier::Fast) else {
        panic!("expected red");
    };
    assert_eq!(reds.len(), 1, "{reds:?}");
    let red = &reds[0];
    assert_eq!(
        red.cause.as_deref(),
        Some(
            "assertion `left == right` failed: the first assertion of A\n  left: 500\n right: 200"
        )
    );
    let at = red.at.as_deref().expect("a location");
    assert!(
        at.contains(&format!("clauses.rs:{FIRST_AT}:")),
        "{at} is not line {FIRST_AT}"
    );
}

/// B reads A's value: the canonical dependent form.
fn dependent(s: &Svc, a: Clause, b: Clause) {
    let r = s.reply;
    let Some(reply) = clause(a, || r.unwrap()) else {
        return;
    };
    clause(b, || assert_eq!(reply, "hi"));
}
fn needs_body(s: &Svc) {
    dependent(s, needs::A, needs::B);
}
fn no_needs_body(s: &Svc) {
    dependent(s, no_needs::A, no_needs::B);
}
claim!(
    needs,
    body = needs_body,
    unreachable = broken,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, silent = no_reply, reply_no = bad_reply],
    clauses = Clauses::Named(&[k("A", &[], &[&silent]), k("B", &["A"], &[&reply_no])])
);
claim!(
    no_needs,
    body = no_needs_body,
    unreachable = broken,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, silent = no_reply, reply_no = bad_reply],
    clauses = Clauses::Named(&[k("A", &[], &[&silent]), k("B", &[], &[&reply_no])])
);

#[test]
fn a_dependent_returning_early_in_its_premise_s_world_is_green_with_needs() {
    assert_eq!(run_claim(&needs::C, Tier::Fast), Ok(()));
}

#[test]
fn a_dependent_returning_early_without_needs_is_red_not_reached() {
    assert_eq!(
        reds(run_claim(&no_needs::C, Tier::Fast)),
        [unreached(isolation(ww("silent"), "A", "B", Error, None))]
    );
}

/// Unwraps again after the clause: in A's world, the run errors.
fn unwraps_twice_body(s: &Svc) {
    use unwraps_twice::{A, B};
    let r = s.reply;
    clause(A, || r.unwrap());
    let reply = r.unwrap();
    clause(B, || assert_eq!(reply, "hi"));
}
claim!(
    unwraps_twice,
    body = unwraps_twice_body,
    unreachable = broken,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, silent = no_reply, reply_no = bad_reply],
    clauses = Clauses::Named(&[k("A", &[], &[&silent]), k("B", &["A"], &[&reply_no])])
);

#[test]
fn a_probe_after_its_failed_clause_errors_the_run() {
    assert_eq!(
        reds(run_claim(&unwraps_twice::C, Tier::Fast)),
        [own(
            ww("silent"),
            Some("A"),
            Some(Error),
            Some("panicked: called `Option::unwrap()` on a `None` value")
        )]
    );
}

/// Asserts A only.
fn a_only_body(s: &Svc) {
    let status = s.status;
    clause(a_only::A, || assert_eq!(status, 200));
}
claim!(
    a_only,
    body = a_only_body,
    unreachable = broken,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, reply_no = bad_reply],
    clauses = Clauses::Named(&[k("A", &[], &[&status_500]), k("B", &[], &[&reply_no])])
);

#[test]
fn a_clause_never_asserted_is_red_not_reached() {
    assert_eq!(
        reds(run_claim(&a_only::C, Tier::Fast)),
        [
            unreached(own(faithful("ok"), Some("B"), Some(Error), None)),
            unreached(isolation(ww("status_500"), "A", "B", Error, None)),
            unreached(own(ww("reply_no"), Some("B"), Some(Error), None)),
        ]
    );
}

/// A service whose reply crashes the probe.
fn crashing_reply() -> Svc {
    svc(200, Some("crash"))
}
fn probe_errs_body(s: &Svc) {
    use probe_errs::{A, B};
    let status = s.status;
    clause(A, || assert_eq!(status, 200));
    let reply = match s.reply {
        Some("crash") => panic!("the probe crashed"),
        r => r,
    };
    clause(B, || assert_eq!(reply, Some("hi")));
}
claim!(
    probe_errs,
    body = probe_errs_body,
    unreachable = broken,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, crash = crashing_reply],
    clauses = Clauses::Named(&[k("A", &[], &[&status_500]), k("B", &[], &[&crash])])
);

#[test]
fn a_probe_erroring_in_its_own_clause_s_world_is_red_an_error() {
    assert_eq!(
        reds(run_claim(&probe_errs::C, Tier::Fast)),
        [
            own(
                ww("crash"),
                Some("B"),
                Some(Error),
                Some("panicked: the probe crashed")
            ),
            isolation(
                ww("crash"),
                "B",
                "A",
                Error,
                Some("panicked: the probe crashed")
            ),
        ]
    );
}

const UNNAMED: &str =
    "an unnamed nmax::asserting in a claim with clauses: name its clause with nmax::clause";

fn unnamed_body(s: &Svc) {
    use unnamed::{A, B};
    let (status, reply) = (s.status, s.reply);
    clause(A, || asserting(|| assert_eq!(status, 200)));
    clause(B, || assert_eq!(reply, Some("hi")));
}
claim!(
    unnamed,
    body = unnamed_body,
    unreachable = broken,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, reply_no = bad_reply],
    clauses = Clauses::Named(&[k("A", &[], &[&status_500]), k("B", &[], &[&reply_no])])
);

/// Every row of every run errors: the flag survives `clause` catching the
/// unwind, and A's own world is an error, not A failing.
#[test]
fn an_unnamed_asserting_inside_a_clause_errors_the_run() {
    let e = Some(UNNAMED);
    assert_eq!(
        reds(run_claim(&unnamed::C, Tier::Fast)),
        [
            own(faithful("ok"), Some("A"), Some(Error), e),
            own(faithful("ok"), Some("B"), Some(Error), e),
            own(ww("status_500"), Some("A"), Some(Error), e),
            isolation(ww("status_500"), "A", "B", Error, e),
            own(ww("reply_no"), Some("B"), Some(Error), e),
            isolation(ww("reply_no"), "B", "A", Error, e),
        ]
    );
}

fn nested_body(s: &Svc) {
    use nested::{A, B};
    let (status, reply) = (s.status, s.reply);
    clause(A, || {
        assert_eq!(status, 200);
        clause(B, || assert_eq!(reply, Some("hi")));
    });
}
claim!(
    nested,
    body = nested_body,
    unreachable = broken,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, reply_no = bad_reply],
    clauses = Clauses::Named(&[k("A", &[], &[&status_500]), k("B", &[], &[&reply_no])])
);

#[test]
fn a_clause_inside_a_clause_errors_the_run() {
    let e = Some("nmax::clause(B) inside another nmax::clause: each assertion is one clause's");
    // In A's world, A fails before the inner clause starts: B isn't
    // reached; in every other run the inner clause errors it.
    assert_eq!(
        reds(run_claim(&nested::C, Tier::Fast)),
        [
            own(faithful("ok"), Some("A"), Some(Error), e),
            own(faithful("ok"), Some("B"), Some(Error), e),
            unreached(isolation(ww("status_500"), "A", "B", Error, None)),
            own(ww("reply_no"), Some("B"), Some(Error), e),
            isolation(ww("reply_no"), "B", "A", Error, e),
        ]
    );
}

fn spawned_ignored_body(s: &Svc) {
    use spawned_ignored::{A, B};
    let (status, reply) = (s.status, s.reply);
    clause(A, || assert_eq!(status, 200));
    let _ = thread::spawn(move || clause(B, || assert_eq!(reply, Some("hi")))).join();
}
claim!(
    spawned_ignored,
    body = spawned_ignored_body,
    unreachable = broken,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, reply_no = bad_reply],
    clauses = Clauses::Named(&[k("A", &[], &[&status_500]), k("B", &[], &[&reply_no])])
);

#[test]
fn a_clause_on_a_spawned_thread_whose_join_is_ignored_is_not_reached() {
    assert_eq!(
        reds(run_claim(&spawned_ignored::C, Tier::Fast)),
        [
            unreached(own(faithful("ok"), Some("B"), Some(Error), None)),
            unreached(isolation(ww("status_500"), "A", "B", Error, None)),
            unreached(own(ww("reply_no"), Some("B"), Some(Error), None)),
        ]
    );
}

fn spawned_unwrapped_body(s: &Svc) {
    use spawned_unwrapped::{A, B};
    let (status, reply) = (s.status, s.reply);
    clause(A, || assert_eq!(status, 200));
    thread::spawn(move || clause(B, || assert_eq!(reply, Some("hi"))))
        .join()
        .unwrap();
}
claim!(
    spawned_unwrapped,
    body = spawned_unwrapped_body,
    unreachable = broken,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, reply_no = bad_reply],
    clauses = Clauses::Named(&[k("A", &[], &[&status_500]), k("B", &[], &[&reply_no])])
);

#[test]
fn a_clause_on_a_spawned_thread_whose_join_is_unwrapped_is_a_run_error() {
    let r = reds(run_claim(&spawned_unwrapped::C, Tier::Fast));
    let faithful_b = r
        .iter()
        .find(|r| {
            r.reason
                == Reason::Run {
                    run: faithful("ok"),
                    clause: Some("B".into()),
                    got: Some(Error),
                }
        })
        .expect("faithful clause B is red");
    assert!(
        faithful_b
            .cause
            .as_deref()
            .is_some_and(|c| c.starts_with("panicked: called `Result::unwrap()` on an `Err`")),
        "{faithful_b:?}"
    );
    assert!(r.iter().all(|r| r.reason.got() == Some(Error)), "{r:#?}");
}

fn resumed_body(s: &Svc) {
    use resumed::A;
    let (status, reply) = (s.status, s.reply);
    clause(A, || assert_eq!(status, 200));
    if let Err(p) = thread::spawn(move || asserting(|| assert_eq!(reply, Some("hi")))).join() {
        resume_unwind(p);
    }
}
claim!(
    resumed,
    body = resumed_body,
    unreachable = broken,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, reply_no = bad_reply],
    clauses = Clauses::Named(&[k("A", &[], &[&status_500]), k("B", &[], &[&reply_no])])
);

/// In B's world, the spawned thread's `asserting` fails and is passed on:
/// the run errors; B doesn't fail.
#[test]
fn an_assertion_passed_on_from_a_spawned_thread_errors_the_run() {
    let r = reds(run_claim(&resumed::C, Tier::Fast));
    let in_b_world = r
        .iter()
        .find(|r| r.reason.run() == &ww("reply_no") && matches!(r.reason, Reason::Run { .. }))
        .expect("B's world is red");
    assert_eq!(
        in_b_world.reason,
        Reason::Run {
            run: ww("reply_no"),
            clause: Some("B".into()),
            got: Some(Error)
        }
    );
    assert!(
        in_b_world.cause.as_deref().is_some_and(|c| c.starts_with(
            "an assertion outside nmax::clause reached the runner (passed on from a spawned thread?): assertion `left == right` failed"
        )),
        "{in_b_world:?}"
    );
}

/// The unreachable stand-in passes A and fails B: not a whole pass.
fn half_unreachable() -> Svc {
    bad_reply()
}
two_body!(unreachable_half_body, unreachable_half);
claim!(
    unreachable_half,
    body = unreachable_half_body,
    unreachable = half_unreachable,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, reply_no = bad_reply],
    clauses = Clauses::Named(&[k("A", &[], &[&status_500]), k("B", &[], &[&reply_no])])
);
two_body!(unreachable_whole_body, unreachable_whole);
claim!(
    unreachable_whole,
    body = unreachable_whole_body,
    unreachable = honest,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, reply_no = bad_reply],
    clauses = Clauses::Named(&[k("A", &[], &[&status_500]), k("B", &[], &[&reply_no])])
);

#[test]
fn an_unreachable_stand_in_passing_one_clause_of_two_is_green_and_both_red() {
    assert_eq!(run_claim(&unreachable_half::C, Tier::Fast), Ok(()));
    assert_eq!(
        reds(run_claim(&unreachable_whole::C, Tier::Fast)),
        [own(
            RunId::Unreachable("svc".into()),
            None,
            Some(Pass),
            None
        )]
    );
}

/// A one-clause body that never calls `asserting` (writer's call 5).
fn silent_body(s: &Svc) {
    let _ = s.status;
}
claim!(
    silent,
    body = silent_body,
    unreachable = broken,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status],
    clauses = Clauses::Statement {
        fails_if: &[&status_500]
    }
);

const NOT_REACHED_IMPLICIT: &str = "the test ended without running its assertion, nmax::asserting";

#[test]
fn a_one_clause_body_that_never_asserts_is_red_not_reached() {
    assert_eq!(
        reds(run_claim(&silent::C, Tier::Fast)),
        [
            unreached(own(
                faithful("ok"),
                None,
                Some(Error),
                Some(NOT_REACHED_IMPLICIT)
            )),
            unreached(own(
                ww("status_500"),
                None,
                Some(Error),
                Some(NOT_REACHED_IMPLICIT)
            )),
        ]
    );
}

/// An explicit single clause is one clause: its name is left out.
fn one_named_body(_: &Svc) {}
claim!(
    one_named,
    body = one_named_body,
    unreachable = broken,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status],
    clauses = Clauses::Named(&[k("A", &[], &[&status_500])])
);

#[test]
fn an_explicit_single_clause_never_asserted_is_red_unnamed() {
    assert_eq!(
        reds(run_claim(&one_named::C, Tier::Fast)),
        [
            unreached(own(faithful("ok"), None, Some(Error), None)),
            unreached(own(ww("status_500"), None, Some(Error), None)),
        ]
    );
}

/// Asserts with another claim's clause.
fn foreign_body(s: &Svc) {
    let status = s.status;
    clause(isolated::A, || assert_eq!(status, 200));
    clause(foreign::B, || ());
}
claim!(
    foreign,
    body = foreign_body,
    unreachable = broken,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, reply_no = bad_reply],
    clauses = Clauses::Named(&[k("A", &[], &[&status_500]), k("B", &[], &[&reply_no])])
);

#[test]
fn another_claim_s_clause_errors_the_run_with_its_cause() {
    let r = reds(run_claim(&foreign::C, Tier::Fast));
    let cause = "nmax::clause(A) of claim isolated ran in a run of claim foreign";
    assert_eq!(
        r[0],
        own(faithful("ok"), Some("A"), Some(Error), Some(cause))
    );
    assert!(
        r.iter()
            .all(|r| r.reason.got() == Some(Error) && r.cause.as_deref() == Some(cause)),
        "{r:#?}"
    );
}

// The control asserts its own clauses, under its own record; the claim
// its own.
two_body!(control_body, ctl);
claim!(
    ctl,
    body = control_body,
    unreachable = broken,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, reply_no = bad_reply],
    clauses = Clauses::Named(&[k("A", &[], &[&status_500]), k("B", &[], &[&reply_no])])
);
two_body!(with_control_body, with_control);
mod with_control {
    use super::*;
    pub const A: Clause = Clause {
        claim: "with_control",
        name: "A",
    };
    pub const B: Clause = Clause {
        claim: "with_control",
        name: "B",
    };
    pub static C: ClaimDecl<Svc> = ClaimDecl {
        id: "with_control",
        interface: &ctl::SVC,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: Some(&ctl::C),
        faithful: &[],
        clauses: Clauses::Named(&[
            k("A", &[], &[&ctl::status_500]),
            k("B", &[], &[&ctl::reply_no]),
        ]),
        body: with_control_body,
    };
}

#[test]
fn a_control_with_clauses_runs_under_its_own_record() {
    assert_eq!(run_claim(&with_control::C, Tier::Real), Ok(()));
    assert_eq!(run_claim(&with_control::C, Tier::Fast), Ok(()));
}

#[test]
fn a_body_with_clauses_called_directly_panics() {
    let r = catch_unwind(AssertUnwindSafe(|| isolated_body(&honest())));
    let p = r.expect_err("clause panics with no record");
    let m = p
        .downcast_ref::<String>()
        .expect("a formatted message")
        .clone();
    assert_eq!(
        m,
        "nmax::clause(A) ran outside a run of its claim isolated (a body with clauses can't be \
         called directly, nor assert on a thread it spawns or in a task the runtime polls outside \
         the body's own poll)"
    );
}

#[test]
fn a_failure_says_not_reached_where_a_clause_was_not_reached() {
    let text = |c| match run_claim(c, Tier::Fast) {
        Err(f) => f.to_string(),
        Ok(()) => panic!("expected red"),
    };
    assert_eq!(
        text(&a_only::C),
        "the claim's evidence doesn't hold:\
         \n  faithful stand-in ok, clause B: needs a pass, got not reached\
         \n  wrong-world stand-in status_500 (for clause A), clause B: needs a pass, got not reached\
         \n  wrong-world stand-in reply_no, clause B: needs an assertion failure, got not reached"
    );
    assert_eq!(
        text(&silent::C),
        "the claim's evidence doesn't hold:\
         \n  faithful stand-in ok: needs a pass, got not reached (the test ended without running its \
         assertion, nmax::asserting)\
         \n  wrong-world stand-in status_500: needs an assertion failure, got not reached (the test \
         ended without running its assertion, nmax::asserting)"
    );
}

fn no_credentials() -> Result<Svc, Box<dyn std::error::Error>> {
    Err("no credentials".into())
}
two_body!(unreal_body, unreal);
mod unreal {
    use super::*;
    pub const A: Clause = Clause {
        claim: "unreal",
        name: "A",
    };
    pub const B: Clause = Clause {
        claim: "unreal",
        name: "B",
    };
    pub static SVC: Interface<Svc> = Interface {
        about: "svc",
        real: no_credentials,
        unreachable: broken,
        version_probe: None,
        block_on: None,
    };
    #[allow(non_upper_case_globals)]
    pub static status_500: StandInDecl<Svc> = StandInDecl {
        id: "status_500",
        interface: &SVC,
        make: bad_status,
        depends_on: &[],
    };
    #[allow(non_upper_case_globals)]
    pub static reply_no: StandInDecl<Svc> = StandInDecl {
        id: "reply_no",
        interface: &SVC,
        make: bad_reply,
        depends_on: &[],
    };
    pub static C: ClaimDecl<Svc> = ClaimDecl {
        id: "unreal",
        interface: &SVC,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[],
        clauses: Clauses::Named(&[k("A", &[], &[&status_500]), k("B", &[], &[&reply_no])]),
        body: unreal_body,
    };
}

/// One reason for the run that didn't happen, not one per clause; and one
/// for each in-process run it skipped.
#[test]
fn a_failing_real_gives_one_reason_per_run_not_per_clause() {
    let skipped = Some("skipped: real() made no value");
    assert_eq!(
        reds(run_claim(&unreal::C, Tier::Real)),
        [
            own(
                RunId::Real,
                None,
                None,
                Some("real() failed: no credentials")
            ),
            own(RunId::InProcess("status_500".into()), None, None, skipped),
            own(RunId::InProcess("reply_no".into()), None, None, skipped),
        ]
    );
}

/// Runs, one at a time, a green claim with a dependent clause and two red
/// claims with a clause not reached; `run_lines_...` reads their blocks.
#[test]
#[ignore = "run by run_lines_say_not_reached_and_list_every_clause_on_green_runs_too"]
fn child_blocks_of_runs() {
    assert_eq!(run_claim(&needs::C, Tier::Fast), Ok(()));
    assert!(run_claim(&a_only::C, Tier::Fast).is_err());
    assert!(run_claim(&silent::C, Tier::Fast).is_err());
}

/// The line of `run` in the block of `claim`'s runs, and the lines under it
/// up to the next run; panics if the block or the run is missing.
fn run_lines<'a>(stderr: &'a str, claim: &str, run: &str) -> (&'a str, Vec<&'a str>) {
    let lines: Vec<&'a str> = stderr.lines().collect();
    let header = format!("nmax: {claim}: runs");
    let start = lines
        .iter()
        .position(|l| *l == header)
        .unwrap_or_else(|| panic!("no block of {claim}:\n{stderr}"));
    let block: Vec<&'a str> = lines[start + 1..]
        .iter()
        .copied()
        .take_while(|l| l.starts_with("  "))
        .collect();
    let at = block
        .iter()
        .position(|l| l.starts_with(&format!("  {run}: ")))
        .unwrap_or_else(|| panic!("no run {run} in {claim}'s block:\n{stderr}"));
    let under = block[at + 1..]
        .iter()
        .copied()
        .take_while(|l| l.starts_with("    "))
        .collect();
    (block[at], under)
}

/// A run whose clause wasn't reached says so, not "an error"; a claim with
/// two clauses lists each clause's state under every run, green ones
/// included. Control: the child passed, so each verdict was as expected.
#[test]
fn run_lines_say_not_reached_and_list_every_clause_on_green_runs_too() {
    let out = std::process::Command::new(std::env::current_exe().expect("the test binary's path"))
        .args([
            "--exact",
            "child_blocks_of_runs",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .output()
        .expect("the child ran");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "the child passed:\n{stderr}");

    let (line, under) = run_lines(&stderr, "needs", "faithful stand-in ok");
    assert_eq!(line, "  faithful stand-in ok: a pass");
    assert_eq!(under, ["    clause A: passed", "    clause B: passed"]);

    let (line, under) = run_lines(&stderr, "needs", "wrong-world stand-in silent");
    assert_eq!(
        line,
        "  wrong-world stand-in silent: an assertion failure, a clause not reached"
    );
    assert_eq!(under.len(), 3, "{under:#?}");
    assert!(
        under[0].starts_with("    clause A: failed at "),
        "{under:#?}"
    );
    assert_eq!(
        under[1..],
        [
            "      called `Option::unwrap()` on a `None` value",
            "    clause B: not reached"
        ]
    );

    let (line, under) = run_lines(&stderr, "a_only", "faithful stand-in ok");
    assert_eq!(line, "  faithful stand-in ok: a clause not reached");
    assert_eq!(under, ["    clause A: passed", "    clause B: not reached"]);

    let (line, under) = run_lines(&stderr, "silent", "faithful stand-in ok");
    assert_eq!(line, "  faithful stand-in ok: not reached");
    assert_eq!(
        under,
        ["    the test ended without running its assertion, nmax::asserting"]
    );

    assert!(
        !stderr.lines().any(|l| l.ends_with(": an error")),
        "{stderr}"
    );
}

/// A control whose A fails and whose B, needing A, is then not reached.
fn ctl_fails_body(s: &Svc) {
    use ctl_fails::{A, B};
    let status = s.status;
    let Some(()) = clause(A, || assert_eq!(status, 404)) else {
        return;
    };
    clause(B, || ());
}
claim!(
    ctl_fails,
    body = ctl_fails_body,
    unreachable = broken,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, reply_no = bad_reply],
    clauses = Clauses::Named(&[k("A", &[], &[&status_500]), k("B", &["A"], &[&reply_no])])
);
two_body!(failing_control_body, failing_control);
mod failing_control {
    use super::*;
    pub const A: Clause = Clause {
        claim: "failing_control",
        name: "A",
    };
    pub const B: Clause = Clause {
        claim: "failing_control",
        name: "B",
    };
    pub static C: ClaimDecl<Svc> = ClaimDecl {
        id: "failing_control",
        interface: &ctl_fails::SVC,
        scope: "a toy subject in this test process",
        version: nmax::DeclaredVersion::Any,
        depends_on: &[],
        control: Some(&ctl_fails::C),
        faithful: &[],
        clauses: Clauses::Named(&[
            k("A", &[], &[&ctl_fails::status_500]),
            k("B", &[], &[&ctl_fails::reply_no]),
        ]),
        body: failing_control_body,
    };
}

/// A whole run's reason says what its run line says: a control with a
/// failed clause and one not reached got both, not only "not reached".
#[test]
fn a_whole_run_s_reason_words_its_outcome_as_its_run_line_does() {
    let text = match run_claim(&failing_control::C, Tier::Real) {
        Err(f) => f.to_string(),
        Ok(()) => panic!("expected red"),
    };
    let line = text
        .lines()
        .find(|l| l.starts_with("  control ctl_fails: "))
        .unwrap_or_else(|| panic!("no control reason:\n{text}"));
    assert!(
        line.starts_with(
            "  control ctl_fails: needs a pass, got an assertion failure, a clause not reached"
        ),
        "{text}"
    );
}
