//! `run_claim` on claims with perturbations (Decision 37, writer's call 10):
//! wrong worlds made from the real value, run in the real tier only, after
//! the real run, judged with isolation. Over hand-built declarations of a
//! toy service, a status and a reply; red claims are hand-built so their
//! failing verdicts are this file's assertions.

use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

use Outcome::{AssertFail, Pass};
use nmax::{
    ClaimDecl, ClauseDecl, Clauses, Failure, Interface, Outcome, PerturbationDecl, Reason, Red,
    RunId, StandInDecl, Tier, WrongWorld,
};
use nmax::{Clause, asserting, clause, run_claim};

type Made = Result<Svc, Box<dyn std::error::Error>>;

/// A service's answer: a status and a reply. `boom`: its `Drop` panics.
struct Svc {
    status: u16,
    reply: &'static str,
    boom: bool,
}

impl Drop for Svc {
    fn drop(&mut self) {
        if self.boom && !std::thread::panicking() {
            panic!("boom on drop");
        }
    }
}

fn svc(status: u16, reply: &'static str) -> Svc {
    Svc {
        status,
        reply,
        boom: false,
    }
}
fn honest() -> Svc {
    svc(200, "hi")
}
fn bad_reply() -> Svc {
    svc(200, "no")
}
fn broken() -> Svc {
    svc(500, "no")
}
fn real_honest() -> Made {
    Ok(honest())
}

/// The real service restarted with its status broken: breaks A only.
fn status_down(real: &Svc) -> Made {
    Ok(svc(500, real.reply))
}
/// The real service as it is: breaks nothing.
fn unchanged(real: &Svc) -> Made {
    Ok(svc(real.status, real.reply))
}
/// Breaks both clauses.
fn everything_down(_: &Svc) -> Made {
    Ok(broken())
}

/// Declares, in a module `$m`, an interface whose real value `$real` makes,
/// a stand-in per `$stand_in = $make`, a perturbation per `$pert = $from`, and a
/// claim `C` with ID `$m`, body `$body` and clauses `$clauses`. The body
/// names its clauses through `A` and `B` (`Clause`s of claim `$m`).
macro_rules! claim {
    ($m:ident, body = $body:path, real = $real:path, faithful = [$($ok:ident),*],
     stand_ins = [$($stand_in:ident = $make:path),*], perturbations = [$($pert:ident = $from:path),*],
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
                real: $real,
                unreachable: broken,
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
            $(
                #[allow(non_upper_case_globals)]
                pub static $pert: PerturbationDecl<Svc> = PerturbationDecl {
                    id: stringify!($pert),
                    interface: &SVC,
                    make: $from,
                };
            )*
            pub static C: ClaimDecl<Svc> = ClaimDecl {
                id: stringify!($m),
                interface: &SVC,
                scope: "a toy subject in this test process",
                version: nmax::DeclaredVersion::Any,
                depends_on: &[],
                control: None,
                faithful: &[$(&$ok),*],
                clauses: $clauses,
                body: $body,
            };
        }
    };
}

/// Clause `name` with its wrong worlds.
const fn k(
    name: &'static str,
    fails_if: &'static [&'static dyn WrongWorld<Svc>],
) -> ClauseDecl<Svc> {
    ClauseDecl {
        name,
        text: "text",
        needs: &[],
        fails_if,
    }
}

/// The two-clause test: A, the status is 200; B, the reply is "hi".
macro_rules! two_body {
    ($name:ident, $m:ident) => {
        fn $name(s: &Svc) {
            use $m::{A, B};
            let (status, reply) = (s.status, s.reply);
            clause(A, || assert_eq!(status, 200));
            clause(B, || assert_eq!(reply, "hi"));
        }
    };
}

/// The one-clause test: the status is 200.
fn status_ok(s: &Svc) {
    let status = s.status;
    asserting(|| assert_eq!(status, 200));
}

fn reds(r: Result<(), Failure>) -> Vec<Red> {
    match r {
        Err(Failure::Red(reds)) => reds.into_iter().map(|r| Red { at: None, ..r }).collect(),
        other => panic!("expected red, got {other:?}"),
    }
}

/// A run's own reason, on clause `clause` (none: a one-clause claim).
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

fn pert(p: &str) -> RunId {
    RunId::Perturbation(p.into())
}

two_body!(isolated_body, isolated);
claim!(
    isolated,
    body = isolated_body,
    real = real_honest,
    faithful = [ok],
    stand_ins = [ok = honest, reply_no = bad_reply],
    perturbations = [status_500 = status_down],
    clauses = Clauses::Named(&[k("A", &[&status_500]), k("B", &[&reply_no])])
);

/// A's only wrong world is a perturbation: the fast tier is green without
/// it, and the real tier runs it.
#[test]
fn a_perturbation_breaking_only_its_clause_is_real_green() {
    assert_eq!(run_claim(&isolated::C, Tier::Fast), Ok(()));
    assert_eq!(run_claim(&isolated::C, Tier::Real), Ok(()));
}

two_body!(no_op_body, no_op);
claim!(
    no_op,
    body = no_op_body,
    real = real_honest,
    faithful = [ok],
    stand_ins = [ok = honest, reply_no = bad_reply],
    perturbations = [same = unchanged],
    clauses = Clauses::Named(&[k("A", &[&same]), k("B", &[&reply_no])])
);

#[test]
fn a_perturbation_that_changes_nothing_is_red_naming_it() {
    let r = reds(run_claim(&no_op::C, Tier::Real));
    assert_eq!(r, [own(pert("same"), Some("A"), Some(Pass), None)]);
    assert_eq!(
        r[0].reason.to_string(),
        "perturbation same in the claim's process, clause A: needs an assertion failure, got a pass"
    );
}

two_body!(careless_body, careless);
claim!(
    careless,
    body = careless_body,
    real = real_honest,
    faithful = [ok],
    stand_ins = [ok = honest, reply_no = bad_reply],
    perturbations = [all_down = everything_down],
    clauses = Clauses::Named(&[k("A", &[&all_down]), k("B", &[&reply_no])])
);

#[test]
fn a_perturbation_breaking_both_clauses_is_red_naming_the_other() {
    assert_eq!(
        reds(run_claim(&careless::C, Tier::Real)),
        [Red {
            reason: Reason::Isolation {
                run: pert("all_down"),
                filed: "A".into(),
                clause: "B".into(),
                got: Some(AssertFail),
            },
            got_shown: None,
            cause: Some(
                "assertion `left == right` failed\n  left: \"no\"\n right: \"hi\"".to_owned()
            ),
            at: None,
        }]
    );
}

fn no_second_instance(_: &Svc) -> Made {
    Err("no second instance".into())
}
claim!(
    factory_fails,
    body = status_ok,
    real = real_honest,
    faithful = [ok],
    stand_ins = [ok = honest],
    perturbations = [refused = no_second_instance],
    clauses = Clauses::Statement {
        fails_if: &[&refused]
    }
);

#[test]
fn a_failing_perturbation_factory_leaves_no_row_red() {
    assert_eq!(
        reds(run_claim(&factory_fails::C, Tier::Real)),
        [own(
            pert("refused"),
            None,
            None,
            Some("factory failed: no second instance")
        )]
    );
}

fn panics(_: &Svc) -> Made {
    panic!("no perturbation today")
}
claim!(
    factory_panics,
    body = status_ok,
    real = real_honest,
    faithful = [ok],
    stand_ins = [ok = honest],
    perturbations = [panicking = panics],
    clauses = Clauses::Statement {
        fails_if: &[&panicking]
    }
);

#[test]
fn a_panicking_perturbation_factory_leaves_no_row_red() {
    assert_eq!(
        reds(run_claim(&factory_panics::C, Tier::Real)),
        [own(
            pert("panicking"),
            None,
            None,
            Some("factory panicked: no perturbation today")
        )]
    );
}

/// The perturbed value's `Drop` panics.
fn armed(_: &Svc) -> Made {
    Ok(Svc {
        boom: true,
        ..svc(500, "hi")
    })
}
claim!(
    perturbed_drop,
    body = status_ok,
    real = real_honest,
    faithful = [ok],
    stand_ins = [ok = honest],
    perturbations = [boom = armed],
    clauses = Clauses::Statement { fails_if: &[&boom] }
);

#[test]
fn a_perturbed_value_whose_drop_panics_leaves_no_row_red() {
    let r = reds(run_claim(&perturbed_drop::C, Tier::Real));
    assert_eq!(r.len(), 1, "{r:?}");
    assert_eq!(
        r[0].reason,
        Reason::Run {
            run: pert("boom"),
            clause: None,
            got: None
        }
    );
    let cause = r[0].cause.as_deref().expect("a cause");
    assert!(
        cause.starts_with("assertion `left == right` failed")
            && cause.ends_with("; then drop panicked: boom on drop"),
        "{cause}"
    );
}

/// The real value's `Drop` panics.
fn real_armed() -> Made {
    Ok(Svc {
        boom: true,
        ..honest()
    })
}
claim!(
    real_drop,
    body = status_ok,
    real = real_armed,
    faithful = [ok],
    stand_ins = [ok = honest],
    perturbations = [status_500 = status_down],
    clauses = Clauses::Statement {
        fails_if: &[&status_500]
    }
);

/// Decision 33's order: the perturbation's value is its own, dropped before
/// the real value, so the real value's panicking drop spoils the real run
/// only.
#[test]
fn the_real_value_s_panicking_drop_leaves_the_perturbation_rows_recorded() {
    assert_eq!(
        reds(run_claim(&real_drop::C, Tier::Real)),
        [own(
            RunId::Real,
            None,
            None,
            Some("drop panicked: boom on drop")
        )]
    );
}

/// The factory's calls.
static MADE: AtomicUsize = AtomicUsize::new(0);
fn counted(real: &Svc) -> Made {
    MADE.fetch_add(1, SeqCst);
    status_down(real)
}
claim!(
    count,
    body = status_ok,
    real = real_honest,
    faithful = [ok],
    stand_ins = [ok = honest],
    perturbations = [counted_500 = counted],
    clauses = Clauses::Statement {
        fails_if: &[&counted_500]
    }
);

/// Control: the real tier, in the same test, calls the factory once.
#[test]
fn the_fast_tier_never_makes_a_perturbation() {
    assert_eq!(run_claim(&count::C, Tier::Fast), Ok(()));
    assert_eq!(MADE.load(SeqCst), 0);
    assert_eq!(run_claim(&count::C, Tier::Real), Ok(()));
    assert_eq!(MADE.load(SeqCst), 1);
}

fn offline() -> Made {
    Err("offline".into())
}
/// The factory's calls with no real value.
static MADE_OFFLINE: AtomicUsize = AtomicUsize::new(0);
fn counted_offline(real: &Svc) -> Made {
    MADE_OFFLINE.fetch_add(1, SeqCst);
    status_down(real)
}
claim!(
    no_real,
    body = status_ok,
    real = offline,
    faithful = [ok],
    stand_ins = [ok = honest],
    perturbations = [status_500 = counted_offline],
    clauses = Clauses::Statement {
        fails_if: &[&status_500]
    }
);

#[test]
fn real_failing_skips_every_perturbation() {
    assert_eq!(
        reds(run_claim(&no_real::C, Tier::Real)),
        [
            own(RunId::Real, None, None, Some("real() failed: offline")),
            own(
                pert("status_500"),
                None,
                None,
                Some("skipped: real() made no value")
            ),
        ]
    );
    assert_eq!(MADE_OFFLINE.load(SeqCst), 0);
}

/// A no-faithful claim with a control, over a value that logs its runs and
/// its drop.
mod order {
    use super::*;
    pub static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());
    fn log(s: String) {
        LOG.lock().unwrap().push(s);
    }
    pub struct Logged(pub u16, pub &'static str);
    impl Drop for Logged {
        fn drop(&mut self) {
            log(format!("drop {}", self.1));
        }
    }
    fn assert_ok(g: &Logged) {
        let status = g.0;
        asserting(|| assert_eq!(status, 200));
    }
    fn control_body(g: &Logged) {
        log(format!("control on {}", g.1));
        assert_ok(g);
    }
    fn body(g: &Logged) {
        log(format!("claim on {}", g.1));
        assert_ok(g);
    }
    fn real() -> Result<Logged, Box<dyn std::error::Error>> {
        log("make real".to_owned());
        Ok(Logged(200, "real"))
    }
    fn unreachable() -> Logged {
        Logged(500, "unreachable")
    }
    fn bad() -> Logged {
        log("make wrong".to_owned());
        Logged(500, "wrong")
    }
    fn first(real: &Logged) -> Result<Logged, Box<dyn std::error::Error>> {
        log(format!("make first from {}", real.1));
        Ok(Logged(500, "first"))
    }
    fn second(real: &Logged) -> Result<Logged, Box<dyn std::error::Error>> {
        log(format!("make second from {}", real.1));
        Ok(Logged(503, "second"))
    }
    static GEO: Interface<Logged> = Interface {
        about: "svc",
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
    static FIRST: PerturbationDecl<Logged> = PerturbationDecl {
        id: "first",
        interface: &GEO,
        make: first,
    };
    static SECOND: PerturbationDecl<Logged> = PerturbationDecl {
        id: "second",
        interface: &GEO,
        make: second,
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
            fails_if: &[&FIRST, &BAD, &SECOND, &FIRST],
        },
        body,
    };
}

/// Control, real, each distinct perturbation once, then each in-process
/// wrong-world stand-in, while the real value lives; each perturbed value is
/// dropped before the next factory call.
#[test]
fn perturbations_run_after_the_real_run_and_before_the_in_process_runs() {
    assert_eq!(run_claim(&order::C, Tier::Real), Ok(()));
    assert_eq!(
        *order::LOG.lock().unwrap(),
        [
            "make real",
            "control on real",
            "claim on real",
            "make first from real",
            "claim on first",
            "drop first",
            "make second from real",
            "claim on second",
            "drop second",
            "make wrong",
            "claim on wrong",
            "drop wrong",
            "drop real",
        ]
    );
}

two_body!(both_kinds_body, both_kinds);
claim!(
    both_kinds,
    body = both_kinds_body,
    real = real_honest,
    faithful = [ok],
    stand_ins = [
        ok = honest,
        stand_in_500 = broken_status,
        reply_no = bad_reply
    ],
    perturbations = [status_500 = status_down],
    clauses = Clauses::Named(&[k("A", &[&stand_in_500, &status_500]), k("B", &[&reply_no])])
);
fn broken_status() -> Svc {
    svc(500, "hi")
}

/// Runs the fast tier of claims whose clause has only a perturbation, and
/// of one whose clause also has a stand-in; `fast_tier_notes_...` reads its
/// stderr.
#[test]
#[ignore = "run by fast_tier_notes_a_clause_whose_wrong_world_is_only_a_perturbation"]
fn child_fast_tier_notes() {
    assert_eq!(run_claim(&isolated::C, Tier::Fast), Ok(()));
    assert_eq!(run_claim(&count::C, Tier::Fast), Ok(()));
    assert_eq!(run_claim(&both_kinds::C, Tier::Fast), Ok(()));
}

/// The note names the clause, except for a one-clause claim; a clause with
/// a stand-in gets none. Control: the child passed (the note isn't red), and
/// `both_kinds` reached its runs (its announce line).
#[test]
fn fast_tier_notes_a_clause_whose_wrong_world_is_only_a_perturbation() {
    let out = Command::new(std::env::current_exe().expect("the test binary's path"))
        .args([
            "--exact",
            "child_fast_tier_notes",
            "--ignored",
            "--nocapture",
        ])
        .output()
        .expect("the child ran");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "the child passed:\n{stderr}");
    assert!(
        stderr.contains("nmax: isolated: clause A: wrong world only in the real tier\n"),
        "{stderr}"
    );
    assert!(
        stderr.contains("nmax: count: wrong world only in the real tier\n"),
        "{stderr}"
    );
    assert!(
        stderr.contains("nmax: both_kinds: faithful stand-in ok\n"),
        "{stderr}"
    );
    assert!(!stderr.contains("nmax: both_kinds: clause"), "{stderr}");
    assert!(!stderr.contains("nmax: isolated: clause B"), "{stderr}");
}
