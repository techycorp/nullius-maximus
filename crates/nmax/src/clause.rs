//! The run's record (writer's calls 1, 4 and 5): a thread-local the runner
//! sets around each body call, which [`clause`] and [`crate::asserting`]
//! write into. A claim declared with `statement` has one implicit clause,
//! which `asserting` records; a claim declared with `clauses` records each
//! clause through `clause`.

use std::cell::RefCell;
use std::fmt;
use std::panic::{AssertUnwindSafe, Location, catch_unwind};

use nmax_core::ClauseId;
use nmax_core::events::{AssertFailure, Event, RunRecord};
use nmax_core::report::{Errored, Ran};

use crate::quiet::{caught, quietly};
use crate::{ClaimDecl, Clauses, RUST, implicit_clause, message};

/// One clause of a claim declared with `clauses = [K = "…", …]`. The macro
/// puts a constant per clause at the top of the claim's body and in
/// `mod <claim>`; pass it to [`clause`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clause {
    /// The claim's ID, as [`ClaimDecl::id`] writes it.
    pub claim: &'static str,
    /// The clause's name.
    pub name: &'static str,
}

/// An assertion site: the `file:line` of a [`clause`] or
/// [`crate::asserting`] call, which `#[track_caller]` gives. A helper
/// without `#[track_caller]`, a closure or one `macro_rules!` call is one
/// site, and so are calls on one line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Site {
    file: &'static str,
    line: u32,
}

impl Site {
    /// The site of `at`.
    pub fn of(at: &'static Location<'static>) -> Self {
        Self {
            file: at.file(),
            line: at.line(),
        }
    }
}

impl fmt::Display for Site {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.file, self.line)
    }
}

/// What one run of a body recorded.
pub(crate) struct Active {
    claim: &'static str,
    /// The declared clauses' names; `None` for the implicit clause.
    named: Option<Vec<&'static str>>,
    /// The core's fold of the run's assertion events. A failure's place
    /// `None` is not known yet: the runner looks it up among the run's own
    /// panics.
    pub run: RunRecord<Site>,
    /// Inside a `clause` call.
    depth: usize,
}

impl Active {
    pub fn new<T>(claim: &ClaimDecl<T>) -> Self {
        Self {
            claim: claim.id,
            named: match claim.clauses {
                Clauses::Statement { .. } => None,
                Clauses::Named(cs) => Some(cs.iter().map(|c| c.name).collect()),
            },
            run: RunRecord::default(),
            depth: 0,
        }
    }

    pub fn is_named(&self) -> bool {
        self.named.is_some()
    }

    /// Marks the run errored, with why.
    pub fn error(&mut self, cause: String) {
        self.run.error(cause);
    }

    /// Records one assertion of `k`, at `site` when known: an event the
    /// core folds.
    pub fn note(
        &mut self,
        k: &ClauseId,
        site: Option<Site>,
        failure: Option<(String, Option<String>)>,
    ) {
        self.run.note(Event {
            clause: k.clone(),
            site,
            failure: failure.map(|(cause, at)| AssertFailure { cause, at }),
        });
    }
}

thread_local! {
    static ACTIVE: RefCell<Option<Active>> = const { RefCell::new(None) };
}

/// Runs `f` with `active` as this thread's record, and returns what `f`
/// returned and what it recorded. The record before is put back, even if
/// `f` unwinds.
pub(crate) fn with_record<R>(active: Active, f: impl FnOnce() -> R) -> (R, Active) {
    struct Restore(Option<Option<Active>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            if let Some(before) = self.0.take() {
                ACTIVE.with(|a| *a.borrow_mut() = before);
            }
        }
    }
    let mut restore = Restore(Some(ACTIVE.with(|a| a.borrow_mut().replace(active))));
    let r = f();
    let mine = ACTIVE.with(|a| a.replace(restore.0.take().expect("restored once")));
    (r, mine.expect("the run's record is still set"))
}

/// Sets this thread's record to `r`; returns the one before.
pub(crate) fn swap_record(r: Option<Active>) -> Option<Active> {
    ACTIVE.with(|a| a.replace(r))
}

/// Runs `g` on this thread's record, if one is set.
fn on_record<R>(g: impl FnOnce(Option<&mut Active>) -> R) -> R {
    ACTIVE.with(|a| g(a.borrow_mut().as_mut()))
}

/// For [`crate::asserting`]: whether the run records it as the implicit
/// clause. In a claim with clauses it marks the run errored first.
pub(crate) fn asserting_starts() -> bool {
    on_record(|a| match a {
        None => false,
        Some(a) if a.is_named() => {
            a.error(Errored::UnnamedAsserting.cause(RUST));
            false
        }
        Some(_) => true,
    })
}

/// For [`crate::asserting`] in a claim with the implicit clause: records
/// the assertion's end at `site`.
pub(crate) fn asserting_ends(site: Site, failure: Option<String>) {
    on_record(|a| {
        if let Some(a) = a {
            a.note(&implicit_clause(), Some(site), failure.map(|m| (m, None)));
        }
    });
}

/// How a `clause` call goes on, once checked against the record.
enum Start {
    /// The run's own clause, at the top: recorded.
    Top,
    /// Inside another `clause`: the run is errored; it acts as `asserting`.
    Nested,
    /// No record, or not this run's clause: an error.
    Refused(String),
}

/// Runs `f`, the assertion of clause `k` (writer's call 4): a panic inside
/// it fails the clause; either way the run goes on. Returns `f`'s value, or
/// `None` if the clause failed. The first failure of a clause is the one
/// the report shows, with where it panicked.
///
/// A dependent clause returns early on its premise:
/// `let Some(v) = nmax::clause(A, || r.unwrap()) else { return };`.
///
/// Panics, as an error, outside a run of `k`'s claim (a body with clauses
/// called directly, on a thread the body spawned, or with another claim's
/// clause). A `clause` inside a `clause` errors the run, then acts as
/// [`crate::asserting`]. Its caller's `file:line` is the assertion's site
/// (`#[track_caller]`): a helper calling it needs `#[track_caller]` too, or
/// every caller shares the helper's site.
#[track_caller]
pub fn clause<R>(k: Clause, f: impl FnOnce() -> R) -> Option<R> {
    let site = Site::of(Location::caller());
    let start = on_record(|a| match a {
        None => Start::Refused(format!(
            "nmax::clause({}) ran outside a run of its claim {} (a body with clauses can't be \
             called directly, nor assert on a thread it spawns or in a task the runtime polls \
             outside the body's own poll)",
            k.name, k.claim
        )),
        Some(a) if a.claim != k.claim => {
            let cause = Errored::OtherClaimsClause {
                clause: k.name,
                of: k.claim,
                run_of: a.claim,
            }
            .cause(RUST);
            a.error(cause.clone());
            Start::Refused(cause)
        }
        Some(a) if !a.named.as_ref().is_some_and(|ns| ns.contains(&k.name)) => {
            let cause = Errored::UndeclaredClause {
                claim: k.claim,
                clause: k.name,
            }
            .cause(RUST);
            a.error(cause.clone());
            Start::Refused(cause)
        }
        Some(a) if a.depth > 0 => {
            a.error(Errored::NestedClause { clause: k.name }.cause(RUST));
            Start::Nested
        }
        Some(a) => {
            a.depth += 1;
            Start::Top
        }
    });
    match start {
        Start::Refused(cause) => panic!("{cause}"),
        Start::Nested => Some(crate::assert_raw(f)),
        Start::Top => {
            let (r, kept) = quietly(|| catch_unwind(AssertUnwindSafe(f)));
            let id = ClauseId::from(k.name);
            on_record(|a| {
                let a = a.expect("the record outlives the clause");
                a.depth -= 1;
                match &r {
                    Ok(_) => a.note(&id, Some(site), None),
                    Err(p) => {
                        let m = message(p.as_ref());
                        let at = caught(&kept, &m).at;
                        a.note(&id, Some(site), Some((m, at)));
                    }
                }
            });
            r.ok()
        }
    }
}

/// One finished run of `claim`: its clauses and what `active` recorded.
pub(crate) fn ran<T>(claim: &ClaimDecl<T>, active: Active) -> Ran<Site> {
    Ran {
        clauses: crate::clause_ids(claim),
        named: active.is_named(),
        run: active.run,
    }
}
