//! The calls a binding makes, over [`super::data`]'s plain data, worded
//! through the binding's [`Vocabulary`]. An `Err` is a refusal of the
//! binding's input, which the binding raises in its language with exactly
//! that message.

use crate::declare::Vocabulary;
use crate::neighbourhood::{self as nb, claim_of};
use crate::report::{self, Done, Failure, NoRow as CoreNoRow};
use crate::run::{RunId, Tier};
use crate::version::{self, DeclaredVersion, Observed};
use crate::{Claim as ModelClaimOf, ratchet, real_tier};

use super::data::{
    Claim, Clauses, Dispose, Header, Model, ModelClaim, Neighbourhood, NoRow, Run, RunRows,
    Violation, declarations, done, header, header_with_version, model, model_claim, rows_of, table,
    violation,
};

/// The violations about a claim, and the failure text when there are any.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Validated {
    pub violations: Vec<Violation>,
    pub failure: Option<String>,
}

/// The violations about the neighbourhood's claim (the control's own are
/// judged by the control's test), with their failure text.
pub fn validate(n: Neighbourhood) -> Result<Validated, String> {
    let (claim, control) = declarations(n)?;
    let model = nb::neighbourhood(&claim, control.as_ref()).model;
    let errors = crate::validate_claim(&model, &claim.id);
    Ok(Validated {
        violations: errors.iter().map(violation).collect(),
        failure: (!errors.is_empty()).then(|| Failure::Invalid(errors).to_string()),
    })
}

/// A run `plan` names, and its name in reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedRun {
    pub run: RunId,
    pub name: String,
}

/// The claim's runs in `tier`, in running order, with their names.
pub fn plan(claim: Claim, tier: Tier) -> Vec<PlannedRun> {
    let claim = claim_of(&super::data::claim_data(claim));
    crate::plan(&claim, tier)
        .into_iter()
        .map(|r| PlannedRun {
            name: r.to_string(),
            run: r,
        })
        .collect()
}

/// A neighbourhood, its claim as the model has it, and its runs as the
/// report reads them.
type Runs = (nb::Neighbourhood<u32>, ModelClaimOf, Vec<Done<String>>);

/// The runs as the core's report reads them, with the neighbourhood's
/// claim and its dependencies.
fn runs(n: Neighbourhood, runs: Vec<Run>, v: &Vocabulary) -> Result<Runs, String> {
    let (claim, control) = declarations(n)?;
    let clauses = Clauses::of(&claim, control.as_ref());
    let done = runs
        .into_iter()
        .map(|r| done(r, &clauses, v))
        .collect::<Result<Vec<_>, String>>()?;
    let n = nb::neighbourhood(&claim, control.as_ref());
    Ok((n, claim_of(&claim), done))
}

/// The header's version field of a red claim: the declared version as
/// written, or annotated with what the version probe came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VersionField {
    Declared,
    Observed { text: String },
}

/// A claim's judged runs: green, or the failure text (the reasons); the
/// block of runs; the site notes; the fast tier's notes; in the real tier,
/// the version note (before the block) and the header's version field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Judged {
    pub green: bool,
    pub failure: Option<String>,
    pub block: String,
    pub site_notes: Vec<String>,
    pub fast_tier_notes: Vec<String>,
    pub version_note: Option<String>,
    pub version_field: VersionField,
}

/// Judges the neighbourhood's claim on its runs in `tier`.
pub fn judge(
    n: Neighbourhood,
    tier: Tier,
    runs: Vec<Run>,
    v: &Vocabulary,
) -> Result<Judged, String> {
    let (n, claim, done) = self::runs(n, runs, v)?;
    let judged = report::judge(&claim, tier, &done, &n.depends_on, v);
    Ok(Judged {
        green: judged.verdict.is_ok(),
        failure: judged
            .verdict
            .err()
            .map(|reds| Failure::Red(reds).to_string()),
        block: judged.block,
        site_notes: judged.site_notes,
        fast_tier_notes: match tier {
            Tier::Fast => report::fast_tier_notes(&claim),
            Tier::Real => vec![],
        },
        version_note: None,
        version_field: VersionField::Declared,
    })
}

/// Whether the real tier runs a planned run, or records it as skipped with
/// no row and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scheduled {
    Run,
    Skip { reason: NoRow },
}

/// Whether the real tier runs `run`, given the runs `done` before it. The
/// core's only skip is the real run after a control that didn't pass; a
/// cause a binding can't name as a no-row kind is refused, never passed on
/// as another.
pub fn real_skip(
    n: Neighbourhood,
    run: &RunId,
    done: Vec<Run>,
    v: &Vocabulary,
) -> Result<Scheduled, String> {
    let (_, _, done) = runs(n, done, v)?;
    match real_tier::skipped(run, &done, v) {
        None => Ok(Scheduled::Run),
        Some(cause) if cause == CoreNoRow::SkippedControlFailed.cause(v) => Ok(Scheduled::Skip {
            reason: NoRow::SkippedControlFailed,
        }),
        Some(cause) => Err(format!(
            "nmax: internal: the core skips {run} for a reason the binding can't name: {cause}"
        )),
    }
}

/// What came of the real tier's real value: `real()` made it, and its end
/// (after every run) went as `dispose` says; or `real()` failed with
/// `message`, so no run happened. `at` and `backtrace` are where the end or
/// `real()` failed, when known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RealValue {
    Made {
        dispose: Dispose,
        at: Option<String>,
        backtrace: Option<String>,
    },
    Failed {
        message: String,
        at: Option<String>,
        backtrace: Option<String>,
    },
}

/// The real tier's version check's inputs: the claim's declared version
/// and what its subject's probe came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionInput {
    pub declared: DeclaredVersion,
    pub probe: Observed,
}

/// Judges the neighbourhood's claim on its real-tier runs, after what came
/// of the real value (the core's `real_tier`, as Rust's runner): a failed
/// `real()` gives every planned run its cause or a skip, and no run may be
/// given; an end that raised spoils only the runs that used the real value.
/// Then the version check (Decision 43) on what the probe came to, joined
/// with the verdict: a probe that ran when `real()` failed, or one that
/// didn't run when it made a value, is refused.
pub fn judge_real(
    n: Neighbourhood,
    real: RealValue,
    runs: Vec<Run>,
    version: VersionInput,
    v: &Vocabulary,
) -> Result<Judged, String> {
    let about = n.claim.interface.about.clone();
    let real_failed = matches!(real, RealValue::Failed { .. });
    let probe = match (&version.probe, real_failed) {
        (Observed::Answered(_) | Observed::Failed { .. }, true) => {
            return Err(
                "nmax: a version probe that ran for a real tier whose real() failed; it runs only on the real value".to_owned(),
            );
        }
        (Observed::NotRun, false) => {
            return Err(
                "nmax: a version probe not run for a real tier whose real() made a value"
                    .to_owned(),
            );
        }
        _ => version.probe,
    };
    let check = version::check(about.as_str(), &version.declared, probe);
    let given = runs.len();
    let (n, claim, done) = self::runs(n, runs, v)?;
    let done = match real {
        RealValue::Failed {
            message,
            at,
            backtrace,
        } => {
            if given > 0 {
                return Err(format!(
                    "nmax: {given} runs given for a real tier whose real() failed; no run happens without the real value"
                ));
            }
            real_tier::without_real_value(
                &crate::plan(&claim, Tier::Real),
                &CoreNoRow::RealFailed(&message).cause(v),
                at.as_deref(),
                backtrace.as_deref(),
                v,
            )
        }
        RealValue::Made {
            dispose: Dispose::Ok,
            ..
        } => done,
        RealValue::Made {
            dispose: Dispose::Threw { message },
            at,
            backtrace,
        } => {
            real_tier::after_real_value_end(done, &message, at.as_deref(), backtrace.as_deref(), v)
        }
    };
    let judged = report::judge(&claim, Tier::Real, &done, &n.depends_on, v);
    let version_note = check.note(claim.id.as_str());
    let joined = real_tier::join(judged.verdict, check);
    let version_field = match joined.as_ref().err().and_then(|f| f.version_check()) {
        Some(c) => VersionField::Observed {
            text: c.header_version(),
        },
        None => VersionField::Declared,
    };
    Ok(Judged {
        green: joined.is_ok(),
        failure: joined.err().map(|f| f.to_string()),
        block: judged.block,
        site_notes: judged.site_notes,
        fast_tier_notes: vec![],
        version_note,
        version_field,
    })
}

/// Fixture-only: the unfiltered `validate` of a whole model.
pub fn validate_model(m: Model) -> Vec<Violation> {
    crate::validate(&model(m)).iter().map(violation).collect()
}

/// Green, or the reasons in words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub green: bool,
    pub reasons: Vec<String>,
}

/// Fixture-only: the verdict on a run table for one claim of a model.
pub fn verdict_table(t: RunRows, claim: ModelClaim, tier: Tier) -> Result<Verdict, String> {
    let table = table(t)?;
    let claim = model_claim(claim);
    Ok(match crate::verdict(&table, &claim, tier) {
        Ok(()) => Verdict {
            green: true,
            reasons: vec![],
        },
        Err(reasons) => Verdict {
            green: false,
            reasons: reasons.iter().map(ToString::to_string).collect(),
        },
    })
}

/// Fixture-only: the run table `judge` records from these runs.
pub fn table_of_runs(n: Neighbourhood, runs: Vec<Run>, v: &Vocabulary) -> Result<RunRows, String> {
    let (_, claim, done) = self::runs(n, runs, v)?;
    Ok(rows_of(report::table_of(&claim.id, &done)))
}

/// A red claim's failure as `red_text` takes it: its text and the
/// header's version field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailureText {
    pub text: String,
    pub version_field: VersionField,
}

/// A red claim's text, the generated test's failure message: the header
/// (its version field as the failure gives it), the failure (`validate`'s
/// or `judge`'s), then the block of runs when the runs happened.
pub fn red_text(h: &Header, failure: &FailureText, block: Option<&str>) -> String {
    let header = match &failure.version_field {
        VersionField::Declared => header(h),
        VersionField::Observed { text } => header_with_version(h, text),
    };
    let red = report::red_text(&header, &failure.text);
    match block {
        Some(block) => format!("{red}\n{block}"),
        None => red,
    }
}

/// The ratchet's count of a listing's assumptions, or why it refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Counted {
    Counted { count: usize },
    Refused { message: String },
}

/// The assumptions among a listing's test names (those ending in `v`'s
/// assumption test), every name counted: the caller removes repeats.
pub fn ratchet_count(names: &[String], v: &Vocabulary) -> Counted {
    match ratchet::count(names, v) {
        Ok(count) => Counted::Counted { count },
        Err(p) => Counted::Refused {
            message: p.message(v),
        },
    }
}

/// The ratchet's verdict: its ok line, or why it refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ratcheted {
    Ok { line: String },
    Refused { message: String },
}

/// The ratchet's verdict on `declared` assumptions against the count file
/// named `file` holding `text` (absent: no file).
pub fn ratchet_judge(declared: usize, file: &str, text: Option<&str>, v: &Vocabulary) -> Ratcheted {
    match ratchet::judge(declared, file, text) {
        Ok(line) => Ratcheted::Ok { line },
        Err(p) => Ratcheted::Refused {
            message: p.message(v),
        },
    }
}

#[cfg(test)]
mod tests;
