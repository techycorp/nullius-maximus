//! The real tier's scheduling rules (Decisions 33 and 37), as pure logic
//! over run IDs and what each run came to: what a failed `real()` leaves,
//! that a control that didn't pass skips the real run, and that the real
//! value's end, ending abnormally, spoils only the runs that used it. The
//! wrapper makes the values, runs the bodies and ends the values; it asks
//! here what to skip and what to record.

use crate::declare::Vocabulary;
use crate::report::{Done, Failure, NoRow, Ran, Red, earlier_cause};
use crate::run::{Outcome, RunId};
use crate::version::VersionCheck;

/// Whether `run` uses the real value itself (the control and the real
/// run), not a value made from it (a perturbation) or a stand-in (an
/// in-process run).
pub fn uses_real_value(run: &RunId) -> bool {
    !matches!(run, RunId::InProcess(_) | RunId::Perturbation(_))
}

/// The runs when `real()` made no value, `cause` its no-row cause: each
/// run that uses the real value gets `cause`, placed where `real()` ended
/// (`at`, `backtrace`); the others are skipped, with no place.
pub fn without_real_value<S>(
    runs: &[RunId],
    cause: &str,
    at: Option<&str>,
    backtrace: Option<&str>,
    v: &Vocabulary,
) -> Vec<Done<S>> {
    runs.iter()
        .map(|run| {
            if uses_real_value(run) {
                Done {
                    run: run.clone(),
                    result: Err(cause.to_owned()),
                    at: at.map(str::to_owned),
                    backtrace: backtrace.map(str::to_owned),
                }
            } else {
                Done {
                    run: run.clone(),
                    result: Err(NoRow::SkippedNoValue.cause(v)),
                    at: None,
                    backtrace: None,
                }
            }
        })
        .collect()
}

/// Why `run` is skipped, given the runs `done` before it: the real run,
/// when a control run didn't pass (or left no row). `None`: run it.
pub fn skipped<S>(run: &RunId, done: &[Done<S>], v: &Vocabulary) -> Option<String> {
    let control_failed = done
        .iter()
        .any(|d| matches!(d.run, RunId::Control(_)) && !passed(d));
    (*run == RunId::Real && control_failed).then(|| NoRow::SkippedControlFailed.cause(v))
}

/// What a run whose value's end ended abnormally with `message` came to:
/// no row, its cause after the run's earlier one (recording an error
/// would let the unreachable run accept it).
pub fn spoiled<S>(result: &Result<Ran<S>, String>, message: &str, v: &Vocabulary) -> String {
    NoRow::Ended {
        earlier: earlier_cause(result, v).as_deref(),
        message,
    }
    .cause(v)
}

/// The runs after the real value's end ended abnormally with `message`:
/// each run that used it leaves no row ([`spoiled`]), placed where the end
/// ended (`at`, `backtrace`); the others are unchanged.
pub fn after_real_value_end<S>(
    done: Vec<Done<S>>,
    message: &str,
    at: Option<&str>,
    backtrace: Option<&str>,
    v: &Vocabulary,
) -> Vec<Done<S>> {
    done.into_iter()
        .map(|d| {
            if uses_real_value(&d.run) {
                Done {
                    result: Err(spoiled(&d.result, message, v)),
                    at: at.map(str::to_owned),
                    backtrace: backtrace.map(str::to_owned),
                    run: d.run,
                }
            } else {
                d
            }
        })
        .collect()
}

/// A real tier's outcome (Decision 43): green exactly when the verdict and
/// the version check are; a red claim's failure carries the check whenever
/// the subject has a version probe, the check's reason before the
/// evidence's. Without a probe, the verdict's reds as before.
pub fn join(verdict: Result<(), Vec<Red>>, check: VersionCheck) -> Result<(), Failure> {
    match verdict {
        Ok(()) if !check.is_red() => Ok(()),
        _ if check.probed() => Err(Failure::Checked {
            check: Box::new(check),
            reds: verdict.err().unwrap_or_default(),
        }),
        _ => verdict.map_err(Failure::Red),
    }
}

/// Whether the run passed as a whole.
fn passed<S>(d: &Done<S>) -> bool {
    matches!(&d.result, Ok(r) if r.whole() == Outcome::Pass)
}

#[cfg(test)]
mod tests;
