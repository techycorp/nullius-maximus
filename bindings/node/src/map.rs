//! napi's DTOs to and from `nmax_core::bind`'s plain types, field for
//! field. The only rule here is JS's: a key arrives as a JS number and is
//! refused unless it is an integer from 0 to `u32::MAX`; everything else
//! (the checks, the conversion to the core's model, the calls) is the
//! core's.

use nmax_core::bind;
use nmax_core::events::{AssertFailure, Event};
use nmax_core::model::{About, ClaimId, ClauseId, WorldId};
use nmax_core::neighbourhood as nb;
use nmax_core::report::Dependency;
use nmax_core::run;
use nmax_core::version::{DeclaredVersion, Observed};

use crate::dto;

type Converted<T> = Result<T, String>;

/// A declaration's key: a JS number that is an integer from 0 to
/// `u32::MAX`, never coerced.
pub fn key(x: f64) -> Converted<u32> {
    if x.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&x) {
        Ok(x as u32)
    } else {
        Err(format!(
            "nmax: a key must be an integer from 0 to {}, not {x}",
            u32::MAX
        ))
    }
}

fn interface(i: dto::Interface) -> Converted<nb::Interface<u32>> {
    Ok(nb::Interface {
        key: key(i.key)?,
        about: About::new(i.about),
    })
}

fn dependency(d: dto::Dependency) -> Dependency {
    Dependency {
        id: d.id,
        statement: d.statement,
    }
}

fn world(w: dto::World) -> Converted<nb::World<u32>> {
    Ok(nb::World {
        key: key(w.key)?,
        id: WorldId::new(w.id),
        interface: interface(w.interface)?,
        depends_on: w.depends_on.into_iter().map(dependency).collect(),
    })
}

fn wrong_world(w: dto::WrongWorld) -> Converted<nb::WrongWorld<u32>> {
    Ok(match w {
        dto::WrongWorld::StandIn { world: w } => nb::WrongWorld::StandIn(world(w)?),
        dto::WrongWorld::Perturbation { world: w } => nb::WrongWorld::Perturbation(world(w)?),
    })
}

fn wrong_worlds(ws: Vec<dto::WrongWorld>) -> Converted<Vec<nb::WrongWorld<u32>>> {
    ws.into_iter().map(wrong_world).collect()
}

fn control(c: dto::ControlRef) -> Converted<bind::ControlRef> {
    Ok(match c {
        dto::ControlRef::None => bind::ControlRef::None,
        dto::ControlRef::Claim { key: k, id } => bind::ControlRef::Claim {
            key: key(k)?,
            id: ClaimId::new(id),
        },
    })
}

pub fn claim(c: dto::Claim) -> Converted<bind::Claim> {
    let control = control(c.control)?;
    Ok(bind::Claim {
        key: key(c.key)?,
        id: ClaimId::new(c.id),
        interface: interface(c.interface)?,
        control,
        faithful: c
            .faithful
            .into_iter()
            .map(world)
            .collect::<Converted<_>>()?,
        form: match c.form {
            dto::Form::Statement { fails_if } => nb::Form::Statement {
                fails_if: wrong_worlds(fails_if)?,
            },
            dto::Form::Named { clauses } => nb::Form::Named(
                clauses
                    .into_iter()
                    .map(|k| {
                        Ok(nb::NamedClause {
                            name: ClauseId::new(k.name),
                            needs: k.needs.into_iter().map(ClauseId::new).collect(),
                            fails_if: wrong_worlds(k.fails_if)?,
                        })
                    })
                    .collect::<Converted<_>>()?,
            ),
        },
    })
}

pub fn neighbourhood(n: dto::Neighbourhood) -> Converted<bind::Neighbourhood> {
    Ok(bind::Neighbourhood {
        claim: claim(n.claim)?,
        control: n.control.map(claim).transpose()?,
    })
}

fn listed(ls: Vec<dto::Listed>) -> Vec<(ClauseId, WorldId)> {
    ls.into_iter()
        .map(|l| (ClauseId::new(l.clause), WorldId::new(l.world)))
        .collect()
}

fn raw_claim(c: dto::RawClaim) -> Converted<bind::RawClaim> {
    Ok(bind::RawClaim {
        id: ClaimId::new(c.id),
        about: About::new(c.about),
        clauses: c.clauses.into_iter().map(ClauseId::new).collect(),
        needs: c
            .needs
            .into_iter()
            .map(|n| (ClauseId::new(n.clause), ClauseId::new(n.needs)))
            .collect(),
        evidence: match c.evidence {
            dto::RawEvidence::Tested {
                control: c,
                faithful,
                fails_if,
                perturbs,
            } => bind::RawEvidence::Tested {
                control: control(c)?,
                faithful: faithful.into_iter().map(WorldId::new).collect(),
                fails_if: listed(fails_if),
                perturbs: listed(perturbs),
            },
            dto::RawEvidence::Source => bind::RawEvidence::Source,
        },
    })
}

pub fn model_claim(c: dto::ModelClaim) -> Converted<bind::ModelClaim> {
    Ok(match c {
        dto::ModelClaim::Declared { claim: c } => bind::ModelClaim::Declared(claim(c)?),
        dto::ModelClaim::Raw { claim } => bind::ModelClaim::Raw(raw_claim(claim)?),
    })
}

pub fn model(m: dto::Model) -> Converted<bind::Model> {
    Ok(bind::Model {
        claims: m
            .claims
            .into_iter()
            .map(model_claim)
            .collect::<Converted<_>>()?,
        stand_ins: m
            .stand_ins
            .into_iter()
            .map(world)
            .collect::<Converted<_>>()?,
        perturbations: m
            .perturbations
            .into_iter()
            .map(world)
            .collect::<Converted<_>>()?,
        unreachable: m
            .unreachable
            .into_iter()
            .map(interface)
            .collect::<Converted<_>>()?,
    })
}

pub fn violation(v: bind::Violation) -> dto::Violation {
    dto::Violation {
        rule: v.rule,
        claim: v.claim,
        stand_in: v.stand_in,
        about: v.about,
        control: v.control,
        clause: v.clause,
        world: v.world,
        perturbation: v.perturbation,
        text: v.text,
    }
}

pub fn tier(t: dto::Tier) -> run::Tier {
    match t {
        dto::Tier::Fast => run::Tier::Fast,
        dto::Tier::Real => run::Tier::Real,
    }
}

fn outcome(o: dto::Outcome) -> run::Outcome {
    match o {
        dto::Outcome::Pass => run::Outcome::Pass,
        dto::Outcome::AssertFail => run::Outcome::AssertFail,
        dto::Outcome::Error => run::Outcome::Error,
    }
}

fn outcome_dto(o: run::Outcome) -> dto::Outcome {
    match o {
        run::Outcome::Pass => dto::Outcome::Pass,
        run::Outcome::AssertFail => dto::Outcome::AssertFail,
        run::Outcome::Error => dto::Outcome::Error,
    }
}

fn clause_row(r: dto::ClauseRow) -> bind::ClauseRow {
    bind::ClauseRow {
        claim: ClaimId::new(r.claim),
        clause: ClauseId::new(r.clause),
        world: WorldId::new(r.world),
        outcome: outcome(r.outcome),
    }
}

pub fn rows(t: dto::RunTable) -> bind::RunRows {
    bind::RunRows {
        stand_in: t.stand_in.into_iter().map(clause_row).collect(),
        unreachable: t
            .unreachable
            .into_iter()
            .map(|r| bind::UnreachableRow {
                claim: ClaimId::new(r.claim),
                about: About::new(r.about),
                outcome: outcome(r.outcome),
            })
            .collect(),
        real: t
            .real
            .into_iter()
            .map(|r| bind::RealRow {
                claim: ClaimId::new(r.claim),
                clause: ClauseId::new(r.clause),
                outcome: outcome(r.outcome),
            })
            .collect(),
        ctl: t
            .ctl
            .into_iter()
            .map(|r| bind::ControlRow {
                claim: ClaimId::new(r.claim),
                control: ClaimId::new(r.control),
                outcome: outcome(r.outcome),
            })
            .collect(),
        proc: t.proc.into_iter().map(clause_row).collect(),
    }
}

fn clause_row_dto(r: bind::ClauseRow) -> dto::ClauseRow {
    dto::ClauseRow {
        claim: r.claim.to_string(),
        clause: r.clause.to_string(),
        world: r.world.to_string(),
        outcome: outcome_dto(r.outcome),
    }
}

pub fn rows_dto(t: bind::RunRows) -> dto::RunTable {
    dto::RunTable {
        stand_in: t.stand_in.into_iter().map(clause_row_dto).collect(),
        unreachable: t
            .unreachable
            .into_iter()
            .map(|r| dto::UnreachableRow {
                claim: r.claim.to_string(),
                about: r.about.to_string(),
                outcome: outcome_dto(r.outcome),
            })
            .collect(),
        real: t
            .real
            .into_iter()
            .map(|r| dto::RealRow {
                claim: r.claim.to_string(),
                clause: r.clause.to_string(),
                outcome: outcome_dto(r.outcome),
            })
            .collect(),
        ctl: t
            .ctl
            .into_iter()
            .map(|r| dto::ControlRow {
                claim: r.claim.to_string(),
                control: r.control.to_string(),
                outcome: outcome_dto(r.outcome),
            })
            .collect(),
        proc: t.proc.into_iter().map(clause_row_dto).collect(),
    }
}

pub fn run_id(r: dto::RunId) -> run::RunId {
    match r {
        dto::RunId::Faithful { world } => run::RunId::Faithful(WorldId::new(world)),
        dto::RunId::WrongWorld { world } => run::RunId::WrongWorld(WorldId::new(world)),
        dto::RunId::Unreachable { about } => run::RunId::Unreachable(About::new(about)),
        dto::RunId::Control { control } => run::RunId::Control(ClaimId::new(control)),
        dto::RunId::Real => run::RunId::Real,
        dto::RunId::InProcess { world } => run::RunId::InProcess(WorldId::new(world)),
        dto::RunId::Perturbation { perturbation } => {
            run::RunId::Perturbation(WorldId::new(perturbation))
        }
    }
}

pub fn run_id_dto(r: &run::RunId) -> dto::RunId {
    match r {
        run::RunId::Faithful(g) => dto::RunId::Faithful {
            world: g.to_string(),
        },
        run::RunId::WrongWorld(g) => dto::RunId::WrongWorld {
            world: g.to_string(),
        },
        run::RunId::Unreachable(a) => dto::RunId::Unreachable {
            about: a.to_string(),
        },
        run::RunId::Control(k) => dto::RunId::Control {
            control: k.to_string(),
        },
        run::RunId::Real => dto::RunId::Real,
        run::RunId::InProcess(g) => dto::RunId::InProcess {
            world: g.to_string(),
        },
        run::RunId::Perturbation(g) => dto::RunId::Perturbation {
            perturbation: g.to_string(),
        },
    }
}

fn errored(e: dto::Errored) -> bind::Errored {
    match e {
        dto::Errored::Threw { message } => bind::Errored::Threw { message },
        dto::Errored::UnnamedAsserting => bind::Errored::UnnamedAsserting,
        dto::Errored::OtherClaimsClause { clause, of, run_of } => {
            bind::Errored::OtherClaimsClause { clause, of, run_of }
        }
        dto::Errored::UndeclaredClause { claim, clause } => {
            bind::Errored::UndeclaredClause { claim, clause }
        }
        dto::Errored::NestedClause { clause } => bind::Errored::NestedClause { clause },
        dto::Errored::Cause { text } => bind::Errored::Cause { text },
    }
}

fn no_row(n: dto::NoRow) -> bind::NoRow {
    match n {
        dto::NoRow::RealFailed { message } => bind::NoRow::RealFailed { message },
        dto::NoRow::FactoryFailed { message } => bind::NoRow::FactoryFailed { message },
        dto::NoRow::FactoryEnded { message } => bind::NoRow::FactoryEnded { message },
        dto::NoRow::SkippedNoValue => bind::NoRow::SkippedNoValue,
        dto::NoRow::SkippedControlFailed => bind::NoRow::SkippedControlFailed,
    }
}

pub fn no_row_dto(n: bind::NoRow) -> dto::NoRow {
    match n {
        bind::NoRow::RealFailed { message } => dto::NoRow::RealFailed { message },
        bind::NoRow::FactoryFailed { message } => dto::NoRow::FactoryFailed { message },
        bind::NoRow::FactoryEnded { message } => dto::NoRow::FactoryEnded { message },
        bind::NoRow::SkippedNoValue => dto::NoRow::SkippedNoValue,
        bind::NoRow::SkippedControlFailed => dto::NoRow::SkippedControlFailed,
    }
}

fn dispose(d: dto::Dispose) -> bind::Dispose {
    match d {
        dto::Dispose::Ok => bind::Dispose::Ok,
        dto::Dispose::Threw { message } => bind::Dispose::Threw { message },
    }
}

fn run(r: dto::Run) -> bind::Run {
    bind::Run {
        run: run_id(r.run),
        result: match r.result {
            dto::RunResult::Rows { events, errors } => bind::RunResult::Rows {
                events: events
                    .into_iter()
                    .map(|e| Event {
                        clause: ClauseId::new(e.clause),
                        site: e.site,
                        failure: match e.outcome {
                            dto::EventOutcome::Passed => None,
                            dto::EventOutcome::Failed { cause, at } => {
                                Some(AssertFailure { cause, at })
                            }
                        },
                    })
                    .collect(),
                errors: errors.into_iter().map(errored).collect(),
            },
            dto::RunResult::NoRow { reason } => bind::RunResult::NoRow {
                reason: no_row(reason),
            },
        },
        dispose: dispose(r.dispose),
        at: r.at,
        backtrace: r.backtrace,
    }
}

pub fn runs(rs: Vec<dto::Run>) -> Vec<bind::Run> {
    rs.into_iter().map(run).collect()
}

pub fn real_value(r: dto::RealValue) -> bind::RealValue {
    match r {
        dto::RealValue::Made {
            dispose: d,
            at,
            backtrace,
        } => bind::RealValue::Made {
            dispose: dispose(d),
            at,
            backtrace,
        },
        dto::RealValue::Failed {
            message,
            at,
            backtrace,
        } => bind::RealValue::Failed {
            message,
            at,
            backtrace,
        },
    }
}

fn declared_version(v: dto::DeclaredVersion) -> DeclaredVersion {
    match v {
        dto::DeclaredVersion::Any => DeclaredVersion::Any,
        dto::DeclaredVersion::Range { text } => DeclaredVersion::Range(text),
        dto::DeclaredVersion::Exact { values } => DeclaredVersion::Exact(values),
    }
}

fn observed(p: dto::Probed) -> Observed {
    match p {
        dto::Probed::NoProbe => Observed::NoProbe,
        dto::Probed::NotRun => Observed::NotRun,
        dto::Probed::Answered { answer } => Observed::Answered(answer),
        dto::Probed::Failed { message, at } => Observed::Failed { cause: message, at },
    }
}

pub fn version_input(v: dto::VersionInput) -> bind::VersionInput {
    bind::VersionInput {
        declared: declared_version(v.declared),
        probe: observed(v.probe),
    }
}

pub fn version_field(v: dto::VersionField) -> bind::VersionField {
    match v {
        dto::VersionField::Declared => bind::VersionField::Declared,
        dto::VersionField::Observed { text } => bind::VersionField::Observed { text },
    }
}

pub fn version_field_dto(v: bind::VersionField) -> dto::VersionField {
    match v {
        bind::VersionField::Declared => dto::VersionField::Declared,
        bind::VersionField::Observed { text } => dto::VersionField::Observed { text },
    }
}

pub fn judged(j: bind::Judged) -> dto::Judged {
    dto::Judged {
        green: j.green,
        failure: j.failure,
        block: j.block,
        site_notes: j.site_notes,
        fast_tier_notes: j.fast_tier_notes,
        version_note: j.version_note,
        version_field: version_field_dto(j.version_field),
    }
}

pub fn header(h: dto::Header) -> bind::Header {
    bind::Header {
        stated: match h.stated {
            dto::Stated::Statement { statement } => bind::Stated::Statement(statement),
            dto::Stated::Clauses { clauses } => {
                bind::Stated::Clauses(clauses.into_iter().map(|c| (c.name, c.text)).collect())
            }
        },
        scope: h.scope,
        version: declared_version(h.version),
        depends_on: h.depends_on.into_iter().map(dependency).collect(),
    }
}

// Declarations as the JS side found them.

fn text(t: dto::Text) -> bind::Text {
    match t {
        dto::Text::Absent => bind::Text::Absent,
        dto::Text::Given { text } => bind::Text::Given { text },
        dto::Text::Other { found } => bind::Text::Other { found },
    }
}

fn millis(m: dto::Millis) -> bind::Millis {
    match m {
        dto::Millis::Absent => bind::Millis::Absent,
        dto::Millis::Given { ms, text } => bind::Millis::Given { ms, text },
        dto::Millis::Other { found } => bind::Millis::Other { found },
    }
}

fn callable(c: dto::Callable) -> bind::Callable {
    match c {
        dto::Callable::Absent => bind::Callable::Absent,
        dto::Callable::Function => bind::Callable::Function,
        dto::Callable::Other { found } => bind::Callable::Other { found },
    }
}

fn options(o: dto::Options) -> bind::Options {
    match o {
        dto::Options::Absent => bind::Options::Absent,
        dto::Options::Given { keys } => bind::Options::Given { keys },
        dto::Options::Other { found } => bind::Options::Other { found },
    }
}

fn reference(r: dto::Ref) -> bind::Ref {
    bind::Ref {
        kind: match r.kind {
            dto::DeclKind::Subject => bind::DeclKind::Subject,
            dto::DeclKind::StandIn => bind::DeclKind::StandIn,
            dto::DeclKind::Perturbation => bind::DeclKind::Perturbation,
            dto::DeclKind::Claim => bind::DeclKind::Claim,
            dto::DeclKind::Assumption => bind::DeclKind::Assumption,
            dto::DeclKind::Source => bind::DeclKind::Source,
            dto::DeclKind::Other => bind::DeclKind::Other,
        },
        label: r.label,
    }
}

fn references(rs: Vec<dto::Ref>) -> Vec<bind::Ref> {
    rs.into_iter().map(reference).collect()
}

fn refs(r: dto::Refs) -> bind::Refs {
    match r {
        dto::Refs::Absent => bind::Refs::Absent,
        dto::Refs::Given { refs } => bind::Refs::Given {
            refs: references(refs),
        },
        dto::Refs::Other { found } => bind::Refs::Other { found },
    }
}

fn version_value(v: dto::VersionValue) -> bind::VersionValue {
    match v {
        dto::VersionValue::Absent => bind::VersionValue::Absent,
        dto::VersionValue::Any => bind::VersionValue::Any,
        dto::VersionValue::Range { text } => bind::VersionValue::Range { text },
        dto::VersionValue::Exact { values } => bind::VersionValue::Exact { values },
        dto::VersionValue::Other { found } => bind::VersionValue::Other { found },
    }
}

pub fn subject(d: dto::SubjectDeclaration) -> bind::SubjectDeclaration {
    bind::SubjectDeclaration {
        options: options(d.options),
        about: text(d.about),
        real: callable(d.real),
        unreachable: callable(d.unreachable),
        version_probe: callable(d.version_probe),
    }
}

pub fn stand_in(d: dto::StandInDeclaration) -> bind::StandInDeclaration {
    bind::StandInDeclaration {
        subject: reference(d.subject),
        name: text(d.name),
        factory: callable(d.factory),
        options: options(d.options),
        depends_on: refs(d.depends_on),
    }
}

pub fn perturbation(d: dto::PerturbationDeclaration) -> bind::PerturbationDeclaration {
    bind::PerturbationDeclaration {
        subject: reference(d.subject),
        name: text(d.name),
        factory: callable(d.factory),
        options: options(d.options),
    }
}

pub fn assumption(d: dto::AssumptionDeclaration) -> bind::AssumptionDeclaration {
    bind::AssumptionDeclaration {
        name: text(d.name),
        options: options(d.options),
        about: text(d.about),
        statement: text(d.statement),
        context: text(d.context),
    }
}

pub fn claim_declaration(d: dto::ClaimDeclaration) -> bind::ClaimDeclaration {
    bind::ClaimDeclaration {
        subject: reference(d.subject),
        name: text(d.name),
        options: options(d.options),
        statement: text(d.statement),
        clauses: match d.clauses {
            dto::ClausesValue::Absent => bind::ClausesValue::Absent,
            dto::ClausesValue::Given { clauses } => bind::ClausesValue::Given {
                clauses: clauses
                    .into_iter()
                    .map(|c| bind::ClauseText {
                        name: c.name,
                        text: text(c.text),
                    })
                    .collect(),
            },
            dto::ClausesValue::Other { found } => bind::ClausesValue::Other { found },
        },
        needs: match d.needs {
            dto::NeedsValue::Absent => bind::NeedsValue::Absent,
            dto::NeedsValue::Given { entries } => bind::NeedsValue::Given {
                entries: entries
                    .into_iter()
                    .map(|e| bind::NeedsEntry {
                        clause: e.clause,
                        needs: e.needs,
                    })
                    .collect(),
            },
            dto::NeedsValue::Other { found } => bind::NeedsValue::Other { found },
        },
        scope: text(d.scope),
        version: version_value(d.version),
        depends_on: refs(d.depends_on),
        control: match d.control {
            dto::ControlValue::Absent => bind::ControlValue::Absent,
            dto::ControlValue::None => bind::ControlValue::None,
            dto::ControlValue::Given { control } => bind::ControlValue::Given {
                control: reference(control),
            },
        },
        faithful: refs(d.faithful),
        fails_if: match d.fails_if {
            dto::FailsIfValue::Absent => bind::FailsIfValue::Absent,
            dto::FailsIfValue::Flat { refs } => bind::FailsIfValue::Flat {
                refs: references(refs),
            },
            dto::FailsIfValue::Keyed { entries } => bind::FailsIfValue::Keyed {
                entries: entries
                    .into_iter()
                    .map(|e| bind::FailsIfEntry {
                        clause: e.clause,
                        refs: references(e.refs),
                    })
                    .collect(),
            },
            dto::FailsIfValue::Other { found } => bind::FailsIfValue::Other { found },
        },
        timeout: millis(d.timeout),
        body: callable(d.body),
    }
}

pub fn source_declaration(d: dto::SourceDeclaration) -> bind::SourceDeclaration {
    bind::SourceDeclaration {
        name: text(d.name),
        options: options(d.options),
        about: text(d.about),
        statement: text(d.statement),
        scope: text(d.scope),
        version: version_value(d.version),
        depends_on: refs(d.depends_on),
        sources: match d.sources {
            dto::SourcesValue::Absent => bind::SourcesValue::Absent,
            dto::SourcesValue::Given { sources } => bind::SourcesValue::Given {
                sources: sources
                    .into_iter()
                    .map(|s| match s {
                        dto::SourceValue::Given { keys, url, quote } => bind::SourceValue::Given {
                            keys,
                            url: text(url),
                            quote: text(quote),
                        },
                        dto::SourceValue::Other { found } => bind::SourceValue::Other { found },
                    })
                    .collect(),
            },
            dto::SourcesValue::Other { found } => bind::SourcesValue::Other { found },
        },
        timeout: millis(d.timeout),
    }
}
