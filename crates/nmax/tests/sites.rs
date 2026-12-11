//! The report-only site note (Decision 41): per claim and tier, each
//! assertion site (a `clause` or `asserting` call, by its caller's
//! `file:line`) reached in the tier's passing runs that none of its clause's
//! wrong worlds in that tier failed is named on stderr, never red. Over
//! hand-built declarations of a toy service, a status and a reply; each
//! child test runs claims with every verdict asserted green, and the parent
//! reads its stderr.

use std::future::Future;
use std::pin::Pin;
use std::process::Command;
use std::task::{Context, Poll, Waker};

use nmax::{
    ClaimDecl, ClauseDecl, Clauses, Interface, PerturbationDecl, StandInDecl, Tier, WrongWorld,
};
use nmax::{Clause, asserting, clause, run_async, run_claim};

type Made = Result<Svc, Box<dyn std::error::Error>>;

/// A service's answer: a status and a reply.
struct Svc {
    status: u16,
    reply: &'static str,
}

fn svc(status: u16, reply: &'static str) -> Svc {
    Svc { status, reply }
}
fn honest() -> Svc {
    svc(200, "hi")
}
fn bad_status() -> Svc {
    svc(500, "hi")
}
fn bad_reply() -> Svc {
    svc(200, "no")
}
/// The unreachable stand-in: a status out of range, which only it breaks in
/// `uncovered_body`'s second site.
fn broken() -> Svc {
    svc(700, "no")
}
fn real_honest() -> Made {
    Ok(honest())
}
/// The real service with its status broken.
fn status_down(real: &Svc) -> Made {
    Ok(svc(500, real.reply))
}

/// Declares, in a module `$m`, an interface whose real value `$real` makes
/// (`real_honest` if left out), a stand-in per `$stand_in = $make`, a perturbation
/// per `$pert = $from`, and a claim `C` with ID `$m`, body `$body` and
/// clauses `$clauses`. The body names its clauses through `A` and `B`
/// (`Clause`s of claim `$m`).
macro_rules! claim {
    ($m:ident, $(real = $real:path,)? body = $body:path, faithful = [$($ok:ident),*],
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
                real: {
                    #[allow(unused_variables)]
                    let real: fn() -> Made = real_honest;
                    $(let real: fn() -> Made = $real;)?
                    real
                },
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

/// The line of A's first site in `uncovered_body`, which its worlds fail.
const UNCOVERED_FAILS_AT: u32 = line!() + 9;
/// The line of A's second site, which no wrong world fails (only the unreachable
/// stand-in, which isn't one); the call spans lines, so its site (the call) and
/// its check's panic location differ.
const UNCOVERED_AT: u32 = line!() + 6;

fn uncovered_body(s: &Svc) {
    use uncovered::{A, B};
    let (status, reply) = (s.status, s.reply);
    clause(A, || assert_eq!(status, 200));
    clause(A, || {
        assert!(status < 600, "a status");
    });
    clause(B, || assert_eq!(reply, "hi"));
}
claim!(
    uncovered,
    body = uncovered_body,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, reply_no = bad_reply],
    perturbations = [down = status_down],
    clauses = Clauses::Named(&[k("A", &[&status_500, &down]), k("B", &[&reply_no])])
);

/// The line of the second `asserting` in `one_clause_body`, which only the
/// reply breaks.
const ONE_AT: u32 = line!() + 5;

fn one_clause_body(s: &Svc) {
    let (status, reply) = (s.status, s.reply);
    asserting(|| assert_eq!(status, 200));
    asserting(|| assert_eq!(reply, "hi"));
}
claim!(
    one_clause,
    body = one_clause_body,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status],
    perturbations = [],
    clauses = Clauses::Statement {
        fails_if: &[&status_500]
    }
);

// No faithful stand-in: the fast tier has no passing run, the real tier runs the
// wrong-world stand-in in process.
claim!(
    in_process,
    body = one_clause_body,
    faithful = [],
    stand_ins = [status_500 = bad_status],
    perturbations = [],
    clauses = Clauses::Statement {
        fails_if: &[&status_500]
    }
);

/// Runs, green in both tiers, claims each with a site no wrong world of a
/// tier fails; `a_site_no_wrong_world_fails_...` reads its stderr.
#[test]
#[ignore = "run by a_site_no_wrong_world_fails_is_noted_and_the_claim_stays_green"]
fn child_noted() {
    assert_eq!(run_claim(&uncovered::C, Tier::Fast), Ok(()));
    assert_eq!(run_claim(&uncovered::C, Tier::Real), Ok(()));
    assert_eq!(run_claim(&one_clause::C, Tier::Fast), Ok(()));
    assert_eq!(run_claim(&one_clause::C, Tier::Real), Ok(()));
    assert_eq!(run_claim(&in_process::C, Tier::Fast), Ok(()));
    assert_eq!(run_claim(&in_process::C, Tier::Real), Ok(()));
}

/// Runs the ignored child test `name` alone under `--nocapture`; its
/// stderr, once it passed.
fn child(name: &str) -> String {
    let out = Command::new(std::env::current_exe().expect("the test binary's path"))
        .args(["--exact", name, "--ignored", "--nocapture"])
        .output()
        .expect("the child ran");
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(out.status.success(), "the child passed:\n{stderr}");
    stderr
}

/// The site notes in `stderr`, in order.
fn notes(stderr: &str) -> Vec<&str> {
    stderr
        .lines()
        .filter(|l| l.contains("failed in no wrong world"))
        .collect()
}

/// A site reached in a tier's passing runs that no wrong world of that tier
/// fails is noted once per tier, naming the call's `file:line` (the clause
/// only in a claim with several); every verdict stays green (the child
/// passed). A tier where the clause has no wrong world (the real tier with a
/// faithful stand-in and no perturbation) or no passing run (the fast tier
/// without a faithful stand-in) notes nothing. The run lines still say where
/// each wrong world's check panicked.
#[test]
fn a_site_no_wrong_world_fails_is_noted_and_the_claim_stays_green() {
    let stderr = child("child_noted");
    let at = |line: u32| format!("{}:{line}", file!());
    let uncovered = format!(
        "nmax: uncovered: clause A: the assertion at {} failed in no wrong world of this tier",
        at(UNCOVERED_AT)
    );
    let one = |claim: &str| {
        format!(
            "nmax: {claim}: the assertion at {} failed in no wrong world of this tier",
            at(ONE_AT)
        )
    };
    assert_eq!(
        notes(&stderr),
        [
            uncovered.as_str(),
            uncovered.as_str(),
            one("one_clause").as_str(),
            one("in_process").as_str(),
        ],
        "{stderr}"
    );
    let failed_at = format!("    clause A: failed at {}:", at(UNCOVERED_FAILS_AT));
    for run in [
        "  wrong-world stand-in status_500: ",
        "  perturbation down in the claim's process: ",
    ] {
        let i = stderr
            .lines()
            .position(|l| l.starts_with(run))
            .unwrap_or_else(|| panic!("no run line {run:?}:\n{stderr}"));
        let under = stderr
            .lines()
            .nth(i + 1)
            .unwrap_or_else(|| panic!("no line under {run:?}:\n{stderr}"));
        assert!(
            under.starts_with(&failed_at),
            "{run:?} under {failed_at:?}:\n{stderr}"
        );
    }
}

/// A's two sites: one world fails both in one run (soft clauses: the
/// second site's failure counts, not only the first). A third site, reached
/// only off the faithful path (the wrong world and the unreachable stand-in), passes
/// there: no passing run reaches it.
fn covered_body(s: &Svc) {
    use covered::{A, B};
    let (status, reply) = (s.status, s.reply);
    clause(A, || assert_eq!(status, 200));
    clause(A, || assert_ne!(status, 500));
    if status != 200 {
        clause(A, || assert!(status >= 100));
    }
    clause(B, || assert_eq!(reply, "hi"));
}
claim!(
    covered,
    body = covered_body,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, reply_no = bad_reply],
    perturbations = [],
    clauses = Clauses::Named(&[k("A", &[&status_500]), k("B", &[&reply_no])])
);

/// Two sites, each failed by its own world.
fn covered_one_body(s: &Svc) {
    let (status, reply) = (s.status, s.reply);
    asserting(|| assert_eq!(status, 200));
    asserting(|| assert_eq!(reply, "hi"));
}
claim!(
    covered_one,
    body = covered_one_body,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, reply_no = bad_reply],
    perturbations = [],
    clauses = Clauses::Statement {
        fails_if: &[&status_500, &reply_no]
    }
);

/// Runs, green in both tiers, claims whose every site some wrong world
/// fails; `every_site_some_world_fails_...` reads its stderr.
#[test]
#[ignore = "run by every_site_some_world_fails_notes_nothing"]
fn child_covered() {
    assert_eq!(run_claim(&covered::C, Tier::Fast), Ok(()));
    assert_eq!(run_claim(&covered::C, Tier::Real), Ok(()));
    assert_eq!(run_claim(&covered_one::C, Tier::Fast), Ok(()));
    assert_eq!(run_claim(&covered_one::C, Tier::Real), Ok(()));
}

/// No note when every site is failed by some world of the tier, or when a
/// tier has no wrong world for the clause. Control: the child passed, and
/// each claim's runs happened in both tiers (their blocks and the worlds'
/// and real runs' lines).
#[test]
fn every_site_some_world_fails_notes_nothing() {
    let stderr = child("child_covered");
    assert_eq!(notes(&stderr), Vec::<&str>::new(), "{stderr}");
    for claim in ["covered", "covered_one"] {
        let header = format!("nmax: {claim}: runs");
        assert_eq!(
            stderr.lines().filter(|l| *l == header).count(),
            2,
            "{stderr}"
        );
        for run in [
            "faithful stand-in ok",
            "wrong-world stand-in status_500",
            "wrong-world stand-in reply_no",
            "the real system",
        ] {
            assert!(
                stderr.contains(&format!("nmax: {claim}: {run}\n")),
                "{claim}: {run}:\n{stderr}"
            );
        }
    }
}

fn real_bad_reply() -> Made {
    Ok(bad_reply())
}
/// A factory that fails: its perturbation's run doesn't happen.
fn no_variant(_: &Svc) -> Made {
    Err("no variant".into())
}

// The real run fails at `one_clause_body`'s second site, which no wrong
// world fails: red, and no note beside the red.
claim!(
    red_real,
    real = real_bad_reply,
    body = one_clause_body,
    faithful = [ok],
    stand_ins = [ok = honest],
    perturbations = [down = status_down],
    clauses = Clauses::Statement { fails_if: &[&down] }
);

// The clause's only real-tier world doesn't happen: red, and no note for
// the sites the passing real run reached.
claim!(
    unrun,
    body = one_clause_body,
    faithful = [ok],
    stand_ins = [ok = honest],
    perturbations = [nothing = no_variant],
    clauses = Clauses::Statement {
        fails_if: &[&nothing]
    }
);

/// Runs real tiers that are red; `a_red_run_or_unrun_worlds_...` reads its
/// stderr.
#[test]
#[ignore = "run by a_red_run_or_unrun_worlds_note_nothing"]
fn child_red() {
    assert!(run_claim(&red_real::C, Tier::Real).is_err());
    assert!(run_claim(&unrun::C, Tier::Real).is_err());
}

/// Notes come only from runs that passed, and only for a clause some of
/// whose wrong-world runs happened. Control: the child passed (both red),
/// the real run of `red_real` reached the site, failing there, and `unrun`'s
/// real run passed while its perturbation didn't run.
#[test]
fn a_red_run_or_unrun_worlds_note_nothing() {
    let stderr = child("child_red");
    assert_eq!(notes(&stderr), Vec::<&str>::new(), "{stderr}");
    let block = |claim: &str| {
        let header = format!("nmax: {claim}: runs");
        let i = stderr
            .find(&header)
            .unwrap_or_else(|| panic!("no block of {claim}:\n{stderr}"));
        stderr[i..].to_owned()
    };
    assert!(
        block("red_real").contains(&format!(
            "\n  the real system: an assertion failure at {}:{ONE_AT}:",
            file!()
        )),
        "{stderr}"
    );
    let unrun = block("unrun");
    assert!(unrun.contains("\n  the real system: a pass\n"), "{stderr}");
    assert!(
        unrun.contains("\n  perturbation nothing in the claim's process: didn't run\n"),
        "{stderr}"
    );
}

/// The line of the faithful path's site in `branch_body`.
const BRANCH_AT: u32 = line!() + 6;

/// A 200 checks the reply; anything else only that the status is in range.
fn branch_body(s: &Svc) {
    let (status, reply) = (s.status, s.reply);
    if status == 200 {
        asserting(|| assert_eq!(reply, "hi"));
    } else {
        asserting(|| assert!(status < 600));
    }
}

// Its wrong world takes the other branch and passes there: red.
claim!(
    branch,
    body = branch_body,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status],
    perturbations = [],
    clauses = Clauses::Statement {
        fails_if: &[&status_500]
    }
);

/// Runs a fast tier whose wrong world passes; `only_passing_faithful_...`
/// reads its stderr.
#[test]
#[ignore = "run by only_passing_faithful_or_real_runs_give_sites"]
fn child_world_passes() {
    assert!(run_claim(&branch::C, Tier::Fast).is_err());
}

/// A site reached only in a run other than the faithful and real ones (here
/// a wrong world that passed) isn't noted; the faithful run's site, which
/// the wrong world never reached, is. Control: the child passed (red), and
/// the wrong world's run line says it passed.
#[test]
fn only_passing_faithful_or_real_runs_give_sites() {
    let stderr = child("child_world_passes");
    let note = format!(
        "nmax: branch: the assertion at {}:{BRANCH_AT} failed in no wrong world of this tier",
        file!()
    );
    assert_eq!(notes(&stderr), [note.as_str()], "{stderr}");
    assert!(
        stderr.contains("\n  wrong-world stand-in status_500: a pass\n"),
        "{stderr}"
    );
}

/// The test executor (M4's pattern): polls `main` on the calling thread
/// with a no-op waker until it is ready.
fn block_on(main: Pin<Box<dyn Future<Output = ()> + '_>>) {
    let mut main = main;
    let mut cx = Context::from_waker(Waker::noop());
    for _ in 0..1000 {
        if main.as_mut().poll(&mut cx).is_ready() {
            return;
        }
    }
    panic!("the test executor: the future made no progress in 1000 rounds");
}

/// Pending once, then ready: the body's next statement runs in a later
/// poll.
async fn yield_now() {
    let mut yielded = false;
    std::future::poll_fn(move |_| {
        if yielded {
            Poll::Ready(())
        } else {
            yielded = true;
            Poll::Pending
        }
    })
    .await;
}

/// The line of A's second site in `async_sites`, which no wrong world fails.
const ASYNC_AT: u32 = line!() + 9;

/// A's two sites and B's, each in its own poll.
async fn async_sites(s: &Svc) {
    use in_async::{A, B};
    let (status, reply) = (s.status, s.reply);
    yield_now().await;
    clause(A, || assert_eq!(status, 200));
    yield_now().await;
    clause(A, || assert!(status < 600));
    yield_now().await;
    clause(B, || assert_eq!(reply, "hi"));
}
/// The sync body: the async one through `run_async`, as `#[nmax::claim]`
/// writes it for an `async fn`.
fn in_async_body(s: &Svc) {
    run_async(block_on, Box::pin(async_sites(s)));
}
claim!(
    in_async,
    body = in_async_body,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, reply_no = bad_reply],
    perturbations = [],
    clauses = Clauses::Named(&[k("A", &[&status_500]), k("B", &[&reply_no])])
);

/// Two `clause(A, …)` calls in one expansion.
macro_rules! check_a_twice {
    ($m:ident, $first:expr, $second:expr) => {{
        clause($m::A, || assert!($first));
        clause($m::A, || assert!($second));
    }};
}

/// The line of the second invocation in `macro_body`, which no wrong world
/// fails.
const MACRO_AT: u32 = line!() + 7;

/// Two invocations: the status world fails both checks of the first, and
/// neither of the second.
fn macro_body(s: &Svc) {
    let (status, reply) = (s.status, s.reply);
    check_a_twice!(in_macro, status == 200, status != 500);
    check_a_twice!(in_macro, status < 600, !reply.is_empty());
    clause(in_macro::B, || assert_eq!(reply, "hi"));
}
claim!(
    in_macro,
    body = macro_body,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, reply_no = bad_reply],
    perturbations = [],
    clauses = Clauses::Named(&[k("A", &[&status_500]), k("B", &[&reply_no])])
);

/// Runs, green, an async claim and a claim asserting through a macro;
/// `sites_in_async_and_macro_bodies_...` reads its stderr.
#[test]
#[ignore = "run by sites_in_async_and_macro_bodies_are_the_caller_s_lines"]
fn child_async_and_macro() {
    assert_eq!(run_claim(&in_async::C, Tier::Fast), Ok(()));
    assert_eq!(run_claim(&in_macro::C, Tier::Fast), Ok(()));
}

/// In an async body run through `run_async`, a site is the `clause` call's
/// own line. In a `macro_rules!` body, each invocation is one site at the
/// invocation's line: both calls of the second are noted once, there, and
/// the first, whose checks the wrong world fails, isn't. Control: the child
/// passed, so both claims ran green.
#[test]
fn sites_in_async_and_macro_bodies_are_the_caller_s_lines() {
    let stderr = child("child_async_and_macro");
    let note = |claim: &str, line: u32| {
        format!(
            "nmax: {claim}: clause A: the assertion at {}:{line} failed in no wrong world of this \
             tier",
            file!()
        )
    };
    assert_eq!(
        notes(&stderr),
        [
            note("in_async", ASYNC_AT).as_str(),
            note("in_macro", MACRO_AT).as_str()
        ],
        "{stderr}"
    );
}

/// The line of A's one site in `fail_then_pass_body`.
const FAIL_THEN_PASS_AT: u32 = line!() + 8;

/// A's one site, checked once per status: in the status world the 500
/// fails it, then the 200 passes it, in the same run.
fn fail_then_pass_body(s: &Svc) {
    use fail_then_pass::{A, B};
    let (status, reply) = (s.status, s.reply);
    for st in [status, 200] {
        clause(A, || assert_eq!(st, 200));
    }
    clause(B, || assert_eq!(reply, "hi"));
}
claim!(
    fail_then_pass,
    body = fail_then_pass_body,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, reply_no = bad_reply],
    perturbations = [],
    clauses = Clauses::Named(&[k("A", &[&status_500]), k("B", &[&reply_no])])
);

/// Runs, green, a claim whose wrong world fails a site and then passes it;
/// `a_site_failed_then_passed_...` reads its stderr.
#[test]
#[ignore = "run by a_site_failed_then_passed_in_one_run_counts_as_failed"]
fn child_fail_then_pass() {
    assert_eq!(run_claim(&fail_then_pass::C, Tier::Fast), Ok(()));
}

/// A site that a wrong world's run fails and then passes counts as failed
/// in that world: no note. Control: the child passed, the faithful run
/// reached the site, and the wrong world's run line says clause A failed
/// there.
#[test]
fn a_site_failed_then_passed_in_one_run_counts_as_failed() {
    let stderr = child("child_fail_then_pass");
    assert_eq!(notes(&stderr), Vec::<&str>::new(), "{stderr}");
    assert!(
        stderr.contains("\n  faithful stand-in ok: a pass\n"),
        "{stderr}"
    );
    let run = "  wrong-world stand-in status_500: ";
    let i = stderr
        .lines()
        .position(|l| l.starts_with(run))
        .unwrap_or_else(|| panic!("no run line {run:?}:\n{stderr}"));
    let under = stderr
        .lines()
        .nth(i + 1)
        .unwrap_or_else(|| panic!("no line under {run:?}:\n{stderr}"));
    let failed_at = format!("    clause A: failed at {}:{FAIL_THEN_PASS_AT}:", file!());
    assert!(under.starts_with(&failed_at), "{failed_at:?}:\n{stderr}");
}
