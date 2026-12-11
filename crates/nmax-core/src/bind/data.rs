//! Declarations, runs and run tables as a binding gives them, and their
//! conversion to the core's types: declarations become the core's
//! neighbourhood data (`crate::neighbourhood`), so the model a binding's
//! claim is judged on is built by the same code as Rust's. Keys are the
//! binding's integer handles (`u32`); IDs are the core's.

use std::collections::BTreeMap;

use crate::declare::Vocabulary;
use crate::events::{Event, fold};
use crate::model::{About, ClaimId, ClauseId, Evidence, WorldId};
use crate::neighbourhood as nb;
use crate::report::{self, Dependency, Done, Ran};
use crate::run::{Outcome, RunId, RunTable};
use crate::validate::ValidationError;
use crate::version::DeclaredVersion;

/// A claim's control: explicitly none, or the control's key and ID.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ControlRef {
    None,
    Claim { key: u32, id: ClaimId },
}

/// A claim's declaration as plain data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claim {
    pub key: u32,
    pub id: ClaimId,
    pub interface: nb::Interface<u32>,
    pub control: ControlRef,
    pub faithful: Vec<nb::World<u32>>,
    pub form: nb::Form<u32>,
}

/// A claim and its control's declaration, if it has one: present exactly
/// when the claim's `control` names one, with that key and ID.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Neighbourhood {
    pub claim: Claim,
    pub control: Option<Claim>,
}

/// A claim's declaration as the core's plain data, and its control's key.
fn claim_and_control(c: Claim) -> (nb::ClaimData<u32>, Option<u32>) {
    let (control, key) = match c.control {
        ControlRef::None => (None, None),
        ControlRef::Claim { key, id } => (Some(id), Some(key)),
    };
    let data = nb::ClaimData {
        key: c.key,
        id: c.id,
        interface: c.interface,
        control,
        faithful: c.faithful,
        form: c.form,
    };
    (data, key)
}

/// A claim's declaration as the core's plain data.
pub fn claim_data(c: Claim) -> nb::ClaimData<u32> {
    claim_and_control(c).0
}

/// The claim's and its control's declarations as the core's plain data;
/// refused unless the neighbourhood's control is the one the claim names
/// (by key and ID), or both are absent.
pub fn declarations(
    n: Neighbourhood,
) -> Result<(nb::ClaimData<u32>, Option<nb::ClaimData<u32>>), String> {
    let (claim, named) = claim_and_control(n.claim);
    let given = n.control.map(claim_data);
    match (&claim.control, named, &given) {
        (None, None, None) => {}
        (Some(id), Some(k), Some(g)) if g.key == k && g.id == *id => {}
        (Some(id), Some(k), None) => {
            return Err(format!(
                "nmax: claim {} names control {id} (key {k}), but the neighbourhood has no control",
                claim.id
            ));
        }
        (Some(id), Some(k), Some(g)) => {
            return Err(format!(
                "nmax: claim {} names control {id} (key {k}), but the neighbourhood's control is {} (key {})",
                claim.id, g.id, g.key
            ));
        }
        (_, _, Some(g)) => {
            return Err(format!(
                "nmax: claim {} has no control, but the neighbourhood gives control {} (key {})",
                claim.id, g.id, g.key
            ));
        }
        _ => unreachable!("a claim's control ID and key are given together"),
    }
    Ok((claim, given))
}

// Fixture-only: a whole model (spec/lean/fixtures), each claim either a
// declaration (`Claim`, the conversion the neighbourhoods use) or, for what
// no declaration can say, the model's own shape.

/// A tested claim's or a source claim's evidence in the model's own shape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RawEvidence {
    Tested {
        control: ControlRef,
        faithful: Vec<WorldId>,
        fails_if: Vec<(ClauseId, WorldId)>,
        perturbs: Vec<(ClauseId, WorldId)>,
    },
    Source,
}

/// A claim in the model's own shape: a source claim, or a tested claim
/// listing a wrong world or a need under a clause it doesn't declare.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawClaim {
    pub id: ClaimId,
    pub about: About,
    pub clauses: Vec<ClauseId>,
    pub needs: Vec<(ClauseId, ClauseId)>,
    pub evidence: RawEvidence,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelClaim {
    Declared(Claim),
    Raw(RawClaim),
}

/// A whole model: its claims in order, its stand-ins and perturbations,
/// and the interfaces with an unreachable stand-in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Model {
    pub claims: Vec<ModelClaim>,
    pub stand_ins: Vec<nb::World<u32>>,
    pub perturbations: Vec<nb::World<u32>>,
    pub unreachable: Vec<nb::Interface<u32>>,
}

fn raw_claim(c: RawClaim) -> crate::Claim {
    crate::Claim {
        id: c.id,
        about: c.about,
        clauses: c.clauses,
        needs: c.needs,
        evidence: match c.evidence {
            RawEvidence::Tested {
                control,
                faithful,
                fails_if,
                perturbs,
            } => Evidence::VerifiedTest {
                control: match control {
                    ControlRef::None => None,
                    ControlRef::Claim { id, .. } => Some(id),
                },
                faithful,
                fails_if,
                perturbs,
            },
            RawEvidence::Source => Evidence::UnverifiedSource,
        },
    }
}

/// A model's claim: a declaration through the core's `claim_of`, or the
/// model's own shape.
pub fn model_claim(c: ModelClaim) -> crate::Claim {
    match c {
        ModelClaim::Declared(claim) => nb::claim_of(&claim_data(claim)),
        ModelClaim::Raw(claim) => raw_claim(claim),
    }
}

fn shape(w: nb::World<u32>) -> crate::WorldDecl {
    crate::WorldDecl {
        id: w.id,
        about: w.interface.about,
    }
}

/// The model's own shape.
pub fn model(m: Model) -> crate::Model {
    crate::Model {
        claims: m.claims.into_iter().map(model_claim).collect(),
        stand_ins: m.stand_ins.into_iter().map(shape).collect(),
        perturbations: m.perturbations.into_iter().map(shape).collect(),
        unreachable: m.unreachable.into_iter().map(|i| i.about).collect(),
    }
}

/// A broken rule: its name as the Lean fixtures write it, the IDs at
/// fault (each rule's own fields), and its text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Violation {
    pub rule: String,
    pub claim: Option<String>,
    pub stand_in: Option<String>,
    pub about: Option<String>,
    pub control: Option<String>,
    pub clause: Option<String>,
    pub world: Option<String>,
    pub perturbation: Option<String>,
    pub text: String,
}

/// A validation error as a violation.
pub fn violation(e: &ValidationError) -> Violation {
    use ValidationError as E;
    let s = |x: &dyn ToString| Some(x.to_string());
    let mut v = Violation {
        rule: e.rule().to_owned(),
        claim: e.claim().map(ToString::to_string),
        text: e.to_string(),
        ..Violation::default()
    };
    match e {
        E::DupClaim { claim } => v.claim = s(claim),
        E::NoClauses { .. } => {}
        E::DupWorld { world } => v.world = s(world),
        E::DupUnreachable { about } | E::NoUnreachable { about } => v.about = s(about),
        E::BadControl { control, .. }
        | E::ControlHasControl { control, .. }
        | E::ControlAbout { control, .. } => v.control = s(control),
        E::ClauseNoWrongWorld { clause, .. }
        | E::UndeclaredClause { clause, .. }
        | E::DupClause { clause, .. }
        | E::NeedsCycle { clause, .. } => v.clause = s(clause),
        E::SharedWrongWorld { world, .. } => v.world = s(world),
        E::MissingPerturbation { perturbation, .. } | E::AboutViaPerturb { perturbation, .. } => {
            v.perturbation = s(perturbation)
        }
        E::MissingStandIn { stand_in, .. }
        | E::MissingFaithful { stand_in, .. }
        | E::AboutViaFaithful { stand_in, .. }
        | E::AboutViaFailsIf { stand_in, .. }
        | E::BothRoles { stand_in, .. } => v.stand_in = s(stand_in),
        E::ControlNotFaithful {
            stand_in, control, ..
        } => {
            v.stand_in = s(stand_in);
            v.control = s(control);
        }
    }
    v
}

/// Why a run errored: a cause every wrapper detects, by kind, or a text
/// the binding's language makes (`Cause`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Errored {
    Threw {
        message: String,
    },
    UnnamedAsserting,
    OtherClaimsClause {
        clause: String,
        of: String,
        run_of: String,
    },
    UndeclaredClause {
        claim: String,
        clause: String,
    },
    NestedClause {
        clause: String,
    },
    Cause {
        text: String,
    },
}

/// Why a run left no row, by kind (the value's end is `Run::dispose`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoRow {
    RealFailed { message: String },
    FactoryFailed { message: String },
    FactoryEnded { message: String },
    SkippedNoValue,
    SkippedControlFailed,
}

/// What a run came to: its assertion events in order and why it errored
/// (none: it didn't), or no row and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunResult {
    Rows {
        events: Vec<Event<String>>,
        errors: Vec<Errored>,
    },
    NoRow {
        reason: NoRow,
    },
}

/// How the run's own value ended: ended well, or its end raised, which
/// leaves no row, after the run's own cause. A run with no value of its
/// own (the control, the real run, a skipped run) gives `Ok`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dispose {
    Ok,
    Threw { message: String },
}

/// One run as the runner recorded it, and where it ended, when known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub run: RunId,
    pub result: RunResult,
    pub dispose: Dispose,
    pub at: Option<String>,
    /// The frames where the run last ended abnormally, one per line.
    pub backtrace: Option<String>,
}

fn errored(e: &Errored, v: &Vocabulary) -> String {
    use report::Errored as E;
    match e {
        Errored::Threw { message } => E::Ended(message).cause(v),
        Errored::UnnamedAsserting => E::UnnamedAsserting.cause(v),
        Errored::OtherClaimsClause { clause, of, run_of } => {
            E::OtherClaimsClause { clause, of, run_of }.cause(v)
        }
        Errored::UndeclaredClause { claim, clause } => {
            E::UndeclaredClause { claim, clause }.cause(v)
        }
        Errored::NestedClause { clause } => E::NestedClause { clause }.cause(v),
        Errored::Cause { text } => text.clone(),
    }
}

/// A no-row kind's cause, in `v`'s words.
pub fn no_row(n: &NoRow, v: &Vocabulary) -> String {
    use report::NoRow as N;
    match n {
        NoRow::RealFailed { message } => N::RealFailed(message).cause(v),
        NoRow::FactoryFailed { message } => N::FactoryFailed(message).cause(v),
        NoRow::FactoryEnded { message } => N::FactoryEnded(message).cause(v),
        NoRow::SkippedNoValue => N::SkippedNoValue.cause(v),
        NoRow::SkippedControlFailed => N::SkippedControlFailed.cause(v),
    }
}

/// The clauses a run of `claim` records, and whether they are named; a
/// control run records its control's.
pub struct Clauses {
    pub claim: (ClaimId, Vec<ClauseId>, bool),
    pub control: Option<(ClaimId, Vec<ClauseId>, bool)>,
}

fn clauses_of(d: &nb::ClaimData<u32>) -> (ClaimId, Vec<ClauseId>, bool) {
    (
        d.id.clone(),
        nb::claim_of(d).clauses,
        matches!(d.form, nb::Form::Named(_)),
    )
}

impl Clauses {
    pub fn of(claim: &nb::ClaimData<u32>, control: Option<&nb::ClaimData<u32>>) -> Self {
        Self {
            claim: clauses_of(claim),
            control: control.map(clauses_of),
        }
    }
}

/// One run as the core's report reads it: its events folded and its
/// errors recorded, or no row; then its value's end raising leaves no row,
/// after the run's earlier cause.
pub fn done(r: Run, clauses: &Clauses, v: &Vocabulary) -> Result<Done<String>, String> {
    let (ks, named) = match &r.run {
        RunId::Control(k) => match &clauses.control {
            Some((c, ks, named)) if c == k => (ks.clone(), *named),
            _ => {
                return Err(format!(
                    "nmax: a run of control {k}, which isn't claim {}'s control",
                    clauses.claim.0
                ));
            }
        },
        _ => (clauses.claim.1.clone(), clauses.claim.2),
    };
    let result: Result<Ran<String>, String> = match r.result {
        RunResult::Rows { events, errors } => {
            let mut record = fold(events);
            for e in &errors {
                record.error(errored(e, v));
            }
            Ok(Ran {
                clauses: ks,
                named,
                run: record,
            })
        }
        RunResult::NoRow { reason } => Err(no_row(&reason, v)),
    };
    let result = match r.dispose {
        Dispose::Ok => result,
        Dispose::Threw { message } => Err(crate::real_tier::spoiled(&result, &message, v)),
    };
    Ok(Done {
        run: r.run,
        result,
        at: r.at,
        backtrace: r.backtrace,
    })
}

/// A per-clause row of a stand-in or in-process table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClauseRow {
    pub claim: ClaimId,
    pub clause: ClauseId,
    pub world: WorldId,
    pub outcome: Outcome,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnreachableRow {
    pub claim: ClaimId,
    pub about: About,
    pub outcome: Outcome,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RealRow {
    pub claim: ClaimId,
    pub clause: ClauseId,
    pub outcome: Outcome,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControlRow {
    pub claim: ClaimId,
    pub control: ClaimId,
    pub outcome: Outcome,
}

/// What the runs recorded, as rows; a missing row is a run that didn't
/// happen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunRows {
    pub stand_in: Vec<ClauseRow>,
    pub unreachable: Vec<UnreachableRow>,
    pub real: Vec<RealRow>,
    pub ctl: Vec<ControlRow>,
    pub proc: Vec<ClauseRow>,
}

/// Inserts each row, described by `describe` for the refusal of a row key
/// given twice.
fn rows<K: Ord>(
    table: &str,
    describe: impl Fn(&K) -> String,
    rows: impl IntoIterator<Item = (K, Outcome)>,
) -> Result<BTreeMap<K, Outcome>, String> {
    let mut out = BTreeMap::new();
    for (k, o) in rows {
        if out.contains_key(&k) {
            return Err(format!(
                "nmax: run table: {table} row {} given twice",
                describe(&k)
            ));
        }
        out.insert(k, o);
    }
    Ok(out)
}

/// The core's run table from its rows; refused when a row's key is given
/// twice.
pub fn table(t: RunRows) -> Result<RunTable, String> {
    let clause_row = |r: ClauseRow| ((r.claim, r.clause, r.world), r.outcome);
    let per_clause =
        |(c, k, g): &(ClaimId, ClauseId, WorldId)| format!("claim {c}, clause {k}, world {g}");
    Ok(RunTable {
        stand_in: rows(
            "standIn",
            per_clause,
            t.stand_in.into_iter().map(clause_row),
        )?,
        unreachable: rows(
            "unreachable",
            |(c, a)| format!("claim {c}, about {a}"),
            t.unreachable
                .into_iter()
                .map(|r| ((r.claim, r.about), r.outcome)),
        )?,
        real: rows(
            "real",
            |(c, k)| format!("claim {c}, clause {k}"),
            t.real.into_iter().map(|r| ((r.claim, r.clause), r.outcome)),
        )?,
        ctl: rows(
            "ctl",
            |(c, k)| format!("claim {c}, control {k}"),
            t.ctl.into_iter().map(|r| ((r.claim, r.control), r.outcome)),
        )?,
        proc: rows("proc", per_clause, t.proc.into_iter().map(clause_row))?,
    })
}

/// A run table's rows, in its keys' order.
pub fn rows_of(t: RunTable) -> RunRows {
    let clause_row =
        |((claim, clause, world), outcome): ((ClaimId, ClauseId, WorldId), Outcome)| ClauseRow {
            claim,
            clause,
            world,
            outcome,
        };
    RunRows {
        stand_in: t.stand_in.into_iter().map(clause_row).collect(),
        unreachable: t
            .unreachable
            .into_iter()
            .map(|((claim, about), outcome)| UnreachableRow {
                claim,
                about,
                outcome,
            })
            .collect(),
        real: t
            .real
            .into_iter()
            .map(|((claim, clause), outcome)| RealRow {
                claim,
                clause,
                outcome,
            })
            .collect(),
        ctl: t
            .ctl
            .into_iter()
            .map(|((claim, control), outcome)| ControlRow {
                claim,
                control,
                outcome,
            })
            .collect(),
        proc: t.proc.into_iter().map(clause_row).collect(),
    }
}

/// What a claim states: its `statement`, or its named clauses' names and
/// texts in declaration order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stated {
    Statement(String),
    Clauses(Vec<(String, String)>),
}

/// A claim's header as declared: what it states, its scope, its version
/// and the assumptions it depends on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    pub stated: Stated,
    pub scope: String,
    pub version: DeclaredVersion,
    pub depends_on: Vec<Dependency>,
}

/// What a claim states: its statement, or a `K: text` line per clause.
fn stated(s: &Stated) -> String {
    match s {
        Stated::Statement(statement) => statement.clone(),
        Stated::Clauses(clauses) => report::clauses_statement(
            &clauses
                .iter()
                .map(|(k, t)| (k.as_str(), t.as_str()))
                .collect::<Vec<_>>(),
        ),
    }
}

/// A claim's header: what it states, then its scope, version and
/// dependencies.
pub fn header(h: &Header) -> String {
    header_with_version(h, &h.version.to_string())
}

/// A claim's header with `version` for its version field (a red check's
/// annotated one), the declared version left out.
pub fn header_with_version(h: &Header, version: &str) -> String {
    report::header(&stated(&h.stated), &h.scope, version, &h.depends_on)
}

#[cfg(test)]
mod tests;
