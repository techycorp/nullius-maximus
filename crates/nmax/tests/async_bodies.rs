//! Async claim bodies (writer's call 7) on a test-local std executor: each
//! async claim matches its sync twin, a `clause` in a task the executor
//! polls outside the body's own poll is not reached, a task left over from
//! one run isn't counted in the next, and another claim's clause, asserted
//! by the body or by a task polled inside the body's poll, errors the run. Red claims are hand-built so
//! their failing verdicts are this file's assertions; the macro-declared
//! async claims at the end are green, through their generated tests.

use std::panic::catch_unwind;

use Outcome::{AssertFail, Error, Pass};
use nmax::{
    ClaimDecl, ClauseDecl, Clauses, Failure, Interface, Outcome, Reason, Red, RunId, StandInDecl,
    Tier, WrongWorld,
};
use nmax::{Clause, asserting, clause, run_async, run_claim};

/// A single-threaded executor on std alone, sharing one task queue per
/// thread across every `block_on`, as a process-wide `current_thread`
/// runtime does. `block_on` polls the queued tasks before each poll of
/// its future, so a task left over from an earlier `block_on` is polled
/// during the next one, outside that future's poll.
mod executor {
    use std::cell::RefCell;
    use std::future::Future;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::pin::Pin;
    use std::rc::Rc;
    use std::task::{Context, Poll, Waker};

    type Task = Pin<Box<dyn Future<Output = ()>>>;

    type Queue = &'static std::thread::LocalKey<RefCell<Vec<Task>>>;

    thread_local! {
        /// The shared queue `block_on` drives.
        static QUEUE: RefCell<Vec<Task>> = const { RefCell::new(Vec::new()) };
        /// A queue only a body drives, inside its own poll (as a `LocalSet`
        /// it owns).
        static LOCAL: RefCell<Vec<Task>> = const { RefCell::new(Vec::new()) };
        static PANICS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    fn message(p: &(dyn std::any::Any + Send)) -> String {
        p.downcast_ref::<String>()
            .cloned()
            .or_else(|| p.downcast_ref::<&str>().map(|s| (*s).to_owned()))
            .unwrap_or_else(|| "a panic with no message".to_owned())
    }

    /// A spawned task's result: its value, or its panic's message.
    pub struct JoinHandle<T>(Rc<RefCell<Option<Result<T, String>>>>);

    impl<T> Future for JoinHandle<T> {
        type Output = Result<T, String>;
        fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Self::Output> {
            match self.0.borrow_mut().take() {
                Some(r) => Poll::Ready(r),
                None => Poll::Pending,
            }
        }
    }

    /// Queues `f` on the shared queue; a panic while it is polled ends
    /// it, kept for `reset`.
    pub fn spawn<T: 'static>(f: impl Future<Output = T> + 'static) -> JoinHandle<T> {
        spawn_on(&QUEUE, f)
    }

    /// Queues `f` on the body's own queue, which `run_local` drives.
    pub fn spawn_local<T: 'static>(f: impl Future<Output = T> + 'static) -> JoinHandle<T> {
        spawn_on(&LOCAL, f)
    }

    fn spawn_on<T: 'static>(queue: Queue, f: impl Future<Output = T> + 'static) -> JoinHandle<T> {
        let slot = Rc::new(RefCell::new(None));
        let out = Rc::clone(&slot);
        let mut f = Box::pin(f);
        let task = std::future::poll_fn(move |cx| {
            match catch_unwind(AssertUnwindSafe(|| f.as_mut().poll(cx))) {
                Ok(Poll::Pending) => return Poll::Pending,
                Ok(Poll::Ready(v)) => *out.borrow_mut() = Some(Ok(v)),
                Err(p) => {
                    let m = message(p.as_ref());
                    PANICS.with(|ps| ps.borrow_mut().push(m.clone()));
                    *out.borrow_mut() = Some(Err(m));
                }
            }
            Poll::Ready(())
        });
        queue.with(|q| q.borrow_mut().push(Box::pin(task)));
        JoinHandle(slot)
    }

    /// Polls each task on `queue` once; those still pending stay queued.
    fn run(queue: Queue) {
        let tasks = queue.with(|q| std::mem::take(&mut *q.borrow_mut()));
        let mut cx = Context::from_waker(Waker::noop());
        for mut t in tasks {
            if t.as_mut().poll(&mut cx).is_pending() {
                queue.with(|q| q.borrow_mut().push(t));
            }
        }
    }

    /// Polls each task on the body's own queue once.
    pub fn run_local() {
        run(&LOCAL);
    }

    /// Runs `main` to completion: queued tasks, then `main`, until `main`
    /// is ready. Leaves tasks still queued for the next `block_on`.
    pub fn block_on(main: Pin<Box<dyn Future<Output = ()> + '_>>) {
        let mut main = main;
        let mut cx = Context::from_waker(Waker::noop());
        for _ in 0..1000 {
            run(&QUEUE);
            if main.as_mut().poll(&mut cx).is_ready() {
                return;
            }
        }
        panic!("the test executor: the future made no progress in 1000 rounds");
    }

    /// The queued tasks' count.
    pub fn queued() -> usize {
        QUEUE.with(|q| q.borrow().len())
    }

    /// Drops every queued task unpolled, on both queues, and returns and
    /// clears the kept panics.
    pub fn reset() -> Vec<String> {
        QUEUE.with(|q| q.borrow_mut().clear());
        LOCAL.with(|q| q.borrow_mut().clear());
        PANICS.with(|ps| std::mem::take(&mut *ps.borrow_mut()))
    }

    /// Pending on its first poll, ready on the second.
    pub async fn yield_now() {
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
}

use executor::yield_now;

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
/// Careless: breaks both clauses.
fn broken() -> Svc {
    svc(500, Some("no"))
}
fn real_honest() -> Result<Svc, Box<dyn std::error::Error>> {
    Ok(honest())
}

/// Declares, in a module `$m`, an interface whose unreachable stand-in is `$unreachable`, a
/// stand-in per `$stand_in = $make`, and a claim `C` with ID `$m` and body `$body`,
/// whose clauses are `$clauses`. The body names its clauses through `A`
/// and `B` (`Clause`s of claim `$m`).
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
                block_on: Some(executor::block_on),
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

/// Clause `name` with its wrong-world stand-ins.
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

/// Two clauses, A (`$a`) and B (`$b`), each with its own wrong world.
macro_rules! two_clauses {
    ($a:ident, $b:ident) => {
        Clauses::Named(&[k("A", &[&$a]), k("B", &[&$b])])
    };
}

/// An async body's sync adapter, as `#[nmax::claim]` writes it: the body's
/// future, boxed, run through the interface's `block_on`.
macro_rules! adapter {
    ($name:ident, $body:path) => {
        fn $name(s: &Svc) {
            run_async(executor::block_on, Box::pin($body(s)));
        }
    };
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

/// A: the status is 200; B: the reply is "hi". Sync.
fn sync_two(s: &Svc, a: Clause, b: Clause) {
    let (status, reply) = (s.status, s.reply);
    clause(a, || assert_eq!(status, 200));
    clause(b, || assert_eq!(reply, Some("hi")));
}

/// The same test, async: each probe after a yield, so the body's future
/// is polled more than once.
async fn async_two(s: &Svc, a: Clause, b: Clause) {
    yield_now().await;
    let status = s.status;
    clause(a, || assert_eq!(status, 200));
    yield_now().await;
    let reply = s.reply;
    clause(b, || assert_eq!(reply, Some("hi")));
}

/// Declares the sync twin `$sync` and the async claim `$async` of one test
/// (`sync_two` / `async_two`), each on its own stand-ins made by `$stand_ins`.
macro_rules! twins {
    ($sync:ident, $async:ident, unreachable = $unreachable:path, faithful = [$($ok:ident),*],
     stand_ins = [$($stand_in:ident = $make:path),*], a = $a:ident, b = $b:ident) => {
        mod $sync {
            use super::*;
            fn body(s: &Svc) {
                sync_two(s, inner::A, inner::B);
            }
            claim!(inner, body = body, unreachable = $unreachable, control = None,
                faithful = [$($ok),*], stand_ins = [$($stand_in = $make),*],
                clauses = two_clauses!($a, $b));
            pub use inner::C;
        }
        mod $async {
            use super::*;
            async fn body(s: &Svc) {
                async_two(s, inner::A, inner::B).await;
            }
            adapter!(sync_body, body);
            claim!(inner, body = sync_body, unreachable = $unreachable, control = None,
                faithful = [$($ok),*], stand_ins = [$($stand_in = $make),*],
                clauses = two_clauses!($a, $b));
            pub use inner::C;
        }
    };
}

twins!(
    isolated_sync,
    isolated_async,
    unreachable = broken,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, reply_no = bad_reply],
    a = status_500,
    b = reply_no
);

#[test]
fn an_async_claim_whose_worlds_each_break_one_clause_is_green_like_its_sync_twin() {
    for tier in [Tier::Fast, Tier::Real] {
        assert_eq!(run_claim(&isolated_sync::C, tier), Ok(()), "{tier:?}");
        assert_eq!(run_claim(&isolated_async::C, tier), Ok(()), "{tier:?}");
    }
}

twins!(
    careless_sync,
    careless_async,
    unreachable = broken,
    faithful = [ok],
    stand_ins = [ok = honest, both = broken, reply_no = bad_reply],
    a = both,
    b = reply_no
);

#[test]
fn an_async_claim_s_careless_world_is_red_like_its_sync_twin() {
    let want = [isolation(
        ww("both"),
        "A",
        "B",
        AssertFail,
        Some("assertion `left == right` failed\n  left: Some(\"no\")\n right: Some(\"hi\")"),
    )];
    assert_eq!(reds(run_claim(&careless_sync::C, Tier::Fast)), want);
    assert_eq!(reds(run_claim(&careless_async::C, Tier::Fast)), want);
}

/// Asserts A only.
fn sync_a_only(s: &Svc, a: Clause) {
    let status = s.status;
    clause(a, || assert_eq!(status, 200));
}
async fn async_a_only(s: &Svc) {
    yield_now().await;
    let status = s.status;
    clause(a_only_async::A, || assert_eq!(status, 200));
}
fn a_only_sync_body(s: &Svc) {
    sync_a_only(s, a_only_sync::A);
}
adapter!(a_only_async_body, async_a_only);
claim!(
    a_only_sync,
    body = a_only_sync_body,
    unreachable = broken,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, reply_no = bad_reply],
    clauses = two_clauses!(status_500, reply_no)
);
claim!(
    a_only_async,
    body = a_only_async_body,
    unreachable = broken,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, reply_no = bad_reply],
    clauses = two_clauses!(status_500, reply_no)
);

/// B not reached in every run that judges it.
fn b_not_reached() -> [Red; 3] {
    [
        unreached(own(faithful("ok"), Some("B"), Some(Error), None)),
        unreached(isolation(ww("status_500"), "A", "B", Error, None)),
        unreached(own(ww("reply_no"), Some("B"), Some(Error), None)),
    ]
}

#[test]
fn an_async_claim_s_clause_never_asserted_is_red_not_reached_like_its_sync_twin() {
    assert_eq!(
        reds(run_claim(&a_only_sync::C, Tier::Fast)),
        b_not_reached()
    );
    assert_eq!(
        reds(run_claim(&a_only_async::C, Tier::Fast)),
        b_not_reached()
    );
}

// The unreachable stand-in passes both clauses: the unreachable run, through the adapter
// too, is red like its sync twin's.
twins!(
    unreachable_sync,
    unreachable_async,
    unreachable = honest,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, reply_no = bad_reply],
    a = status_500,
    b = reply_no
);

#[test]
fn an_async_claim_s_unreachable_stand_in_passing_every_clause_is_red_like_its_sync_twin() {
    let want = [own(
        RunId::Unreachable("svc".into()),
        None,
        Some(Pass),
        None,
    )];
    assert_eq!(reds(run_claim(&unreachable_sync::C, Tier::Fast)), want);
    assert_eq!(reds(run_claim(&unreachable_async::C, Tier::Fast)), want);
}

/// An async control, and an async claim with no faithful stand-in: the real
/// tier's control, real and in-process runs all go through the adapter.
async fn control_async_body(s: &Svc) {
    async_two(s, ctl::A, ctl::B).await;
}
adapter!(control_body, control_async_body);
claim!(
    ctl,
    body = control_body,
    unreachable = broken,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, reply_no = bad_reply],
    clauses = two_clauses!(status_500, reply_no)
);
async fn with_control_async_body(s: &Svc) {
    async_two(s, with_control::A, with_control::B).await;
}
adapter!(with_control_body, with_control_async_body);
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
        clauses: Clauses::Named(&[k("A", &[&ctl::status_500]), k("B", &[&ctl::reply_no])]),
        body: with_control_body,
    };
}

#[test]
fn an_async_claim_with_an_async_control_and_in_process_runs_is_real_green() {
    assert_eq!(run_claim(&with_control::C, Tier::Real), Ok(()));
}

/// A statement-form async claim: `asserting`'s failure unwinds through
/// the executor's `block_on` and fails the implicit clause.
async fn zero_async(s: &Svc) {
    yield_now().await;
    let status = s.status;
    asserting(|| assert_eq!(status, 200));
}
adapter!(statement_body, zero_async);
claim!(
    statement,
    body = statement_body,
    unreachable = broken,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status],
    clauses = Clauses::Statement {
        fails_if: &[&status_500]
    }
);
claim!(
    statement_passes,
    body = statement_body,
    unreachable = broken,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, also_ok = honest],
    clauses = Clauses::Statement {
        fails_if: &[&also_ok]
    }
);

/// `run_claim` returns, not panics: the record is put back when the body
/// unwinds out of a poll.
#[test]
fn a_statement_form_async_claim_is_green_and_red_on_a_passing_wrong_world() {
    let green = catch_unwind(|| {
        (
            run_claim(&statement::C, Tier::Fast),
            run_claim(&statement::C, Tier::Real),
        )
    })
    .map_err(|p| p.downcast_ref::<String>().cloned());
    assert_eq!(green, Ok((Ok(()), Ok(()))));
    assert_eq!(
        reds(run_claim(&statement_passes::C, Tier::Fast)),
        [own(ww("also_ok"), None, Some(Pass), None)]
    );
}

const OUTSIDE: &str = "ran outside a run of its claim";

/// B asserted in a task the body awaits but doesn't poll itself.
async fn spawned_async(s: &Svc) {
    let (status, reply) = (s.status, s.reply);
    clause(spawned::A, || assert_eq!(status, 200));
    let task = executor::spawn(async move { clause(spawned::B, || assert_eq!(reply, Some("hi"))) });
    let _ = task.await;
}
adapter!(spawned_body, spawned_async);
claim!(
    spawned,
    body = spawned_body,
    unreachable = broken,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, reply_no = bad_reply],
    clauses = two_clauses!(status_500, reply_no)
);

#[test]
fn a_clause_in_a_spawned_task_is_not_reached() {
    executor::reset();
    let r = reds(run_claim(&spawned::C, Tier::Fast));
    let panics = executor::reset();
    assert_eq!(r, b_not_reached());
    // Each of the four fast runs (faithful, two wrong worlds, unreachable) polled
    // its task, which found no record.
    assert_eq!(panics.len(), 4, "{panics:?}");
    assert!(
        panics
            .iter()
            .all(|m| m.starts_with("nmax::clause(B)") && m.contains(OUTSIDE)),
        "{panics:?}"
    );
}

/// B asserted in a task the body spawns and leaves queued: the next run's
/// `block_on` polls it.
async fn left_over_async(s: &Svc) {
    let (status, reply) = (s.status, s.reply);
    clause(left_over::A, || assert_eq!(status, 200));
    drop(executor::spawn(async move {
        clause(left_over::B, || assert_eq!(reply, Some("hi")))
    }));
}
adapter!(left_over_body, left_over_async);
claim!(
    left_over,
    body = left_over_body,
    unreachable = broken,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, reply_no = bad_reply],
    clauses = two_clauses!(status_500, reply_no)
);

#[test]
fn a_task_left_over_from_one_run_is_not_counted_in_the_next() {
    executor::reset();
    let r = reds(run_claim(&left_over::C, Tier::Fast));
    let queued = executor::queued();
    let panics = executor::reset();
    assert_eq!(r, b_not_reached());
    // Runs 2 to 4 each polled the task run 1 to 3 left, which found no
    // record; run 4's own task is still queued.
    assert_eq!(panics.len(), 3, "{panics:?}");
    assert!(
        panics
            .iter()
            .all(|m| m.starts_with("nmax::clause(B)") && m.contains(OUTSIDE)),
        "{panics:?}"
    );
    assert_eq!(queued, 1);
}

/// Asserts A with another claim's clause, from its own future.
async fn foreign_async(s: &Svc) {
    yield_now().await;
    let status = s.status;
    clause(a_only_sync::A, || assert_eq!(status, 200));
    clause(foreign::B, || ());
}
adapter!(foreign_body, foreign_async);
claim!(
    foreign,
    body = foreign_body,
    unreachable = broken,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, reply_no = bad_reply],
    clauses = two_clauses!(status_500, reply_no)
);

#[test]
fn an_async_body_asserting_another_claim_s_clause_errors_the_run() {
    let r = reds(run_claim(&foreign::C, Tier::Fast));
    let cause = "nmax::clause(A) of claim a_only_sync ran in a run of claim foreign";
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

/// Another claim's clause, B of claim `other`.
const OTHER_B: Clause = Clause {
    claim: "other",
    name: "B",
};

/// Drives its own queue inside its own poll (as a body owning a
/// `LocalSet` does), then asserts both clauses.
async fn drives_queue_async(s: &Svc) {
    executor::run_local();
    async_two(s, drives_queue::A, drives_queue::B).await;
}
adapter!(drives_queue_body, drives_queue_async);
claim!(
    drives_queue,
    body = drives_queue_body,
    unreachable = broken,
    control = None,
    faithful = [ok],
    stand_ins = [ok = honest, status_500 = bad_status, reply_no = bad_reply],
    clauses = two_clauses!(status_500, reply_no)
);

#[test]
fn another_claim_s_task_polled_inside_the_body_errors_the_run() {
    executor::reset();
    drop(executor::spawn_local(async { clause(OTHER_B, || ()) }));
    let r = reds(run_claim(&drives_queue::C, Tier::Fast));
    let panics = executor::reset();
    let cause = "nmax::clause(B) of claim other ran in a run of claim drives_queue";
    // The first run, the faithful one, polled the task inside its body.
    assert_eq!(
        r,
        [
            own(faithful("ok"), Some("A"), Some(Error), Some(cause)),
            own(faithful("ok"), Some("B"), Some(Error), Some(cause)),
        ]
    );
    assert_eq!(panics, [cause]);
}

nmax::interface! {
    SVC: Svc,
    about = "svc",
    real = real_honest,
    unreachable = broken,
    block_on = |f| executor::block_on(f),
}

/// Async claims declared with the macro: their generated `nmax_fast` (and,
/// with `--features real`, `nmax_real`) tests run the adapter the macro
/// writes.
mod declared {
    use super::{Svc, bad_reply, bad_status, executor::yield_now, honest, svc};
    use nmax::{asserting, claim, clause, stand_in};

    #[stand_in(super::SVC)]
    fn ok() -> Svc {
        honest()
    }

    #[stand_in(super::SVC)]
    fn status_500() -> Svc {
        bad_status()
    }

    #[stand_in(super::SVC)]
    fn reply_no() -> Svc {
        bad_reply()
    }

    #[claim(super::SVC,
        statement = "the status is 200",
        scope = "a toy subject in this test process: no real subject",
        version = any,
        control = none,
        faithful = [ok],
        fails_if = [status_500])]
    async fn status_ok(s: &Svc) {
        yield_now().await;
        let status = s.status;
        asserting(|| assert_eq!(status, 200));
    }

    /// No faithful stand-in: the real tier runs each wrong world in process,
    /// through the adapter, after the control.
    #[claim(super::SVC,
        clauses = [STATUS = "the status is 200", REPLY = "the reply is hi"],
        scope = "a toy subject in this test process: no real subject",
        version = any,
        control = status_ok,
        fails_if = [STATUS: [status_500], REPLY: [reply_no]])]
    async fn answers(s: &Svc) {
        yield_now().await;
        let status = s.status;
        clause(STATUS, || assert_eq!(status, 200));
        yield_now().await;
        let reply = s.reply;
        clause(REPLY, || assert_eq!(reply, Some("hi")));
    }

    /// The real service set up with its status broken: a sync factory.
    #[nmax::perturbation(super::SVC)]
    fn status_down(real: &Svc) -> Result<Svc, Box<dyn std::error::Error>> {
        Ok(svc(500, real.reply))
    }

    /// STATUS's only wrong world is a perturbation: the real tier runs the
    /// body on it through the adapter, after the real run.
    #[claim(super::SVC,
        clauses = [STATUS = "the status is 200", REPLY = "the reply is hi"],
        scope = "a toy subject in this test process: no real subject",
        version = any,
        control = none,
        faithful = [ok],
        fails_if = [STATUS: [status_down], REPLY: [reply_no]])]
    async fn answers_perturbed(s: &Svc) {
        yield_now().await;
        let status = s.status;
        clause(STATUS, || assert_eq!(status, 200));
        yield_now().await;
        let reply = s.reply;
        clause(REPLY, || assert_eq!(reply, Some("hi")));
    }
}
