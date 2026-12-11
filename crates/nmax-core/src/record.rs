//! What the runner records in one run of a claim's test, and each clause's
//! outcome from it (writer's call 1): Lean's `ClauseState`, `Record` and
//! `project` (`spec/lean/Nullius/Run.lean`).

use std::collections::BTreeMap;

use crate::model::ClauseId;
use crate::run::Outcome;

/// A clause's state in one run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClauseState {
    /// No assertion of the clause ran.
    #[default]
    NotReached,
    Passed,
    Failed,
}

impl ClauseState {
    /// The state after one more assertion of the clause, passing or
    /// failing: failed is sticky.
    pub fn note(self, passed: bool) -> Self {
        match (self, passed) {
            (Self::Failed, _) | (_, false) => Self::Failed,
            (_, true) => Self::Passed,
        }
    }
}

/// One run's record: each clause's state (absent: not reached), and
/// whether the run errored (anything but an assertion went wrong).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Clauses {
    pub errored: bool,
    pub states: BTreeMap<ClauseId, ClauseState>,
}

impl Clauses {
    /// Records one assertion of `clause`.
    pub fn note(&mut self, clause: &ClauseId, passed: bool) {
        let s = self.states.entry(clause.clone()).or_default();
        *s = s.note(passed);
    }

    /// `clause`'s state; not reached when nothing was recorded for it.
    pub fn state(&self, clause: &ClauseId) -> ClauseState {
        self.states.get(clause).copied().unwrap_or_default()
    }

    /// Each of `clauses` with its outcome (`project`), the rows a run
    /// table records.
    pub fn outcomes(&self, clauses: &[ClauseId]) -> Vec<(ClauseId, Outcome)> {
        clauses
            .iter()
            .map(|k| (k.clone(), project(self, k)))
            .collect()
    }
}

/// A clause's outcome from the record: an error if the run errored; else
/// an assertion failure if the clause failed; else a pass if it passed;
/// else (not reached) an error.
pub fn project(record: &Clauses, clause: &ClauseId) -> Outcome {
    if record.errored {
        return Outcome::Error;
    }
    match record.state(clause) {
        ClauseState::Failed => Outcome::AssertFail,
        ClauseState::Passed => Outcome::Pass,
        ClauseState::NotReached => Outcome::Error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::whole;
    use ClauseState::*;
    use Outcome::*;

    const STATES: [ClauseState; 3] = [NotReached, Passed, Failed];

    fn k(s: &str) -> ClauseId {
        ClauseId::from(s)
    }

    /// Every record over clauses `a` and `b` (each not reached, passed or
    /// failed; errored or not): 18 records.
    fn records() -> Vec<Clauses> {
        let mut out = Vec::new();
        for errored in [false, true] {
            for sa in STATES {
                for sb in STATES {
                    let mut states = BTreeMap::new();
                    for (key, s) in [("a", sa), ("b", sb)] {
                        if s != NotReached {
                            states.insert(k(key), s);
                        }
                    }
                    out.push(Clauses { errored, states });
                }
            }
        }
        out
    }

    #[test]
    fn project_over_every_two_clause_record() {
        let rs = records();
        assert_eq!(rs.len(), 18);
        for r in &rs {
            for key in ["a", "b"] {
                let want = if r.errored {
                    Error
                } else {
                    match r.state(&k(key)) {
                        Failed => AssertFail,
                        Passed => Pass,
                        NotReached => Error,
                    }
                };
                assert_eq!(project(r, &k(key)), want, "{r:?} {key}");
            }
        }
    }

    /// A whole run of a record passes exactly when it has a clause, didn't
    /// error, and every clause passed.
    #[test]
    fn whole_of_a_projection_passes_exactly_when_every_clause_passed() {
        for r in &records() {
            for ks in [vec![], vec![k("a")], vec![k("a"), k("b")]] {
                let os: Vec<Outcome> = r.outcomes(&ks).into_iter().map(|(_, o)| o).collect();
                let want = !ks.is_empty() && !r.errored && ks.iter().all(|x| r.state(x) == Passed);
                assert_eq!(whole(&os) == Pass, want, "{r:?} {ks:?}");
            }
        }
    }

    /// Every outcome vector over two clauses is the projection of some
    /// record.
    #[test]
    fn every_two_clause_outcome_vector_is_a_projection() {
        let rs = records();
        for oa in [Pass, AssertFail, Error] {
            for ob in [Pass, AssertFail, Error] {
                assert!(
                    rs.iter()
                        .any(|r| project(r, &k("a")) == oa && project(r, &k("b")) == ob),
                    "({oa:?}, {ob:?})"
                );
            }
        }
    }

    /// Every sequence of up to three assertions from every state: the
    /// state ends failed exactly when it started failed or an assertion
    /// failed; else passed exactly when an assertion ran; else unchanged.
    #[test]
    fn note_over_every_sequence_of_up_to_three_assertions() {
        let mut seqs: Vec<Vec<bool>> = vec![vec![]];
        for len in 1..=3 {
            let longer: Vec<Vec<bool>> = seqs
                .iter()
                .filter(|s| s.len() == len - 1)
                .flat_map(|s| {
                    [true, false].map(|b| {
                        let mut s = s.clone();
                        s.push(b);
                        s
                    })
                })
                .collect();
            seqs.extend(longer);
        }
        assert_eq!(seqs.len(), 1 + 2 + 4 + 8);
        for start in STATES {
            for seq in &seqs {
                let end = seq.iter().fold(start, |s, &b| s.note(b));
                let want = if start == Failed || seq.contains(&false) {
                    Failed
                } else if !seq.is_empty() {
                    Passed
                } else {
                    start
                };
                assert_eq!(end, want, "{start:?} {seq:?}");
            }
        }
    }

    #[test]
    fn clauses_note_records_per_clause() {
        let mut r = Clauses::default();
        r.note(&k("a"), true);
        r.note(&k("b"), false);
        r.note(&k("b"), true);
        assert_eq!(
            (r.state(&k("a")), r.state(&k("b")), r.state(&k("c"))),
            (Passed, Failed, NotReached)
        );
    }
}
