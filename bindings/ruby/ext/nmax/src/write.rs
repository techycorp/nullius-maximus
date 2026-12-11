//! `nmax_core::bind`'s results as Ruby's plain data, the shapes `read`
//! reads: Hashes with Symbol keys, tagged unions with a Symbol `:kind`,
//! string enums as Symbols, `nil` for an absent value. Each value is put in
//! its parent as soon as it is made, so none is held only by Rust.

use magnus::{Error, IntoValue, RArray, RHash, Ruby, Value};
use nmax_core::bind;
use nmax_core::run::{Outcome, RunId};

type Written = Result<Value, Error>;

/// A Hash being written, a key at a time.
struct Out<'r> {
    ruby: &'r Ruby,
    hash: RHash,
}

impl<'r> Out<'r> {
    fn new(ruby: &'r Ruby) -> Self {
        Self {
            ruby,
            hash: ruby.hash_new(),
        }
    }

    /// A tagged union's Hash, its `:kind` set.
    fn tagged(ruby: &'r Ruby, kind: &str) -> Result<Self, Error> {
        Self::new(ruby).set("kind", ruby.sym_new(kind))
    }

    fn set<T: IntoValue>(self, key: &str, value: T) -> Result<Self, Error> {
        self.hash.aset(self.ruby.sym_new(key), value)?;
        Ok(self)
    }

    fn done(self) -> Written {
        Ok(self.hash.as_value())
    }
}

use magnus::prelude::*;

/// An Array of `items`, each written by `write` and pushed as it is made.
fn array<T>(ruby: &Ruby, items: Vec<T>, write: impl Fn(&Ruby, T) -> Written) -> Written {
    let out = ruby.ary_new_capa(items.len());
    for item in items {
        out.push(write(ruby, item)?)?;
    }
    Ok(out.as_value())
}

fn strings(ruby: &Ruby, items: Vec<String>) -> Written {
    let out: RArray = ruby.ary_new_capa(items.len());
    for s in items {
        out.push(s)?;
    }
    Ok(out.as_value())
}

pub fn version(ruby: &Ruby, version: &str, commit: &str) -> Written {
    Out::new(ruby)
        .set("version", version)?
        .set("commit", commit)?
        .done()
}

fn violation(ruby: &Ruby, v: bind::Violation) -> Written {
    Out::new(ruby)
        .set("rule", v.rule)?
        .set("claim", v.claim)?
        .set("stand_in", v.stand_in)?
        .set("about", v.about)?
        .set("control", v.control)?
        .set("clause", v.clause)?
        .set("world", v.world)?
        .set("perturbation", v.perturbation)?
        .set("text", v.text)?
        .done()
}

pub fn violations(ruby: &Ruby, vs: Vec<bind::Violation>) -> Written {
    array(ruby, vs, violation)
}

pub fn validated(ruby: &Ruby, v: bind::Validated) -> Written {
    Out::new(ruby)
        .set("violations", violations(ruby, v.violations)?)?
        .set("failure", v.failure)?
        .done()
}

pub fn run_id(ruby: &Ruby, r: &RunId) -> Written {
    let (kind, field) = match r {
        RunId::Faithful(g) => ("faithful", Some(("world", g.to_string()))),
        RunId::WrongWorld(g) => ("wrong_world", Some(("world", g.to_string()))),
        RunId::Unreachable(a) => ("unreachable", Some(("about", a.to_string()))),
        RunId::Control(k) => ("control", Some(("control", k.to_string()))),
        RunId::Real => ("real", None),
        RunId::InProcess(g) => ("in_process", Some(("world", g.to_string()))),
        RunId::Perturbation(g) => ("perturbation", Some(("perturbation", g.to_string()))),
    };
    let out = Out::tagged(ruby, kind)?;
    match field {
        Some((key, value)) => out.set(key, value)?.done(),
        None => out.done(),
    }
}

pub fn planned(ruby: &Ruby, runs: Vec<bind::PlannedRun>) -> Written {
    array(ruby, runs, |ruby, p| {
        Out::new(ruby)
            .set("run", run_id(ruby, &p.run)?)?
            .set("name", p.name)?
            .done()
    })
}

fn version_field(ruby: &Ruby, v: bind::VersionField) -> Written {
    match v {
        bind::VersionField::Declared => Out::tagged(ruby, "declared")?.done(),
        bind::VersionField::Observed { text } => {
            Out::tagged(ruby, "observed")?.set("text", text)?.done()
        }
    }
}

pub fn judged(ruby: &Ruby, j: bind::Judged) -> Written {
    Out::new(ruby)
        .set("green", j.green)?
        .set("failure", j.failure)?
        .set("block", j.block)?
        .set("site_notes", strings(ruby, j.site_notes)?)?
        .set("fast_tier_notes", strings(ruby, j.fast_tier_notes)?)?
        .set("version_note", j.version_note)?
        .set("version_field", version_field(ruby, j.version_field)?)?
        .done()
}

fn no_row(ruby: &Ruby, n: bind::NoRow) -> Written {
    match n {
        bind::NoRow::RealFailed { message } => Out::tagged(ruby, "real_failed")?
            .set("message", message)?
            .done(),
        bind::NoRow::FactoryFailed { message } => Out::tagged(ruby, "factory_failed")?
            .set("message", message)?
            .done(),
        bind::NoRow::FactoryEnded { message } => Out::tagged(ruby, "factory_ended")?
            .set("message", message)?
            .done(),
        bind::NoRow::SkippedNoValue => Out::tagged(ruby, "skipped_no_value")?.done(),
        bind::NoRow::SkippedControlFailed => Out::tagged(ruby, "skipped_control_failed")?.done(),
    }
}

pub fn scheduled(ruby: &Ruby, s: bind::Scheduled) -> Written {
    match s {
        bind::Scheduled::Run => Out::tagged(ruby, "run")?.done(),
        bind::Scheduled::Skip { reason } => Out::tagged(ruby, "skip")?
            .set("reason", no_row(ruby, reason)?)?
            .done(),
    }
}

fn outcome(ruby: &Ruby, o: Outcome) -> Value {
    ruby.sym_new(match o {
        Outcome::Pass => "pass",
        Outcome::AssertFail => "assert_fail",
        Outcome::Error => "error",
    })
    .as_value()
}

fn clause_row(ruby: &Ruby, r: bind::ClauseRow) -> Written {
    Out::new(ruby)
        .set("claim", r.claim.to_string())?
        .set("clause", r.clause.to_string())?
        .set("world", r.world.to_string())?
        .set("outcome", outcome(ruby, r.outcome))?
        .done()
}

pub fn run_rows(ruby: &Ruby, t: bind::RunRows) -> Written {
    Out::new(ruby)
        .set("stand_in", array(ruby, t.stand_in, clause_row)?)?
        .set(
            "unreachable",
            array(ruby, t.unreachable, |ruby, r| {
                Out::new(ruby)
                    .set("claim", r.claim.to_string())?
                    .set("about", r.about.to_string())?
                    .set("outcome", outcome(ruby, r.outcome))?
                    .done()
            })?,
        )?
        .set(
            "real",
            array(ruby, t.real, |ruby, r| {
                Out::new(ruby)
                    .set("claim", r.claim.to_string())?
                    .set("clause", r.clause.to_string())?
                    .set("outcome", outcome(ruby, r.outcome))?
                    .done()
            })?,
        )?
        .set(
            "ctl",
            array(ruby, t.ctl, |ruby, r| {
                Out::new(ruby)
                    .set("claim", r.claim.to_string())?
                    .set("control", r.control.to_string())?
                    .set("outcome", outcome(ruby, r.outcome))?
                    .done()
            })?,
        )?
        .set("proc", array(ruby, t.proc, clause_row)?)?
        .done()
}

pub fn verdict(ruby: &Ruby, v: bind::Verdict) -> Written {
    Out::new(ruby)
        .set("green", v.green)?
        .set("reasons", strings(ruby, v.reasons)?)?
        .done()
}

pub fn refusals(ruby: &Ruby, messages: Vec<String>) -> Written {
    strings(ruby, messages)
}

pub fn counted(ruby: &Ruby, c: bind::Counted) -> Written {
    match c {
        bind::Counted::Counted { count } => {
            Out::tagged(ruby, "counted")?.set("count", count)?.done()
        }
        bind::Counted::Refused { message } => Out::tagged(ruby, "refused")?
            .set("message", message)?
            .done(),
    }
}

pub fn ratcheted(ruby: &Ruby, r: bind::Ratcheted) -> Written {
    match r {
        bind::Ratcheted::Ok { line } => Out::tagged(ruby, "ok")?.set("line", line)?.done(),
        bind::Ratcheted::Refused { message } => Out::tagged(ruby, "refused")?
            .set("message", message)?
            .done(),
    }
}

/// A source claim's tier: green, or the red text; and the block, once the
/// sources were fetched.
pub fn source_judged(
    ruby: &Ruby,
    header: &str,
    block: Option<String>,
    verdict: Result<(), nmax_core::report::Failure>,
) -> Written {
    let failure = verdict
        .as_ref()
        .err()
        .map(|f| nmax_core::report::red_text(header, f));
    Out::new(ruby)
        .set("green", verdict.is_ok())?
        .set("failure", failure)?
        .set("block", block)?
        .done()
}
