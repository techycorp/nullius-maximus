//! The version check (Decision 43, Q83 a): a subject's version probe,
//! called once on the real tier's real value, answers its version; the
//! check compares the answer with the claim's declared version. The
//! wrapper calls the probe and passes what happened ([`Observed`]); the
//! check, its note, its reason and the header's annotation are here.

use super::{DeclaredVersion, VersionError, parse_range, parse_version};

/// What came of the subject's version probe in the real tier.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Observed {
    /// The subject has no version probe.
    NoProbe,
    /// The subject has one, but `real()` made no value to call it on.
    NotRun,
    /// It answered, exactly as returned (no trimming).
    Answered(String),
    /// It threw, rejected, returned an error or panicked (or, in
    /// TypeScript, answered something other than a string): its cause, and
    /// where it ended, when known.
    Failed { cause: String, at: Option<String> },
}

/// How a version check came out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckOutcome {
    /// No probe, and the claim's version is `any`: nothing to check or say.
    Unversioned,
    /// No probe: the version isn't checked, and a note says so.
    NotChecked,
    /// A probe, but `real()` failed: not red by itself (the tier is red on
    /// `real()`).
    NotRun,
    /// The answer meets the declared version.
    Met(String),
    /// The answer is outside the range, or equal to no `exact` value: red.
    Outside(String),
    /// A range's answer that isn't a version: red.
    NotAVersion {
        answer: String,
        reason: VersionError,
    },
    /// The declared range doesn't parse (a hand-built declaration): red.
    DeclaredUnparsed {
        answer: String,
        reason: VersionError,
    },
    /// The probe failed: red.
    ProbeFailed { cause: String, at: Option<String> },
}

/// A claim's version check: its subject, its declared version and the
/// outcome, which is all its texts need.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionCheck {
    pub about: String,
    pub declared: DeclaredVersion,
    pub outcome: CheckOutcome,
}

/// Checks what subject `about`'s probe came to against `declared` (the
/// plan's call 6). The answer is used exactly as returned: a range parses
/// it (no trimming, no pre-release), `exact` compares it byte for byte,
/// `any` takes anything.
pub fn check(about: &str, declared: &DeclaredVersion, observed: Observed) -> VersionCheck {
    let outcome = match observed {
        Observed::NoProbe if *declared == DeclaredVersion::Any => CheckOutcome::Unversioned,
        Observed::NoProbe => CheckOutcome::NotChecked,
        Observed::NotRun => CheckOutcome::NotRun,
        Observed::Failed { cause, at } => CheckOutcome::ProbeFailed { cause, at },
        Observed::Answered(answer) => answered(declared, answer),
    };
    VersionCheck {
        about: about.to_owned(),
        declared: declared.clone(),
        outcome,
    }
}

/// What an answer comes to against `declared`.
fn answered(declared: &DeclaredVersion, answer: String) -> CheckOutcome {
    match declared {
        DeclaredVersion::Any => CheckOutcome::Met(answer),
        DeclaredVersion::Exact(values) if values.contains(&answer) => CheckOutcome::Met(answer),
        DeclaredVersion::Exact(_) => CheckOutcome::Outside(answer),
        DeclaredVersion::Range(text) => match parse_range(text) {
            Err(reason) => CheckOutcome::DeclaredUnparsed { answer, reason },
            Ok(comparisons) => match parse_version(&answer) {
                Err(reason) => CheckOutcome::NotAVersion { answer, reason },
                Ok(v) if comparisons.iter().all(|c| c.contains(&v)) => CheckOutcome::Met(answer),
                Ok(_) => CheckOutcome::Outside(answer),
            },
        },
    }
}

impl VersionCheck {
    /// Whether the subject has a version probe.
    pub fn probed(&self) -> bool {
        !matches!(
            self.outcome,
            CheckOutcome::Unversioned | CheckOutcome::NotChecked
        )
    }

    /// Whether the check makes the claim red.
    pub fn is_red(&self) -> bool {
        self.reason().is_some()
    }

    /// An answer as the texts show it: a range's as given (it parsed),
    /// `exact`'s and `any`'s quoted.
    fn shown(&self, answer: &str) -> String {
        match self.declared {
            DeclaredVersion::Range(_) => answer.to_owned(),
            DeclaredVersion::Any | DeclaredVersion::Exact(_) => format!("{answer:?}"),
        }
    }

    /// The note on stderr for claim `claim`, if the check gives one: the
    /// version found, "version not checked", or the red check's reason.
    pub fn note(&self, claim: &str) -> Option<String> {
        let about = &self.about;
        let declared = &self.declared;
        match &self.outcome {
            CheckOutcome::Unversioned | CheckOutcome::NotRun => None,
            CheckOutcome::NotChecked => Some(format!(
                "nmax: {claim}: version not checked: {about} has no version probe; the claim says {declared}"
            )),
            CheckOutcome::Met(answer) => Some(format!(
                "nmax: {claim}: version: {about} is {}; the claim says {declared}",
                self.shown(answer)
            )),
            _ => self
                .reason()
                .map(|r| format!("nmax: {claim}: version: {r}")),
        }
    }

    /// The reason in a red claim's text, when the check is red; a cause of
    /// several lines goes on lines of its own, indented under it.
    pub fn reason(&self) -> Option<String> {
        let about = &self.about;
        let declared = &self.declared;
        match &self.outcome {
            CheckOutcome::Unversioned
            | CheckOutcome::NotChecked
            | CheckOutcome::NotRun
            | CheckOutcome::Met(_) => None,
            CheckOutcome::Outside(answer) => Some(format!(
                "{about} is {}, the claim says {declared}: read the changelog, then update the claim's version",
                self.shown(answer)
            )),
            CheckOutcome::NotAVersion { answer, reason } => Some(format!(
                "{about}'s version probe answered {answer:?}, which isn't a version: {reason}"
            )),
            CheckOutcome::DeclaredUnparsed { reason, .. } => {
                Some(format!("the claim's version doesn't parse: {reason}"))
            }
            CheckOutcome::ProbeFailed { cause, at } => {
                let at = at.as_ref().map_or_else(String::new, |a| format!(" at {a}"));
                Some(if cause.contains('\n') {
                    let lines: Vec<String> = cause.lines().map(|l| format!("\n  {l}")).collect();
                    format!("{about}'s version probe failed{at}:{}", lines.concat())
                } else {
                    format!("{about}'s version probe failed ({cause}){at}")
                })
            }
        }
    }

    /// The header's version field: the declared version, then what the
    /// probe came to, when the subject has one.
    pub fn header_version(&self) -> String {
        let declared = &self.declared;
        let came_to = match &self.outcome {
            CheckOutcome::Unversioned | CheckOutcome::NotChecked => return declared.to_string(),
            CheckOutcome::NotRun => "not probed: real() failed".to_owned(),
            CheckOutcome::Met(answer) | CheckOutcome::Outside(answer) => {
                format!("{} is {}", self.about, self.shown(answer))
            }
            CheckOutcome::NotAVersion { answer, .. }
            | CheckOutcome::DeclaredUnparsed { answer, .. } => {
                format!("its version probe answered {answer:?}")
            }
            CheckOutcome::ProbeFailed { .. } => "its version probe failed".to_owned(),
        };
        format!("{declared} ({came_to})")
    }
}

#[cfg(test)]
mod tests;
