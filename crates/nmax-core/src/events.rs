//! A run's assertion events and their fold into the run's record. Each
//! assertion a body makes is one event:
//! its clause, its site when known, and passed or failed with a cause and
//! an optional place. Folding them gives the clauses' states (failed is
//! sticky, [`crate::ClauseState::note`]), each failed clause's first
//! failure, and every site each clause reached, with whether it failed
//! there. A failure's place may be filled after the run.
//!
//! A site is whatever the wrapper names an assertion's location with
//! (Rust's `file:line` from `#[track_caller]`); the fold only compares
//! sites.

use std::collections::BTreeMap;

use crate::model::ClauseId;
use crate::record::Clauses;

/// Why an assertion failed, and where, when known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssertFailure {
    pub cause: String,
    pub at: Option<String>,
}

/// One assertion of a clause: at `site` when known; `failure` `None` when
/// it passed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event<S> {
    pub clause: ClauseId,
    pub site: Option<S>,
    pub failure: Option<AssertFailure>,
}

/// One clause's assertion site a run reached, and whether it failed there
/// at least once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reached<S> {
    pub clause: ClauseId,
    pub site: S,
    pub failed: bool,
}

/// What one run recorded. The run is errored exactly when it has an error
/// cause.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunRecord<S> {
    record: Clauses,
    failures: BTreeMap<ClauseId, AssertFailure>,
    errors: Vec<String>,
    sites: Vec<Reached<S>>,
}

impl<S> Default for RunRecord<S> {
    fn default() -> Self {
        Self {
            record: Clauses::default(),
            failures: BTreeMap::new(),
            errors: Vec::new(),
            sites: Vec::new(),
        }
    }
}

impl<S> RunRecord<S> {
    /// Each clause's state, and whether the run errored.
    pub fn record(&self) -> &Clauses {
        &self.record
    }

    /// Each failed clause's first failure.
    pub fn failures(&self) -> &BTreeMap<ClauseId, AssertFailure> {
        &self.failures
    }

    /// Why the run errored, first first.
    pub fn errors(&self) -> &[String] {
        &self.errors
    }

    /// Each assertion site reached, per clause, first reached first.
    pub fn sites(&self) -> &[Reached<S>] {
        &self.sites
    }
}

impl<S: PartialEq> RunRecord<S> {
    /// Folds in one assertion event.
    pub fn note(&mut self, event: Event<S>) {
        let Event {
            clause,
            site,
            failure,
        } = event;
        self.record.note(&clause, failure.is_none());
        if let Some(site) = site {
            let failed = failure.is_some();
            match self
                .sites
                .iter_mut()
                .find(|r| r.clause == clause && r.site == site)
            {
                Some(r) => r.failed |= failed,
                None => self.sites.push(Reached {
                    clause: clause.clone(),
                    site,
                    failed,
                }),
            }
        }
        if let Some(f) = failure {
            self.failures.entry(clause).or_insert(f);
        }
    }

    /// Marks the run errored, with why.
    pub fn error(&mut self, cause: String) {
        self.record.errored = true;
        self.errors.push(cause);
    }

    /// Fills each first failure's missing place with `place(cause)`; a
    /// place already known is kept.
    pub fn fill_places(&mut self, mut place: impl FnMut(&str) -> Option<String>) {
        for f in self.failures.values_mut() {
            if f.at.is_none() {
                f.at = place(&f.cause);
            }
        }
    }
}

/// Folds `events`, in order, into a fresh run's record.
pub fn fold<S: PartialEq>(events: impl IntoIterator<Item = Event<S>>) -> RunRecord<S> {
    let mut r = RunRecord::default();
    for e in events {
        r.note(e);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::ClauseState::{self, *};

    fn k(s: &str) -> ClauseId {
        ClauseId::from(s)
    }

    fn passed(clause: &str, site: Option<u8>) -> Event<u8> {
        Event {
            clause: k(clause),
            site,
            failure: None,
        }
    }

    fn failed(clause: &str, site: Option<u8>, cause: &str, at: Option<&str>) -> Event<u8> {
        Event {
            clause: k(clause),
            site,
            failure: Some(AssertFailure {
                cause: cause.to_owned(),
                at: at.map(str::to_owned),
            }),
        }
    }

    fn reached(clause: &str, site: u8, failed: bool) -> Reached<u8> {
        Reached {
            clause: k(clause),
            site,
            failed,
        }
    }

    fn noted(events: Vec<Event<u8>>) -> RunRecord<u8> {
        let mut r = RunRecord::default();
        for e in events {
            r.note(e);
        }
        r
    }

    /// A clause that fails, then passes, stays failed.
    #[test]
    fn fail_then_pass_stays_failed() {
        let r = noted(vec![
            failed("A", Some(1), "boom", None),
            passed("A", Some(2)),
        ]);
        assert_eq!(r.record().state(&k("A")), Failed);
        assert!(!r.record().errored);
    }

    /// A clause failing twice keeps its first failure's cause and place,
    /// and both failing sites.
    #[test]
    fn a_clause_failing_twice_keeps_its_first_failure_and_place() {
        let r = noted(vec![
            failed("A", Some(1), "first", Some("at a.rs:1:5")),
            passed("A", Some(2)),
            failed("A", Some(3), "second", Some("at a.rs:3:5")),
        ]);
        assert_eq!(r.record().state(&k("A")), Failed);
        assert_eq!(
            r.failures().get(&k("A")),
            Some(&AssertFailure {
                cause: "first".to_owned(),
                at: Some("at a.rs:1:5".to_owned()),
            })
        );
        assert_eq!(
            r.sites(),
            vec![
                reached("A", 1, true),
                reached("A", 2, false),
                reached("A", 3, true)
            ]
        );
    }

    /// A site is kept once per clause, failed if it failed there once; the
    /// same site under another clause is its own entry.
    #[test]
    fn a_site_is_kept_once_per_clause_and_failed_once_failed() {
        let r = noted(vec![
            passed("A", Some(1)),
            failed("A", Some(1), "x", None),
            passed("A", Some(1)),
            passed("B", Some(1)),
        ]);
        assert_eq!(
            r.sites(),
            vec![reached("A", 1, true), reached("B", 1, false)]
        );
    }

    /// An event with no site (Rust's runner failing the implicit clause
    /// from a panic that reached it) records its state and failure, no site.
    #[test]
    fn an_event_with_no_site_records_no_site() {
        let r = noted(vec![failed("statement", None, "boom", None)]);
        assert_eq!(r.record().state(&k("statement")), Failed);
        assert_eq!(r.failures().len(), 1);
        assert_eq!(r.sites(), vec![]);
    }

    #[test]
    fn a_late_place_fills_only_a_missing_place() {
        let mut r = noted(vec![
            failed("A", Some(1), "a", None),
            failed("B", Some(2), "b", Some("at known")),
        ]);
        r.fill_places(|cause| Some(format!("at late {cause}")));
        assert_eq!(
            r.failures().get(&k("A")).and_then(|f| f.at.as_deref()),
            Some("at late a")
        );
        assert_eq!(
            r.failures().get(&k("B")).and_then(|f| f.at.as_deref()),
            Some("at known")
        );
    }

    #[test]
    fn an_error_marks_the_run_errored_with_its_causes_in_order() {
        let mut r = noted(vec![passed("A", Some(1))]);
        r.error("one".to_owned());
        r.error("two".to_owned());
        assert!(r.record().errored);
        assert_eq!(r.errors(), vec!["one".to_owned(), "two".to_owned()]);
        assert_eq!(r.record().state(&k("A")), Passed);
    }

    /// Every event over clauses `a`, `b`, sites none, 1, 2, and passed,
    /// failed with a place, or failed without one: 18 shapes. Failure
    /// causes and places name the event's index, so each is told apart.
    fn shape(i: usize, n: usize) -> Event<u8> {
        let clause = ["a", "b"][n % 2];
        let site = [None, Some(1), Some(2)][(n / 2) % 3];
        match n / 6 {
            0 => passed(clause, site),
            1 => failed(
                clause,
                site,
                &format!("cause {i}"),
                Some(&format!("at {i}")),
            ),
            _ => failed(clause, site, &format!("cause {i}"), None),
        }
    }

    /// Every sequence of up to four events.
    fn sequences() -> Vec<Vec<Event<u8>>> {
        let mut out: Vec<Vec<usize>> = vec![vec![]];
        let mut last = vec![vec![]];
        for _ in 0..4 {
            last = last
                .iter()
                .flat_map(|s: &Vec<usize>| {
                    (0..18).map(move |n| {
                        let mut s = s.clone();
                        s.push(n);
                        s
                    })
                })
                .collect();
            out.extend(last.iter().cloned());
        }
        out.into_iter()
            .map(|s| s.iter().enumerate().map(|(i, &n)| shape(i, n)).collect())
            .collect()
    }

    #[test]
    fn the_sequences_cover_every_shape_up_to_four_events() {
        assert_eq!(
            sequences().len(),
            1 + 18 + 18 * 18 + 18_usize.pow(3) + 18_usize.pow(4)
        );
    }

    /// Failed exactly when an event of the clause failed (sticky, whatever
    /// comes later); passed when its events all passed; not reached
    /// without events. Folding assertions never errors the run.
    #[test]
    fn a_clause_is_failed_exactly_when_one_of_its_assertions_failed() {
        for seq in sequences() {
            let r = fold(seq.clone());
            assert!(!r.record().errored);
            for c in ["a", "b"] {
                let mine: Vec<_> = seq.iter().filter(|e| e.clause == k(c)).collect();
                let want: ClauseState = if mine.iter().any(|e| e.failure.is_some()) {
                    Failed
                } else if !mine.is_empty() {
                    Passed
                } else {
                    NotReached
                };
                assert_eq!(r.record().state(&k(c)), want, "{c} in {seq:?}");
            }
        }
    }

    /// Each failed clause keeps its first failure, cause and place, whatever
    /// passes and failures follow; a clause with no failure has none.
    #[test]
    fn the_first_failure_is_kept_whatever_follows() {
        for seq in sequences() {
            let r = fold(seq.clone());
            for c in ["a", "b"] {
                let first = seq
                    .iter()
                    .find(|e| e.clause == k(c) && e.failure.is_some())
                    .and_then(|e| e.failure.as_ref());
                assert_eq!(r.failures().get(&k(c)), first, "{c} in {seq:?}");
            }
        }
    }

    /// The sites are each (clause, site) of an event with a site, once, in
    /// first-reached order; failed exactly when an event there failed.
    #[test]
    fn the_sites_are_every_events_sites_once_in_order() {
        for seq in sequences() {
            let r = fold(seq.clone());
            let mut want: Vec<Reached<u8>> = Vec::new();
            for e in &seq {
                let Some(site) = e.site else { continue };
                if !want.iter().any(|w| w.clause == e.clause && w.site == site) {
                    want.push(Reached {
                        clause: e.clause.clone(),
                        site,
                        failed: seq.iter().any(|f| {
                            f.clause == e.clause && f.site == Some(site) && f.failure.is_some()
                        }),
                    });
                }
            }
            assert_eq!(r.sites(), want, "{seq:?}");
        }
    }

    /// A late place fills exactly the first failures with none, from their
    /// own cause, and changes nothing else.
    #[test]
    fn a_late_place_fills_only_missing_places() {
        let mut filled = 0;
        for seq in sequences() {
            let before = fold(seq.clone());
            let mut after = before.clone();
            after.fill_places(|cause| Some(format!("late {cause}")));
            assert_eq!(after.record(), before.record(), "{seq:?}");
            assert_eq!(after.sites(), before.sites(), "{seq:?}");
            assert_eq!(
                after.failures().keys().collect::<Vec<_>>(),
                before.failures().keys().collect::<Vec<_>>()
            );
            for (c, f) in before.failures() {
                let want = f.at.clone().unwrap_or_else(|| format!("late {}", f.cause));
                assert_eq!(
                    after.failures()[c].at.as_deref(),
                    Some(want.as_str()),
                    "{seq:?}"
                );
                assert_eq!(after.failures()[c].cause, f.cause, "{seq:?}");
                filled += usize::from(f.at.is_none());
            }
        }
        assert!(filled > 0, "no sequence had a failure without a place");
    }
    /// Over every sequence of up to three events, with an error cause
    /// before any subset of them and after the last: after each step the run
    /// is errored exactly when it has a cause, and the causes are the ones
    /// given, in order.
    #[test]
    fn a_run_is_errored_exactly_when_it_has_an_error_cause() {
        let (mut with, mut without) = (0, 0);
        for seq in sequences().into_iter().filter(|s| s.len() <= 3) {
            for mask in 0..(1u32 << (seq.len() + 1)) {
                let mut r = RunRecord::default();
                let mut given = Vec::new();
                for i in 0..=seq.len() {
                    if mask & (1 << i) != 0 {
                        let cause = format!("error {i}");
                        r.error(cause.clone());
                        given.push(cause);
                    }
                    assert_eq!(
                        r.record().errored,
                        !r.errors().is_empty(),
                        "{seq:?} {mask:b} at {i}"
                    );
                    if let Some(e) = seq.get(i) {
                        r.note(e.clone());
                    }
                }
                assert_eq!(r.errors(), given, "{seq:?} {mask:b}");
                if given.is_empty() {
                    without += 1;
                } else {
                    with += 1;
                }
            }
        }
        assert!(
            with > 0 && without > 0,
            "{with} with errors, {without} without"
        );
    }
}
