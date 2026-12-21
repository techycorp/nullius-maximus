//! Runs, `plan` and the verdict: Lean's `Run`, `whole`, `verdictFast` and
//! `verdictRealTier` (`spec/lean/Nullius/Run.lean`). The fixtures in
//! `spec/lean/fixtures/verdict.json` check that both agree.
//!
//! A claim is one or more clauses (Decision 37). One run of the test gives
//! an outcome per clause: the faithful, wrong-world, real, in-process and
//! perturbation rows hold one clause's outcome each; the unreachable stand-in's and the
//! control's rows hold the whole run's (`whole`). A wrong world's run is
//! judged with isolation (writer's call 3): its own clause fails its
//! assertion, and every other clause that doesn't need that one passes.

use std::collections::BTreeMap;
use std::fmt;

use crate::model::{About, Claim, ClaimId, ClauseId, Evidence, WorldId};

/// What one run of a claim's test came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Pass,
    /// The test's assertion failed.
    AssertFail,
    /// Anything else went wrong: a panic outside an assertion, a crash.
    Error,
}

/// A whole run's outcome from its clauses' outcomes (Lean's `whole`): a
/// pass when there is a clause and every clause passes; otherwise an error
/// when there are none or some clause errors; otherwise an assertion
/// failure. A one-clause run's whole outcome is its clause's.
pub fn whole(outcomes: &[Outcome]) -> Outcome {
    if outcomes.is_empty() || outcomes.contains(&Outcome::Error) {
        Outcome::Error
    } else if outcomes.iter().all(|o| *o == Outcome::Pass) {
        Outcome::Pass
    } else {
        Outcome::AssertFail
    }
}

/// The fast suite (stand-ins and unreachable stand-ins) or the real tier (the real
/// system). Nothing combines the tiers (Decision 5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Fast,
    Real,
}

impl Tier {
    /// The real tier's name before Decision 35.
    #[deprecated(note = "renamed `Tier::Real` (Decision 35)")]
    #[allow(non_upper_case_globals)]
    pub const Vendor: Tier = Tier::Real;
}

/// One run of a claim's test.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunId {
    /// Against a faithful stand-in: must pass.
    Faithful(WorldId),
    /// Against a wrong-world stand-in: its assertion must fail.
    WrongWorld(WorldId),
    /// Against the unreachable stand-in of the claim's `about`: must not pass.
    Unreachable(About),
    /// The claim's control, run first in the claim's process: must pass.
    Control(ClaimId),
    /// Against the real system: must pass.
    Real,
    /// Against a wrong-world stand-in, in the claim's process in the real
    /// tier, for a claim with no faithful stand-in (Decision 33): its assertion
    /// must fail.
    InProcess(WorldId),
    /// Against a perturbation of the real value, in the claim's process in
    /// the real tier (Decision 37): its assertion must fail.
    Perturbation(WorldId),
}

impl RunId {
    /// Whether this run's result is the one it needs. A run that didn't
    /// happen is never accepted.
    pub fn accepts(&self, got: Option<Outcome>) -> bool {
        match self {
            Self::Faithful(_) | Self::Control(_) | Self::Real => got == Some(Outcome::Pass),
            Self::WrongWorld(_) | Self::InProcess(_) | Self::Perturbation(_) => {
                got == Some(Outcome::AssertFail)
            }
            Self::Unreachable(_) => matches!(got, Some(Outcome::AssertFail | Outcome::Error)),
        }
    }
}

/// What the runs recorded. A missing key is a run that didn't happen. One
/// stand-in table for faithful and wrong-world runs: the same test against the
/// same stand-in is one run (rule 8 keeps their demands apart). The `stand_in`,
/// `real` and `proc` rows are per clause; `unreachable` and `ctl` hold whole runs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunTable {
    pub stand_in: BTreeMap<(ClaimId, ClauseId, WorldId), Outcome>,
    pub unreachable: BTreeMap<(ClaimId, About), Outcome>,
    pub real: BTreeMap<(ClaimId, ClauseId), Outcome>,
    pub ctl: BTreeMap<(ClaimId, ClaimId), Outcome>,
    /// In-process runs (Decision 33): a wrong-world stand-in, or a
    /// perturbation (Decision 37), in the claim's real-tier process. Stand-ins
    /// and perturbations share one ID space (rule 1b).
    pub proc: BTreeMap<(ClaimId, ClauseId, WorldId), Outcome>,
}

impl RunTable {
    /// Records claim `claim`'s run `run` from its clauses' outcomes (for a
    /// control run, the control's clauses): a row per clause, or for an
    /// unreachable or control run one row, the whole run's (`whole`).
    pub fn record(&mut self, claim: &ClaimId, run: &RunId, outcomes: &[(ClauseId, Outcome)]) {
        let row = |k: &ClauseId, g: &WorldId| (claim.clone(), k.clone(), g.clone());
        let whole_run = || whole(&outcomes.iter().map(|(_, o)| *o).collect::<Vec<_>>());
        let before: Vec<Option<Outcome>> = match run {
            RunId::Unreachable(a) => vec![
                self.unreachable
                    .insert((claim.clone(), a.clone()), whole_run()),
            ],
            RunId::Control(k) => vec![self.ctl.insert((claim.clone(), k.clone()), whole_run())],
            RunId::Faithful(g) | RunId::WrongWorld(g) => outcomes
                .iter()
                .map(|(k, o)| self.stand_in.insert(row(k, g), *o))
                .collect(),
            RunId::Real => outcomes
                .iter()
                .map(|(k, o)| self.real.insert((claim.clone(), k.clone()), *o))
                .collect(),
            RunId::InProcess(g) | RunId::Perturbation(g) => outcomes
                .iter()
                .map(|(k, o)| self.proc.insert(row(k, g), *o))
                .collect(),
        };
        debug_assert!(
            before.iter().all(Option::is_none),
            "{run} of {claim} recorded twice"
        );
    }

    /// The row a verdict reads: clause `clause` of claim `claim`'s run
    /// `run`, or with `None` the whole-run row of an unreachable or control
    /// run. A per-clause run with no clause, or a whole run with one, has
    /// no row.
    pub fn get(&self, claim: &ClaimId, run: &RunId, clause: Option<&ClauseId>) -> Option<Outcome> {
        let row = |k: &ClauseId, g: &WorldId| (claim.clone(), k.clone(), g.clone());
        match (run, clause) {
            (RunId::Faithful(g) | RunId::WrongWorld(g), Some(k)) => {
                self.stand_in.get(&row(k, g)).copied()
            }
            (RunId::Real, Some(k)) => self.real.get(&(claim.clone(), k.clone())).copied(),
            (RunId::InProcess(g) | RunId::Perturbation(g), Some(k)) => {
                self.proc.get(&row(k, g)).copied()
            }
            (RunId::Unreachable(a), None) => {
                self.unreachable.get(&(claim.clone(), a.clone())).copied()
            }
            (RunId::Control(k), None) => self.ctl.get(&(claim.clone(), k.clone())).copied(),
            _ => None,
        }
    }
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Pass => "a pass",
            Self::AssertFail => "an assertion failure",
            Self::Error => "an error",
        })
    }
}

impl RunId {
    /// What the run must give, in words.
    fn need(&self) -> &'static str {
        match self {
            Self::Faithful(_) | Self::Control(_) | Self::Real => "a pass",
            Self::WrongWorld(_) | Self::InProcess(_) | Self::Perturbation(_) => {
                "an assertion failure"
            }
            Self::Unreachable(_) => "an assertion failure or an error",
        }
    }
}

impl fmt::Display for RunId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Faithful(g) => write!(f, "faithful stand-in {g}"),
            Self::WrongWorld(g) => write!(f, "wrong-world stand-in {g}"),
            Self::Unreachable(a) => write!(f, "unreachable stand-in of {a}"),
            Self::Control(k) => write!(f, "control {k}"),
            Self::Real => f.write_str("the real system"),
            Self::InProcess(g) => write!(f, "wrong-world stand-in {g} in the claim's process"),
            Self::Perturbation(g) => write!(f, "perturbation {g} in the claim's process"),
        }
    }
}

/// Why a claim is red.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    /// A run didn't give what it needs; `got: None` = it didn't happen.
    /// `clause` is the clause judged, for a claim with more than one; `None`
    /// for a one-clause claim and for a whole run (unreachable stand-in, control).
    Run {
        run: RunId,
        clause: Option<ClauseId>,
        got: Option<Outcome>,
    },
    /// Isolation (writer's call 3): in run `run`, of a wrong world filed
    /// under clause `filed`, clause `clause`, which doesn't need `filed`,
    /// didn't pass. Only a claim with more than one clause has one.
    Isolation {
        run: RunId,
        filed: ClauseId,
        clause: ClauseId,
        got: Option<Outcome>,
    },
}

impl Reason {
    /// The run the reason is about.
    pub fn run(&self) -> &RunId {
        match self {
            Self::Run { run, .. } | Self::Isolation { run, .. } => run,
        }
    }

    /// What the run gave; `None`: it didn't happen.
    pub fn got(&self) -> Option<Outcome> {
        match self {
            Self::Run { got, .. } | Self::Isolation { got, .. } => *got,
        }
    }

    /// The reason in words, an error `got` shown as `got_shown` when given
    /// (the report's words for a clause not reached).
    pub fn text(&self, got_shown: Option<&str>) -> String {
        let mut s = String::new();
        // Writing to a String never fails.
        let _ = self.write(&mut s, got_shown);
        s
    }

    fn write(&self, f: &mut impl fmt::Write, got_shown: Option<&str>) -> fmt::Result {
        match self {
            Self::Run { run, clause, got } => {
                write!(f, "{run}")?;
                if let Some(k) = clause {
                    write!(f, ", clause {k}")?;
                }
                write!(f, ": needs {}, ", run.need())?;
                got_text(f, got, got_shown)
            }
            Self::Isolation {
                run,
                filed,
                clause,
                got,
            } => {
                write!(
                    f,
                    "{run} (for clause {filed}), clause {clause}: needs a pass, "
                )?;
                got_text(f, got, got_shown)
            }
        }
    }
}

/// `got`, in words; an error as `got_shown` when given.
fn got_text(
    f: &mut impl fmt::Write,
    got: &Option<Outcome>,
    got_shown: Option<&str>,
) -> fmt::Result {
    match (got, got_shown) {
        (Some(Outcome::Error), Some(shown)) => write!(f, "got {shown}"),
        (Some(o), _) => write!(f, "got {o}"),
        (None, _) => f.write_str("didn't run"),
    }
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write(f, None)
    }
}

/// `items` without repeats, first occurrences in order.
fn distinct<T: PartialEq + Clone>(items: &[T]) -> Vec<T> {
    let mut out: Vec<T> = Vec::new();
    for x in items {
        if !out.contains(x) {
            out.push(x.clone());
        }
    }
    out
}

/// The runs `claim` needs in `tier`, without repeats, in running order.
pub fn plan(claim: &Claim, tier: Tier) -> Vec<RunId> {
    match tier {
        Tier::Fast => match &claim.evidence {
            Evidence::UnverifiedSource => Vec::new(),
            Evidence::VerifiedTest {
                control,
                faithful,
                fails_if,
                ..
            } => {
                let mut runs: Vec<RunId> = distinct(faithful)
                    .into_iter()
                    .map(RunId::Faithful)
                    .collect();
                runs.extend(wrong_worlds(fails_if).into_iter().map(RunId::WrongWorld));
                if control.is_none() {
                    runs.push(RunId::Unreachable(claim.about.clone()));
                }
                runs
            }
        },
        Tier::Real => {
            let mut runs: Vec<RunId> = claim
                .control()
                .cloned()
                .map(RunId::Control)
                .into_iter()
                .collect();
            runs.push(RunId::Real);
            runs.extend(
                wrong_worlds(claim.perturbs())
                    .into_iter()
                    .map(RunId::Perturbation),
            );
            runs.extend(in_process(claim));
            runs
        }
    }
}

/// The distinct wrong worlds of `listed` (`fails_if` or `perturbs`), first
/// occurrences in order: each runs once, whatever clauses it is listed
/// under.
fn wrong_worlds(listed: &[(ClauseId, WorldId)]) -> Vec<WorldId> {
    let worlds: Vec<WorldId> = listed.iter().map(|(_, g)| g.clone()).collect();
    distinct(&worlds)
}

/// The in-process runs a claim needs in the real tier (Decision 33):
/// each distinct wrong-world stand-in, when it has no faithful stand-in.
fn in_process(claim: &Claim) -> Vec<RunId> {
    match &claim.evidence {
        Evidence::VerifiedTest {
            faithful, fails_if, ..
        } if faithful.is_empty() => wrong_worlds(fails_if)
            .into_iter()
            .map(RunId::InProcess)
            .collect(),
        _ => Vec::new(),
    }
}

/// A row a verdict reads, and what it must hold.
enum Check {
    /// The run's own demand (`RunId::accepts`), on a clause, or on the
    /// whole run with `None`.
    Own(RunId, Option<ClauseId>),
    /// Isolation: in a wrong-world run filed under the first clause, the
    /// second clause passes.
    Isolated(RunId, ClauseId, ClauseId),
}

/// The failing rows among `checks`, in order. A run's own reason names its
/// clause only when the claim has more than one.
fn failing(table: &RunTable, claim: &Claim, checks: Vec<Check>) -> Vec<Reason> {
    let one = distinct(&claim.clauses).len() == 1;
    checks
        .into_iter()
        .filter_map(|check| match check {
            Check::Own(run, clause) => {
                let got = table.get(&claim.id, &run, clause.as_ref());
                (!run.accepts(got)).then_some(Reason::Run {
                    run,
                    clause: if one { None } else { clause },
                    got,
                })
            }
            Check::Isolated(run, filed, clause) => {
                let got = table.get(&claim.id, &run, Some(&clause));
                (got != Some(Outcome::Pass)).then_some(Reason::Isolation {
                    run,
                    filed,
                    clause,
                    got,
                })
            }
        })
        .collect()
}

/// `run` judged on each of `clauses`.
fn per_clause(run: RunId, clauses: &[ClauseId]) -> impl Iterator<Item = Check> + '_ {
    distinct(clauses)
        .into_iter()
        .map(move |k| Check::Own(run.clone(), Some(k)))
}

/// Each wrong world's run (a stand-in of `fails_if` or a perturbation of
/// `perturbs`), judged with isolation (writer's call 3): it fails the
/// assertion of the clause `k` it is listed under, and every other clause
/// of the claim that doesn't need `k` passes.
fn listed(claim: &Claim, worlds: &[(ClauseId, WorldId)], run: fn(WorldId) -> RunId) -> Vec<Check> {
    let mut checks = Vec::new();
    for (k, g) in distinct(worlds) {
        checks.push(Check::Own(run(g.clone()), Some(k.clone())));
        for j in distinct(&claim.clauses) {
            if j != k && !claim.needs.contains(&(j.clone(), k.clone())) {
                checks.push(Check::Isolated(run(g.clone()), k.clone(), j));
            }
        }
    }
    checks
}

fn green_unless(reasons: Vec<Reason>) -> Result<(), Vec<Reason>> {
    if reasons.is_empty() {
        Ok(())
    } else {
        Err(reasons)
    }
}

/// The claim's verdict in `tier`. Green, or every reason it is red.
pub fn verdict(table: &RunTable, claim: &Claim, tier: Tier) -> Result<(), Vec<Reason>> {
    match tier {
        Tier::Fast => verdict_fast(table, claim),
        Tier::Real => verdict_real_tier(table, claim),
    }
}

/// The fast-tier verdict: Lean's `verdictFast`. A source claim is green.
/// Every clause passes against each faithful stand-in; each wrong-world stand-in
/// meets isolation under the clause it is listed under; with no control,
/// the unreachable stand-in's whole run doesn't pass. It reads the claim's runs as
/// `plan` lists them, but is written apart from it; the fixture oracle
/// checks `plan` against Lean's verdicts.
pub fn verdict_fast(table: &RunTable, claim: &Claim) -> Result<(), Vec<Reason>> {
    let Evidence::VerifiedTest {
        control,
        faithful,
        fails_if,
        ..
    } = &claim.evidence
    else {
        return Ok(());
    };
    let mut checks: Vec<Check> = distinct(faithful)
        .into_iter()
        .flat_map(|g| per_clause(RunId::Faithful(g), &claim.clauses))
        .collect();
    checks.extend(listed(claim, fails_if, RunId::WrongWorld));
    if control.is_none() {
        checks.push(Check::Own(RunId::Unreachable(claim.about.clone()), None));
    }
    green_unless(failing(table, claim, checks))
}

/// `verdict_real_tier`'s name before Decision 35.
#[deprecated(note = "renamed `verdict_real_tier` (Decision 35)")]
pub fn verdict_vendor(table: &RunTable, claim: &Claim) -> Result<(), Vec<Reason>> {
    verdict_real_tier(table, claim)
}

/// The real-tier verdict: Lean's `verdictRealTier`. Every clause passes
/// against the real system, and the control's whole run passes, when there
/// is one; each perturbation meets isolation under the clause it is listed
/// under, in the claim's process; and with no faithful stand-in, so does each
/// wrong-world stand-in.
pub fn verdict_real_tier(table: &RunTable, claim: &Claim) -> Result<(), Vec<Reason>> {
    let mut checks: Vec<Check> = claim
        .control()
        .map(|k| Check::Own(RunId::Control(k.clone()), None))
        .into_iter()
        .collect();
    checks.extend(per_clause(RunId::Real, &claim.clauses));
    checks.extend(listed(claim, claim.perturbs(), RunId::Perturbation));
    if let Evidence::VerifiedTest {
        faithful, fails_if, ..
    } = &claim.evidence
        && faithful.is_empty()
    {
        checks.extend(listed(claim, fails_if, RunId::InProcess));
    }
    green_unless(failing(table, claim, checks))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tested claim with the one clause `statement`, each wrong-world stand-in
    /// listed under it.
    fn tested(control: Option<&str>, faithful: &[&str], fails_if: &[&str]) -> Claim {
        Claim {
            id: "c".into(),
            about: "geo".into(),
            clauses: vec!["statement".into()],
            needs: vec![],
            evidence: Evidence::VerifiedTest {
                perturbs: vec![],
                control: control.map(ClaimId::from),
                faithful: faithful.iter().map(|&g| g.into()).collect(),
                fails_if: fails_if
                    .iter()
                    .map(|&g| ("statement".into(), g.into()))
                    .collect(),
            },
        }
    }

    fn source() -> Claim {
        Claim {
            id: "s".into(),
            about: "docs".into(),
            clauses: vec!["statement".into()],
            needs: vec![],
            evidence: Evidence::UnverifiedSource,
        }
    }

    fn st() -> ClauseId {
        ClauseId::from("statement")
    }

    use RunId::*;

    #[test]
    fn plan_without_a_control_runs_the_unreachable_stand_in() {
        assert_eq!(
            plan(&tested(None, &["ok"], &["bad"]), Tier::Fast),
            vec![
                Faithful("ok".into()),
                WrongWorld("bad".into()),
                Unreachable("geo".into())
            ]
        );
        assert_eq!(
            plan(&tested(None, &["ok"], &["bad"]), Tier::Real),
            vec![Real]
        );
    }

    #[test]
    fn plan_without_a_faithful_stand_in_runs_each_wrong_world_stand_in_in_process() {
        assert_eq!(
            plan(&tested(None, &[], &["x", "bad", "x"]), Tier::Real),
            vec![Real, InProcess("x".into()), InProcess("bad".into())]
        );
        assert_eq!(
            plan(&tested(Some("k"), &[], &["bad"]), Tier::Real),
            vec![Control("k".into()), Real, InProcess("bad".into())]
        );
    }

    #[test]
    fn the_real_tier_verdict_without_a_faithful_stand_in_needs_each_in_process_failure() {
        let c = tested(None, &[], &["bad", "other"]);
        let mut t = RunTable::default();
        t.real.insert(("c".into(), st()), Outcome::Pass);
        t.proc
            .insert(("c".into(), st(), "bad".into()), Outcome::AssertFail);
        t.proc
            .insert(("c".into(), st(), "other".into()), Outcome::Pass);
        assert_eq!(
            verdict_real_tier(&t, &c),
            Err(vec![Reason::Run {
                run: InProcess("other".into()),
                clause: None,
                got: Some(Outcome::Pass)
            }])
        );
        t.proc
            .insert(("c".into(), st(), "other".into()), Outcome::AssertFail);
        assert_eq!(verdict_real_tier(&t, &c), Ok(()));
        // A repeated wrong-world stand-in is one run, and one reason.
        let r = tested(None, &[], &["bad", "bad"]);
        t.proc
            .insert(("c".into(), st(), "bad".into()), Outcome::Pass);
        assert_eq!(
            verdict_real_tier(&t, &r),
            Err(vec![Reason::Run {
                run: InProcess("bad".into()),
                clause: None,
                got: Some(Outcome::Pass)
            }])
        );
        // With a faithful stand-in, the in-process rows are not read.
        let f = tested(None, &["ok"], &["bad"]);
        t.proc
            .insert(("c".into(), st(), "bad".into()), Outcome::Pass);
        assert_eq!(verdict_real_tier(&t, &f), Ok(()));
    }

    #[test]
    fn plan_with_a_control_runs_it_instead_of_the_unreachable_stand_in() {
        let c = tested(Some("k"), &["ok"], &["bad"]);
        assert_eq!(
            plan(&c, Tier::Fast),
            vec![Faithful("ok".into()), WrongWorld("bad".into())]
        );
        assert_eq!(plan(&c, Tier::Real), vec![Control("k".into()), Real]);
    }

    #[test]
    fn plan_runs_a_repeated_entry_once() {
        assert_eq!(
            plan(
                &tested(Some("k"), &["ok", "ok"], &["x", "bad", "x"]),
                Tier::Fast
            ),
            vec![
                Faithful("ok".into()),
                WrongWorld("x".into()),
                WrongWorld("bad".into())
            ]
        );
    }

    #[test]
    fn plan_for_a_source_claim_is_its_real_run_only() {
        assert_eq!(plan(&source(), Tier::Fast), vec![]);
        assert_eq!(plan(&source(), Tier::Real), vec![Real]);
    }

    #[test]
    fn a_source_claim_is_green_in_the_fast_tier() {
        assert_eq!(verdict_fast(&RunTable::default(), &source()), Ok(()));
    }

    #[test]
    fn a_claim_with_no_faithful_stand_in_is_green_on_its_other_runs() {
        let c = tested(None, &[], &["bad"]);
        let mut t = RunTable::default();
        t.stand_in
            .insert(("c".into(), st(), "bad".into()), Outcome::AssertFail);
        t.unreachable
            .insert(("c".into(), "geo".into()), Outcome::Error);
        assert_eq!(verdict_fast(&t, &c), Ok(()));
    }

    #[test]
    fn a_claim_with_no_faithful_stand_in_is_red_on_a_failing_run() {
        let c = tested(None, &[], &["bad"]);
        assert_eq!(
            verdict(&RunTable::default(), &c, Tier::Fast),
            Err(vec![
                Reason::Run {
                    run: WrongWorld("bad".into()),
                    clause: None,
                    got: None
                },
                Reason::Run {
                    run: Unreachable("geo".into()),
                    clause: None,
                    got: None
                },
            ])
        );
    }

    #[test]
    fn record_writes_the_row_get_reads() {
        let c = ClaimId::from("c");
        let runs = [
            Faithful("f".into()),
            WrongWorld("g".into()),
            Unreachable("a".into()),
            Control("k".into()),
            Real,
            InProcess("g".into()),
            Perturbation("p".into()),
        ];
        let mut t = RunTable::default();
        for run in &runs {
            let clause = match run {
                Unreachable(_) | Control(_) => None,
                _ => Some(st()),
            };
            assert_eq!(t.get(&c, run, clause.as_ref()), None);
            t.record(&c, run, &[(st(), Outcome::AssertFail)]);
            assert_eq!(
                t.get(&c, run, clause.as_ref()),
                Some(Outcome::AssertFail),
                "{run}"
            );
        }
        assert_eq!(
            (
                t.stand_in.len(),
                t.unreachable.len(),
                t.ctl.len(),
                t.real.len(),
                t.proc.len()
            ),
            (2, 1, 1, 1, 2)
        );
    }

    #[test]
    fn a_reason_names_the_run_its_need_and_what_it_got() {
        let r = Reason::Run {
            run: WrongWorld("bad".into()),
            clause: None,
            got: Some(Outcome::Pass),
        };
        assert_eq!(
            r.to_string(),
            "wrong-world stand-in bad: needs an assertion failure, got a pass"
        );
        let r = Reason::Run {
            run: Unreachable("geo".into()),
            clause: None,
            got: None,
        };
        assert_eq!(
            r.to_string(),
            "unreachable stand-in of geo: needs an assertion failure or an error, didn't run"
        );
        assert_eq!(Faithful("f".into()).to_string(), "faithful stand-in f");
        assert_eq!(Control("k".into()).to_string(), "control k");
        assert_eq!(Real.to_string(), "the real system");
        assert_eq!(
            InProcess("g".into()).to_string(),
            "wrong-world stand-in g in the claim's process"
        );
    }

    #[test]
    fn accepts_follows_each_runs_demand() {
        use Outcome::*;
        let cases: [(RunId, [bool; 4]); 7] = [
            // got: None, Pass, AssertFail, Error
            (Faithful("f".into()), [false, true, false, false]),
            (WrongWorld("f".into()), [false, false, true, false]),
            (Unreachable("a".into()), [false, false, true, true]),
            (Control("k".into()), [false, true, false, false]),
            (Real, [false, true, false, false]),
            (InProcess("f".into()), [false, false, true, false]),
            (Perturbation("f".into()), [false, false, true, false]),
        ];
        for (run, want) in cases {
            let got = [None, Some(Pass), Some(AssertFail), Some(Error)].map(|o| run.accepts(o));
            assert_eq!(got, want, "{run:?}");
        }
    }

    /// Every list of up to three outcomes: `whole` is a pass exactly when
    /// the list is nonempty and all pass; otherwise an error exactly when
    /// it is empty or holds an error; otherwise an assertion failure. A
    /// one-outcome list gives that outcome.
    /// A tested claim with clauses `a` and `b`, no faithful stand-in, and the
    /// wrong-world stand-in `g` listed under `a` only.
    fn two_clause_no_faithful() -> Claim {
        Claim {
            id: "c".into(),
            about: "geo".into(),
            clauses: vec!["a".into(), "b".into()],
            needs: vec![],
            evidence: Evidence::VerifiedTest {
                perturbs: vec![],
                control: None,
                faithful: vec![],
                fails_if: vec![("a".into(), "g".into())],
            },
        }
    }

    #[test]
    fn an_unreachable_stand_in_or_control_row_is_the_whole_run_over_every_clause() {
        let c = ClaimId::from("c");
        let mut t = RunTable::default();
        t.record(
            &c,
            &Unreachable("geo".into()),
            &[
                ("a".into(), Outcome::Pass),
                ("b".into(), Outcome::AssertFail),
            ],
        );
        t.record(
            &c,
            &Control("k".into()),
            &[("a".into(), Outcome::Pass), ("b".into(), Outcome::Error)],
        );
        assert_eq!(
            t.get(&c, &Unreachable("geo".into()), None),
            Some(Outcome::AssertFail)
        );
        assert_eq!(t.get(&c, &Control("k".into()), None), Some(Outcome::Error));
    }

    #[test]
    fn an_in_process_run_is_judged_on_the_clause_its_stand_in_is_listed_under() {
        let claim = two_clause_no_faithful();
        let mut t = RunTable::default();
        t.record(
            &claim.id,
            &Real,
            &[("a".into(), Outcome::Pass), ("b".into(), Outcome::Pass)],
        );
        t.record(
            &claim.id,
            &InProcess("g".into()),
            &[
                ("a".into(), Outcome::AssertFail),
                ("b".into(), Outcome::Pass),
            ],
        );
        assert_eq!(verdict_real_tier(&t, &claim), Ok(()));
    }

    #[test]
    fn whole_over_every_list_of_up_to_three_outcomes() {
        use Outcome::*;
        let all = [Pass, AssertFail, Error];
        let mut lists: Vec<Vec<Outcome>> = vec![vec![]];
        for len in 1..=3 {
            let mut next = Vec::new();
            for l in lists.iter().filter(|l| l.len() == len - 1) {
                for o in all {
                    let mut l = l.clone();
                    l.push(o);
                    next.push(l);
                }
            }
            lists.extend(next);
        }
        assert_eq!(lists.len(), 1 + 3 + 9 + 27);
        for l in &lists {
            let want = if !l.is_empty() && l.iter().all(|o| *o == Pass) {
                Pass
            } else if l.is_empty() || l.contains(&Error) {
                Error
            } else {
                AssertFail
            };
            assert_eq!(whole(l), want, "{l:?}");
        }
        for o in all {
            assert_eq!(whole(&[o]), o);
        }
    }

    /// A tested claim with clauses `a` and `b`, `b` needing `a` when
    /// `needs`; faithful stand-in `ok`, wrong-world stand-in `ga` under `a` and
    /// `gb` under `b`; control `k`.
    fn two_clause(needs: bool) -> Claim {
        Claim {
            id: "c".into(),
            about: "geo".into(),
            clauses: vec!["a".into(), "b".into()],
            needs: if needs {
                vec![("b".into(), "a".into())]
            } else {
                vec![]
            },
            evidence: Evidence::VerifiedTest {
                control: Some("k".into()),
                faithful: vec!["ok".into()],
                fails_if: vec![("a".into(), "ga".into()), ("b".into(), "gb".into())],
                perturbs: vec![],
            },
        }
    }

    /// The fast-tier rows of `two_clause`: `ok` passes both clauses, each
    /// wrong-world stand-in fails its own clause, and `ga` gives `ga_b` on `b`.
    fn two_clause_fast(ga_b: Outcome) -> RunTable {
        let mut t = RunTable::default();
        let c = ClaimId::from("c");
        t.record(
            &c,
            &Faithful("ok".into()),
            &[("a".into(), Outcome::Pass), ("b".into(), Outcome::Pass)],
        );
        t.record(
            &c,
            &WrongWorld("ga".into()),
            &[("a".into(), Outcome::AssertFail), ("b".into(), ga_b)],
        );
        t.record(
            &c,
            &WrongWorld("gb".into()),
            &[
                ("a".into(), Outcome::Pass),
                ("b".into(), Outcome::AssertFail),
            ],
        );
        t
    }

    /// A tested claim with the chain of clauses `a`, `b`, `c` (`b` needs
    /// `a`, `c` needs `b`); faithful stand-in `ok`; wrong-world stand-ins `ga`,
    /// `gb`, `gc`, one under each clause; control `k`. Lean's `fast_live`
    /// claims `c3`, `c3b` and `cx`, as one chain.
    fn chain() -> Claim {
        let k = |s: &str| ClauseId::from(s);
        Claim {
            id: "c".into(),
            about: "geo".into(),
            clauses: vec![k("a"), k("b"), k("c")],
            needs: vec![(k("b"), k("a")), (k("c"), k("b"))],
            evidence: Evidence::VerifiedTest {
                control: Some("k".into()),
                faithful: vec!["ok".into()],
                fails_if: vec![
                    (k("a"), "ga".into()),
                    (k("b"), "gb".into()),
                    (k("c"), "gc".into()),
                ],
                perturbs: vec![],
            },
        }
    }

    /// `chain`'s fast rows with every wrong world isolated: `ok` passes every
    /// clause, each wrong-world stand-in fails its own clause only.
    fn chain_fast() -> RunTable {
        let c = ClaimId::from("c");
        let mut t = RunTable::default();
        let row = |own: Option<&str>| -> Vec<(ClauseId, Outcome)> {
            ["a", "b", "c"]
                .map(|j| {
                    let o = if own == Some(j) {
                        Outcome::AssertFail
                    } else {
                        Outcome::Pass
                    };
                    (ClauseId::from(j), o)
                })
                .to_vec()
        };
        t.record(&c, &Faithful("ok".into()), &row(None));
        for (g, own) in [("ga", "a"), ("gb", "b"), ("gc", "c")] {
            t.record(&c, &WrongWorld(g.into()), &row(Some(own)));
        }
        t
    }

    fn isolation(g: &str, filed: &str, clause: &str, got: Outcome) -> Reason {
        Reason::Isolation {
            run: WrongWorld(g.into()),
            filed: filed.into(),
            clause: clause.into(),
            got: Some(got),
        }
    }

    /// `needs` is direct: in `a`'s world `b` (needs `a`) is exempt, `c`
    /// (needs `b`, which needs `a`) is not. Lean's `c3`.
    #[test]
    fn needs_is_direct_not_transitive() {
        let c = chain();
        assert_eq!(verdict_fast(&chain_fast(), &c), Ok(()));
        let mut t = chain_fast();
        t.stand_in
            .insert(("c".into(), "b".into(), "ga".into()), Outcome::AssertFail);
        assert_eq!(verdict_fast(&t, &c), Ok(()));
        t.stand_in
            .insert(("c".into(), "c".into(), "ga".into()), Outcome::AssertFail);
        assert_eq!(
            verdict_fast(&t, &c),
            Err(vec![isolation("ga", "a", "c", Outcome::AssertFail)])
        );
    }

    /// One clause needing `k` exempts that clause only: in `b`'s world `c`
    /// is exempt, `a` is not. Lean's `c3b`.
    #[test]
    fn a_needed_clause_exempts_only_the_clauses_that_need_it() {
        let c = chain();
        let mut t = chain_fast();
        t.stand_in
            .insert(("c".into(), "c".into(), "gb".into()), Outcome::Error);
        assert_eq!(verdict_fast(&t, &c), Ok(()));
        t.stand_in
            .insert(("c".into(), "a".into(), "gb".into()), Outcome::Error);
        assert_eq!(
            verdict_fast(&t, &c),
            Err(vec![isolation("gb", "b", "a", Outcome::Error)])
        );
    }

    /// A dependent clause is exempt only in the worlds of the clause it
    /// needs: in `c`'s world, which nothing needs, `b` must pass though it
    /// needs `a`. Lean's `cx`.
    #[test]
    fn a_dependent_is_exempt_only_in_its_needed_clauses_worlds() {
        let mut t = chain_fast();
        t.stand_in
            .insert(("c".into(), "b".into(), "gc".into()), Outcome::AssertFail);
        assert_eq!(
            verdict_fast(&t, &chain()),
            Err(vec![isolation("gc", "c", "b", Outcome::AssertFail)])
        );
    }

    #[test]
    fn a_wrong_world_breaking_another_clause_is_red_naming_both_clauses() {
        let t = two_clause_fast(Outcome::AssertFail);
        let want = Reason::Isolation {
            run: WrongWorld("ga".into()),
            filed: "a".into(),
            clause: "b".into(),
            got: Some(Outcome::AssertFail),
        };
        assert_eq!(
            verdict_fast(&t, &two_clause(false)),
            Err(vec![want.clone()])
        );
        assert_eq!(
            want.to_string(),
            "wrong-world stand-in ga (for clause a), clause b: needs a pass, got an assertion failure"
        );
        assert_eq!(want.run(), &WrongWorld("ga".into()));
        assert_eq!(
            verdict_fast(&two_clause_fast(Outcome::Pass), &two_clause(false)),
            Ok(())
        );
    }

    #[test]
    fn a_clause_needing_the_filed_clause_is_exempt_and_only_there() {
        for o in [Outcome::AssertFail, Outcome::Error] {
            assert_eq!(
                verdict_fast(&two_clause_fast(o), &two_clause(true)),
                Ok(()),
                "{o:?}"
            );
        }
        // a doesn't need b: gb must leave a passing.
        let mut t = two_clause_fast(Outcome::Pass);
        t.stand_in
            .insert(("c".into(), "a".into(), "gb".into()), Outcome::Error);
        assert_eq!(
            verdict_fast(&t, &two_clause(true)),
            Err(vec![Reason::Isolation {
                run: WrongWorld("gb".into()),
                filed: "b".into(),
                clause: "a".into(),
                got: Some(Outcome::Error),
            }])
        );
    }

    #[test]
    fn a_perturbation_is_judged_with_isolation_in_the_claims_process() {
        let mut c = two_clause(false);
        let Evidence::VerifiedTest { perturbs, .. } = &mut c.evidence else {
            unreachable!()
        };
        perturbs.push(("a".into(), "p".into()));
        assert_eq!(
            plan(&c, Tier::Real),
            vec![Control("k".into()), Real, Perturbation("p".into())]
        );
        let mut t = RunTable::default();
        t.record(&c.id, &Control("k".into()), &[(st(), Outcome::Pass)]);
        t.record(
            &c.id,
            &Real,
            &[("a".into(), Outcome::Pass), ("b".into(), Outcome::Pass)],
        );
        t.record(
            &c.id,
            &Perturbation("p".into()),
            &[
                ("a".into(), Outcome::AssertFail),
                ("b".into(), Outcome::AssertFail),
            ],
        );
        let want = Reason::Isolation {
            run: Perturbation("p".into()),
            filed: "a".into(),
            clause: "b".into(),
            got: Some(Outcome::AssertFail),
        };
        assert_eq!(verdict_real_tier(&t, &c), Err(vec![want.clone()]));
        assert_eq!(
            want.to_string(),
            "perturbation p in the claim's process (for clause a), clause b: needs a pass, got an assertion failure"
        );
        // The fast tier never reads it.
        assert!(!plan(&c, Tier::Fast).contains(&Perturbation("p".into())));
    }

    /// A claim with two clauses: a reason names the clause it judged; a
    /// faithful stand-in must pass both; a wrong-world stand-in fails only the
    /// clause it is listed under.
    #[test]
    fn a_two_clause_claims_reason_names_its_clause() {
        let (a, b) = (ClauseId::from("a"), ClauseId::from("b"));
        let c = Claim {
            id: "c".into(),
            about: "geo".into(),
            clauses: vec![a.clone(), b.clone()],
            needs: vec![],
            evidence: Evidence::VerifiedTest {
                perturbs: vec![],
                control: Some("k".into()),
                faithful: vec!["ok".into()],
                fails_if: vec![(a.clone(), "bad".into())],
            },
        };
        let mut t = RunTable::default();
        t.record(
            &c.id,
            &Faithful("ok".into()),
            &[(a.clone(), Outcome::Pass), (b.clone(), Outcome::AssertFail)],
        );
        t.record(
            &c.id,
            &WrongWorld("bad".into()),
            &[(a.clone(), Outcome::AssertFail), (b.clone(), Outcome::Pass)],
        );
        let red = Reason::Run {
            run: Faithful("ok".into()),
            clause: Some(b.clone()),
            got: Some(Outcome::AssertFail),
        };
        assert_eq!(verdict_fast(&t, &c), Err(vec![red.clone()]));
        assert_eq!(
            red.to_string(),
            "faithful stand-in ok, clause b: needs a pass, got an assertion failure"
        );
        t.record(
            &c.id,
            &Real,
            &[(a, Outcome::Pass), (b.clone(), Outcome::Error)],
        );
        t.record(&c.id, &Control("k".into()), &[(st(), Outcome::Pass)]);
        assert_eq!(
            verdict_real_tier(&t, &c),
            Err(vec![Reason::Run {
                run: Real,
                clause: Some(b),
                got: Some(Outcome::Error)
            }])
        );
    }
}
