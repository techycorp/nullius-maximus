//! The report: every text a red claim's panic, its block of runs and its
//! notes are made of, from plain data, worded through a [`Vocabulary`]
//! (Rust's the default, so Rust's output is the wrapper's from before).
//!
//! - The header: a statement with its scope, version and dependencies.
//! - The causes both wrappers detect, by kind: why a run errored
//!   ([`Errored`]) and why a run left no row ([`NoRow`]).
//! - A run's record as reports read it ([`Ran`]): its outcome in words,
//!   each clause's cause.
//! - The block of runs, the reasons ([`Red`], [`Failure`]), one reason per
//!   run that didn't happen, the fast tier's note, and the site note
//!   (Decision 41).
//!
//! A run's place (`at`) and backtrace lines are the wrapper's, passed
//! through unchanged: which panic or throw a run reports, and how its
//! frames are trimmed, is per-language.

use std::fmt;

use crate::declare::Vocabulary;
use crate::events::RunRecord;
use crate::model::{Claim, ClaimId, ClauseId, WorldId};
use crate::quote::SourceError;
use crate::record::ClauseState;
use crate::run::{Outcome, Reason, RunId, RunTable, Tier, verdict};
use crate::validate::ValidationError;
use crate::version::{DeclaredVersion, VersionCheck};

/// The one clause of a claim declared with `statement` (writer's call 9).
/// The core leaves a one-clause claim's clause out of its reasons.
pub fn implicit_clause() -> ClauseId {
    ClauseId::from("statement")
}

/// An assumption a claim or a stand-in depends on: its ID and statement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dependency {
    pub id: String,
    pub statement: String,
}

/// The statement of a claim declared with clauses: `K: text`, one line per
/// clause, in declaration order.
pub fn clauses_statement(clauses: &[(&str, &str)]) -> String {
    clauses
        .iter()
        .map(|(k, text)| format!("{k}: {text}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A statement, then, indented under it, its scope, its version and each
/// assumption it depends on ("depends on", never evidence).
pub fn header(statement: &str, scope: &str, version: &str, depends_on: &[Dependency]) -> String {
    let mut out = statement.to_owned();
    push_field(&mut out, "scope: ", scope);
    push_field(&mut out, "version: ", version);
    push_dependencies(&mut out, "  ", depends_on);
    out
}

/// `label` and `value` on a line of their own, indented under a statement;
/// the value's further lines indented under its first.
fn push_field(out: &mut String, label: &str, value: &str) {
    let mut lines = value.lines();
    out.push_str(&format!("\n  {label}{}", lines.next().unwrap_or("")));
    for line in lines {
        out.push_str(&format!("\n  {}{line}", " ".repeat(label.len())));
    }
}

/// One line per assumption, after `indent`: "depends on", never evidence.
fn push_dependencies(out: &mut String, indent: &str, depends_on: &[Dependency]) {
    for a in depends_on {
        out.push_str(&format!(
            "\n{indent}depends on assumption {}: {}",
            a.id, a.statement
        ));
    }
}

/// `text`'s lines, each on its own line after `indent`.
fn push_lines(out: &mut String, indent: &str, text: &str) {
    for line in text.lines() {
        out.push_str(&format!("\n{indent}{line}"));
    }
}

/// A red claim's text, the test's failure message: its header, then the
/// failure (a [`Failure`], or a binding's text of one). A source claim's
/// too, with its own header.
pub fn red_text(header: &str, failure: &impl fmt::Display) -> String {
    format!("{header}\n{failure}")
}

/// Strict mode's refusal (S1 c, Decision 44): a stub registered through
/// `library`, a hooked mocking library, at `site` (`file:line`), outside a
/// stand-in's factory; and the way out, in `v`'s declarations. Shared by
/// every binding's hook.
pub fn strict_refusal(library: &str, site: &str, v: &Vocabulary) -> String {
    let own_code = v
        .own_code_stand_in
        .map(|o| format!(", or an own-code stand-in's (`{o}`) for our own code"))
        .unwrap_or_default();
    format!(
        "nmax: strict mode refused a {library} stub registered at {site}, outside a stand-in's \
         factory: install it in a stand-in's factory (`{}`){own_code}",
        v.stand_in
    )
}

/// The line announcing a run before it starts.
pub fn announce(claim: &str, run: &RunId) -> String {
    format!("nmax: {claim}: {run}")
}

/// A red run, what caused it and where it ended, when known.
#[derive(Debug, PartialEq, Eq)]
pub struct Red {
    pub reason: Reason,
    /// What the run gave, in the report's words, where they differ from the
    /// reason's `got`: the run didn't error, but left the judged clause (for
    /// a whole run, a clause) not reached, which writer's call 1 projects to
    /// an error. `not reached` for a clause; for a whole run (`clause:
    /// None`), the run line's words, e.g. `an assertion failure, a clause not
    /// reached`. `None`: the reason's own words.
    pub got_shown: Option<String>,
    pub cause: Option<String>,
    /// Where the run ended, as the wrapper places it (Rust:
    /// `file:line:column` of the panic that ended the run), for a run that
    /// didn't pass; absent when unknown.
    pub at: Option<String>,
}

/// Why a claim's test failed.
#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    /// The claim's neighbourhood breaks a rule; nothing ran.
    Invalid(Vec<ValidationError>),
    /// A source claim's sources break a rule; nothing was fetched.
    Source(Vec<SourceError>),
    /// The evidence doesn't hold.
    Red(Vec<Red>),
    /// A real-tier failure of a claim whose subject has a version probe
    /// (Decision 43): the check, red or not, and the evidence's reds,
    /// possibly none (only the check red). The header's version field
    /// states what the probe came to ([`version_field`]).
    Checked {
        check: Box<VersionCheck>,
        reds: Vec<Red>,
    },
}

impl Failure {
    /// The version check the failure carries, when the subject has a probe.
    pub fn version_check(&self) -> Option<&VersionCheck> {
        match self {
            Self::Checked { check, .. } => Some(check),
            Self::Invalid(_) | Self::Source(_) | Self::Red(_) => None,
        }
    }
}

/// The header's version field for a claim declaring `declared` whose test
/// failed with `failure`: annotated with what the version probe came to
/// when the failure carries a check, else the declared version as written.
pub fn version_field(declared: &DeclaredVersion, failure: &Failure) -> String {
    failure
        .version_check()
        .map_or_else(|| declared.to_string(), |c| c.header_version())
}

/// The evidence's reds in words, after "the claim's evidence doesn't hold:".
fn write_reds(f: &mut fmt::Formatter<'_>, reds: &[Red]) -> fmt::Result {
    f.write_str("the claim's evidence doesn't hold:")?;
    for r in reds {
        write!(f, "\n  {}", reason_text(r))?;
        match &r.cause {
            Some(c) if c.contains('\n') => {
                if let Some(at) = &r.at {
                    write!(f, " at {at}")?;
                }
                f.write_str(":")?;
                for line in c.lines() {
                    write!(f, "\n    {line}")?;
                }
            }
            Some(c) => {
                write!(f, " ({c})")?;
                if let Some(at) = &r.at {
                    write!(f, " at {at}")?;
                }
            }
            None => {
                if let Some(at) = &r.at {
                    write!(f, " at {at}")?;
                }
            }
        }
    }
    Ok(())
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(errs) => {
                f.write_str("the claim's declarations break a rule:")?;
                for e in errs {
                    write!(f, "\n  {}", rule_text(e))?;
                }
                Ok(())
            }
            Self::Source(errs) => {
                f.write_str("the claim's sources break a rule:")?;
                for e in errs {
                    write!(f, "\n  {e}")?;
                }
                Ok(())
            }
            Self::Red(reds) => write_reds(f, reds),
            Self::Checked { check, reds } => {
                let reason = check.reason();
                if let Some(reason) = &reason {
                    f.write_str("the version check failed:")?;
                    for line in reason.lines() {
                        write!(f, "\n  {line}")?;
                    }
                }
                match (reason.is_some(), reds.is_empty()) {
                    (_, true) => Ok(()),
                    (true, false) => {
                        f.write_str("\n")?;
                        write_reds(f, reds)
                    }
                    (false, false) => write_reds(f, reds),
                }
            }
        }
    }
}

/// A red's reason in words; an `Error` that is a clause not reached says
/// what the run gave in the report's words ([`Red::got_shown`]).
fn reason_text(r: &Red) -> String {
    let text = r.reason.to_string();
    let error = format!("got {}", Outcome::Error);
    match (text.strip_suffix(&error), &r.got_shown) {
        (Some(head), Some(shown)) => format!("{head}got {shown}"),
        _ => text,
    }
}

/// A broken rule in words. For a claim declared with `statement`, rule 14
/// leaves out the implicit clause, and names `fails_if`, where its stand-ins
/// and perturbations both go.
fn rule_text(e: &ValidationError) -> String {
    match e {
        ValidationError::ClauseNoWrongWorld { claim, clause } if *clause == implicit_clause() => {
            format!(
                "{}: claim {claim} lists no wrong world in fails_if",
                e.rule()
            )
        }
        _ => e.to_string(),
    }
}

/// Why a run errored, for the causes every wrapper detects. The message
/// is the wrapper's text of what ended the run (Rust: a panic's payload).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Errored<'a> {
    /// The body ended abnormally outside any assertion.
    Ended(&'a str),
    /// An unnamed assertion in a claim with clauses.
    UnnamedAsserting,
    /// Clause `clause` of claim `of` asserted in a run of claim `run_of`.
    OtherClaimsClause {
        clause: &'a str,
        of: &'a str,
        run_of: &'a str,
    },
    /// Claim `claim` declares no clause `clause`.
    UndeclaredClause { claim: &'a str, clause: &'a str },
    /// Clause `clause` asserted inside another clause's assertion.
    NestedClause { clause: &'a str },
}

impl Errored<'_> {
    /// The cause, in `v`'s words.
    pub fn cause(&self, v: &Vocabulary) -> String {
        match *self {
            Self::Ended(m) => format!("{}: {m}", v.ended),
            Self::UnnamedAsserting => format!(
                "an unnamed {} in a claim with clauses: name its clause with {}",
                v.asserting, v.clause
            ),
            Self::OtherClaimsClause { clause, of, run_of } => format!(
                "{}({clause}) of claim {of} ran in a run of claim {run_of}",
                v.clause
            ),
            Self::UndeclaredClause { claim, clause } => {
                format!("claim {claim} declares no clause {clause}")
            }
            Self::NestedClause { clause } => format!(
                "{}({clause}) inside another {}: each assertion is one clause's",
                v.clause, v.clause
            ),
        }
    }
}

/// Why a run left no row (red): it didn't happen, or its value's end
/// spoiled it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoRow<'a> {
    /// The factory ended abnormally.
    FactoryEnded(&'a str),
    /// A perturbation's factory returned an error.
    FactoryFailed(&'a str),
    /// `real()` returned an error.
    RealFailed(&'a str),
    /// A perturbation or in-process run, skipped: `real()` made no value.
    SkippedNoValue,
    /// The real run, skipped: the control failed.
    SkippedControlFailed,
    /// The value's end ended abnormally, after the run's `earlier` cause
    /// ([`earlier_cause`]), if it had one.
    Ended {
        earlier: Option<&'a str>,
        message: &'a str,
    },
}

impl NoRow<'_> {
    /// The cause, in `v`'s words.
    pub fn cause(&self, v: &Vocabulary) -> String {
        match *self {
            Self::FactoryEnded(m) => format!("factory {}: {m}", v.ended),
            Self::FactoryFailed(e) => format!("factory failed: {e}"),
            Self::RealFailed(e) => format!("real() failed: {e}"),
            Self::SkippedNoValue => "skipped: real() made no value".to_owned(),
            Self::SkippedControlFailed => "skipped: the control failed".to_owned(),
            Self::Ended { earlier, message } => {
                let before = earlier.map_or_else(String::new, |c| format!("{c}; then "));
                format!("{before}{} {}: {message}", v.value_end, v.ended)
            }
        }
    }
}

/// One finished run of a claim's body: its clauses, whether they are named
/// (`false`: the implicit clause), and what it recorded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ran<S> {
    pub clauses: Vec<ClauseId>,
    pub named: bool,
    pub run: RunRecord<S>,
}

impl<S> Ran<S> {
    /// Each declared clause's outcome (`project`).
    pub fn outcomes(&self) -> Vec<(ClauseId, Outcome)> {
        self.run.record().outcomes(&self.clauses)
    }

    /// The whole run's outcome (`whole`).
    pub fn whole(&self) -> Outcome {
        crate::run::whole(
            &self
                .outcomes()
                .into_iter()
                .map(|(_, o)| o)
                .collect::<Vec<_>>(),
        )
    }

    /// The whole run's outcome as reports say it: [`Self::whole`], except
    /// that a run that didn't error but left a clause not reached says so
    /// rather than "an error" (writer's call 1 projects a clause not reached
    /// to an error; the model is unchanged).
    pub fn shown(&self) -> String {
        if self.run.record().errored {
            return Outcome::Error.to_string();
        }
        let states: Vec<_> = self
            .clauses
            .iter()
            .map(|k| self.run.record().state(k))
            .collect();
        let failed = states.contains(&ClauseState::Failed);
        match (failed, states.contains(&ClauseState::NotReached)) {
            (_, false) => self.whole().to_string(),
            (false, true) if self.clauses.len() == 1 => "not reached".to_owned(),
            (false, true) => "a clause not reached".to_owned(),
            (true, true) => "an assertion failure, a clause not reached".to_owned(),
        }
    }

    /// Whether the run didn't error and left clause `k` (with `None`, any
    /// clause) not reached.
    pub fn not_reached(&self, k: Option<&ClauseId>) -> bool {
        let record = self.run.record();
        !record.errored
            && match k {
                Some(k) => record.state(k) == ClauseState::NotReached,
                None => self
                    .clauses
                    .iter()
                    .any(|k| record.state(k) == ClauseState::NotReached),
            }
    }

    /// The run's error causes, joined, if it errored.
    pub fn error_cause(&self) -> Option<String> {
        self.run
            .record()
            .errored
            .then(|| self.run.errors().join("; "))
    }

    /// Why clause `k` came to what it did, and where: its first failure;
    /// for the implicit clause not reached, the hint; `None` for a pass and
    /// for a named clause not reached (its state says it).
    pub fn clause_cause(&self, k: &ClauseId, v: &Vocabulary) -> Option<(String, Option<String>)> {
        match self.run.record().state(k) {
            ClauseState::Passed => None,
            ClauseState::Failed => self
                .run
                .failures()
                .get(k)
                .map(|f| (f.cause.clone(), f.at.clone())),
            ClauseState::NotReached => (!self.named).then(|| {
                (
                    format!(
                        "the test ended without running its assertion, {}",
                        v.asserting
                    ),
                    None,
                )
            }),
        }
    }

    /// Why the run, or with `Some(k)` its clause `k`, didn't pass, and
    /// where: the run's error (placed at `error_at`); else the clause's own
    /// cause; for the whole run of a claim with several clauses, the first
    /// clause that didn't pass, named.
    pub fn cause(
        &self,
        clause: Option<&ClauseId>,
        error_at: Option<&String>,
        v: &Vocabulary,
    ) -> (Option<String>, Option<String>) {
        if let Some(e) = self.error_cause() {
            return (Some(e), error_at.cloned());
        }
        let one = match clause {
            Some(k) => Some(k),
            None if self.clauses.len() == 1 => self.clauses.first(),
            None => None,
        };
        if let Some(k) = one {
            return self
                .clause_cause(k, v)
                .map_or((None, None), |(c, at)| (Some(c), at));
        }
        self.clauses
            .iter()
            .find_map(|k| match self.run.record().state(k) {
                ClauseState::Passed => None,
                ClauseState::NotReached => Some((Some(format!("clause {k}: not reached")), None)),
                ClauseState::Failed => self
                    .clause_cause(k, v)
                    .map(|(c, at)| (Some(format!("clause {k}: {c}")), at)),
            })
            .unwrap_or((None, None))
    }
}

/// The cause a run had before its value's end spoiled it: its whole run's
/// cause, or the cause it left no row with.
pub fn earlier_cause<S>(result: &Result<Ran<S>, String>, v: &Vocabulary) -> Option<String> {
    match result {
        Ok(r) => r.cause(None, None, v).0,
        Err(c) => Some(c.clone()),
    }
}

/// One run as the report reads it: a record, or no row with its cause;
/// where it last ended abnormally and the backtrace there, as the wrapper
/// gives them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Done<S> {
    pub run: RunId,
    pub result: Result<Ran<S>, String>,
    pub at: Option<String>,
    pub backtrace: Option<String>,
}

/// The claim's runs in one block, printed once they have all run: each
/// run's outcome, its stand-in's dependencies, and for a run that didn't
/// pass, its cause and where it ended; for an error or a run that didn't
/// happen that made the claim red (`red`), the backtrace too, when one was
/// given. A claim with several clauses shows, under every run that ran,
/// each clause's state. `depends_on` lists each stand-in's dependencies.
pub fn block<S>(
    claim: &ClaimId,
    done: &[Done<S>],
    depends_on: &[(WorldId, Vec<Dependency>)],
    red: &[RunId],
    v: &Vocabulary,
) -> String {
    let mut out = format!("nmax: {claim}: runs");
    for d in done {
        out.push_str(&format!("\n  {}: ", d.run));
        let deps: &[Dependency] = match &d.run {
            RunId::Faithful(g) | RunId::WrongWorld(g) | RunId::InProcess(g) => depends_on
                .iter()
                .find(|(f, _)| f == g)
                .map_or(&[], |(_, ds)| ds.as_slice()),
            _ => &[],
        };
        let (cause, at, errored) = match &d.result {
            Ok(r) if r.whole() == Outcome::Pass => {
                out.push_str(&Outcome::Pass.to_string());
                push_dependencies(&mut out, "    ", deps);
                push_clauses(&mut out, r);
                continue;
            }
            Ok(r) => {
                out.push_str(&r.shown());
                let (cause, at) = if r.clauses.len() == 1 {
                    r.cause(None, d.at.as_ref(), v)
                } else {
                    (
                        r.error_cause(),
                        d.at.clone().filter(|_| r.run.record().errored),
                    )
                };
                (cause, at, r.run.record().errored)
            }
            Err(c) => {
                out.push_str("didn't run");
                (Some(c.clone()), d.at.clone(), true)
            }
        };
        if let Some(at) = &at {
            out.push_str(&format!(" at {at}"));
        }
        push_dependencies(&mut out, "    ", deps);
        if let Some(c) = cause {
            push_lines(&mut out, "    ", &c);
        }
        if let Some(b) = d
            .backtrace
            .as_ref()
            .filter(|_| errored && red.contains(&d.run))
        {
            push_lines(&mut out, "      ", b);
        }
        if let Ok(r) = &d.result {
            push_clauses(&mut out, r);
        }
    }
    out
}

/// For a run of a claim with several clauses, each clause's state on a line
/// of its own: passed, failed (its first failure's cause and place), or not
/// reached.
fn push_clauses<S>(out: &mut String, r: &Ran<S>) {
    if r.clauses.len() < 2 {
        return;
    }
    for k in &r.clauses {
        out.push_str(&format!("\n    clause {k}: "));
        match (r.run.record().state(k), r.run.failures().get(k)) {
            (ClauseState::Passed, _) => out.push_str("passed"),
            (ClauseState::Failed, Some(f)) => {
                out.push_str("failed");
                if let Some(at) = &f.at {
                    out.push_str(&format!(" at {at}"));
                }
                push_lines(out, "      ", &f.cause);
            }
            (ClauseState::Failed, None) => out.push_str("failed"),
            (ClauseState::NotReached, _) => out.push_str("not reached"),
        }
    }
}

/// The cause shown for a red in-process run that passed (Decision 33).
const IN_PROCESS_PASSED: &str = "the test passed against a wrong-world stand-in in the claim's \
    process: if its fast-tier wrong-world run fails, its outcome depends on something other \
    than the injected value (a setting, a file, state in this process)";

/// Why `reason`'s row came to what it did, and where, from its run.
pub fn red_of<S>(reason: Reason, done: &[Done<S>], v: &Vocabulary) -> Red {
    let clause = match &reason {
        Reason::Run { clause, .. } => clause.clone(),
        Reason::Isolation { clause, .. } => Some(clause.clone()),
    };
    let passed_in_process = matches!(
        &reason,
        Reason::Run {
            run: RunId::InProcess(_),
            got: Some(Outcome::Pass),
            ..
        }
    );
    let (cause, at, got_shown) = match done.iter().find(|d| d.run == *reason.run()) {
        None => (None, None, None),
        Some(Done {
            result: Err(c), at, ..
        }) => (Some(c.clone()), at.clone(), None),
        Some(Done {
            result: Ok(ran),
            at,
            ..
        }) => {
            let (cause, at) = ran.cause(clause.as_ref(), at.as_ref(), v);
            let shown = (reason.got() == Some(Outcome::Error) && ran.not_reached(clause.as_ref()))
                .then(|| match &clause {
                    Some(_) => "not reached".to_owned(),
                    None => ran.shown(),
                });
            (cause, at, shown)
        }
    };
    Red {
        got_shown,
        cause: if passed_in_process {
            Some(IN_PROCESS_PASSED.to_owned())
        } else {
            cause.filter(|c| !c.is_empty())
        },
        at,
        reason,
    }
}

/// `reasons`, with a run that didn't happen (`real()` failed, a factory
/// failed, a run skipped) given one reason, its whole run's, in place of one
/// per clause: none of its clauses has anything else to say.
pub fn one_per_missing_run(reasons: Vec<Reason>) -> Vec<Reason> {
    let mut seen: Vec<RunId> = Vec::new();
    reasons
        .into_iter()
        .filter_map(|r| {
            if r.got().is_some() {
                return Some(r);
            }
            let run = r.run().clone();
            if seen.contains(&run) {
                return None;
            }
            seen.push(run.clone());
            Some(Reason::Run {
                run,
                clause: None,
                got: None,
            })
        })
        .collect()
}

/// The fast tier's notes: one per clause whose only wrong worlds are
/// perturbations, which the fast tier doesn't run (writer's call 6); it
/// names the clause only in a claim with more than one.
pub fn fast_tier_notes(claim: &Claim) -> Vec<String> {
    claim
        .clauses
        .iter()
        .filter(|k| {
            !claim.fails_if().iter().any(|(j, _)| j == *k)
                && claim.perturbs().iter().any(|(j, _)| j == *k)
        })
        .map(|k| {
            if claim.clauses.len() == 1 {
                format!("nmax: {}: wrong world only in the real tier", claim.id)
            } else {
                format!(
                    "nmax: {}: clause {k}: wrong world only in the real tier",
                    claim.id
                )
            }
        })
        .collect()
}

/// The assertion sites a tier reached but no wrong world of it failed
/// (Decision 41, report-only): for each clause with a wrong-world run in
/// `done` that happened (a wrong-world stand-in, a perturbation, an in-process
/// stand-in), each site the clause reached in the faithful and real runs that
/// passed at which none of the clause's wrong-world runs failed it, in
/// clause order, then first reached first.
pub fn uncovered_sites<S: PartialEq + Clone>(
    claim: &Claim,
    done: &[Done<S>],
) -> Vec<(ClauseId, S)> {
    let filed = |worlds: &[(ClauseId, WorldId)], g: &WorldId| {
        worlds.iter().find(|(_, w)| w == g).map(|(k, _)| k.clone())
    };
    let world_of = |run: &RunId| match run {
        RunId::WrongWorld(g) | RunId::InProcess(g) => filed(claim.fails_if(), g),
        RunId::Perturbation(g) => filed(claim.perturbs(), g),
        _ => None,
    };
    let mut out: Vec<(ClauseId, S)> = Vec::new();
    for k in &claim.clauses {
        let worlds: Vec<&Ran<S>> = done
            .iter()
            .filter(|d| world_of(&d.run).as_ref() == Some(k))
            .filter_map(|d| d.result.as_ref().ok())
            .collect();
        if worlds.is_empty() {
            continue;
        }
        let failed: Vec<&S> = worlds
            .iter()
            .flat_map(|ran| ran.run.sites())
            .filter(|r| r.clause == *k && r.failed)
            .map(|r| &r.site)
            .collect();
        for d in done {
            let Ok(ran) = &d.result else { continue };
            if !matches!(d.run, RunId::Faithful(_) | RunId::Real) || ran.whole() != Outcome::Pass {
                continue;
            }
            for r in ran.run.sites().iter().filter(|r| r.clause == *k) {
                let seen = out.iter().any(|(j, s)| j == k && *s == r.site);
                if !seen && !failed.contains(&&r.site) {
                    out.push((k.clone(), r.site.clone()));
                }
            }
        }
    }
    out
}

/// The note for such a site, which names its clause only in a claim with
/// more than one clause.
pub fn site_note(claim: &Claim, k: &ClauseId, site: &impl fmt::Display) -> String {
    let what = format!("the assertion at {site} failed in no wrong world of this tier");
    if claim.clauses.len() == 1 {
        format!("nmax: {}: {what}", claim.id)
    } else {
        format!("nmax: {}: clause {k}: {what}", claim.id)
    }
}

/// A claim's judged runs: the block of runs, the site notes, and green or
/// the reds.
#[derive(Debug, PartialEq, Eq)]
pub struct Judged {
    pub block: String,
    pub site_notes: Vec<String>,
    pub verdict: Result<(), Vec<Red>>,
}

/// The run table claim `claim`'s runs record: each run that left a row,
/// per clause, or for an unreachable or control run as one whole run (a
/// control run records the control's clauses).
pub fn table_of<S>(claim: &ClaimId, done: &[Done<S>]) -> RunTable {
    let mut table = RunTable::default();
    for d in done {
        if let Ok(ran) = &d.result {
            table.record(claim, &d.run, &ran.outcomes());
        }
    }
    table
}

/// Judges `claim`'s runs in `tier`: records each run that left a row,
/// takes the verdict, and gives the block of runs, the site notes, and the
/// reds, one per run that didn't happen.
pub fn judge<S: PartialEq + Clone + fmt::Display>(
    claim: &Claim,
    tier: Tier,
    done: &[Done<S>],
    depends_on: &[(WorldId, Vec<Dependency>)],
    v: &Vocabulary,
) -> Judged {
    let judged = verdict(&table_of(&claim.id, done), claim, tier);
    let red: Vec<RunId> = match &judged {
        Ok(()) => Vec::new(),
        Err(reasons) => reasons.iter().map(|r| r.run().clone()).collect(),
    };
    Judged {
        block: block(&claim.id, done, depends_on, &red, v),
        site_notes: uncovered_sites(claim, done)
            .iter()
            .map(|(k, site)| site_note(claim, k, site))
            .collect(),
        verdict: judged.map_err(|reasons| {
            one_per_missing_run(reasons)
                .into_iter()
                .map(|reason| red_of(reason, done, v))
                .collect()
        }),
    }
}

#[cfg(test)]
mod tests;
