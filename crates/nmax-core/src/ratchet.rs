//! The assumption ratchet (Decisions 32 and 41), pure: the number of
//! assumptions the test runner lists must equal the number recorded in the
//! count file (missing: 0). Adding an assumption raises that number in the
//! same change; removing one lowers it; both show in review.
//!
//! The wrapper runs its lister (Rust: `cargo test --list`), turns the
//! listing into test names, and reads the count file; this module counts
//! the names, reads the file's text and gives the verdict, worded through a
//! [`Vocabulary`]. It counts every name it is given: a wrapper whose
//! listing repeats one test (TypeScript: one file under several vitest
//! projects) removes the repeats first.

use crate::declare::Vocabulary;

/// The count file's name, at the workspace root.
pub const COUNT_FILE: &str = "nmax-assumptions";

/// Why the ratchet refuses.
#[derive(Debug, PartialEq, Eq)]
pub enum Problem {
    /// The listing names no test at all: nothing was counted.
    NoTests,
    /// The count file holds something other than one number.
    BadFile { file: String, text: String },
    /// The count differs from the file's.
    Mismatch {
        declared: usize,
        file: String,
        recorded: usize,
    },
}

impl Problem {
    /// The refusal's text, naming the lister through `v`.
    pub fn message(&self, v: &Vocabulary) -> String {
        match self {
            Self::NoTests => format!("{} listed no test at all", v.lister),
            Self::BadFile { file, text } => format!("{file} must hold one number, not \"{text}\""),
            Self::Mismatch {
                declared,
                file,
                recorded,
            } => format!(
                "{} declared, {file} says {recorded}: set it to {declared} in this change (each \
                 assumption added raises it, each removed lowers it)",
                assumptions(*declared)
            ),
        }
    }
}

/// `n` with the noun: "1 assumption", "2 assumptions".
pub fn assumptions(n: usize) -> String {
    if n == 1 {
        "1 assumption".to_owned()
    } else {
        format!("{n} assumptions")
    }
}

/// The assumptions among a listing's test names: those ending
/// `v.assumption_test`, each name counted, repeats included; refused if
/// there is no name at all.
pub fn count<S: AsRef<str>>(names: &[S], v: &Vocabulary) -> Result<usize, Problem> {
    if names.is_empty() {
        return Err(Problem::NoTests);
    }
    Ok(names
        .iter()
        .filter(|n| n.as_ref().ends_with(v.assumption_test))
        .count())
}

/// The count file's number: `None` (no file) is 0; otherwise its one
/// number, blank lines and surrounding whitespace ignored.
pub fn recorded(file: &str, text: Option<&str>) -> Result<usize, Problem> {
    let Some(text) = text else {
        return Ok(0);
    };
    let kept: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let kept = kept.join("\n");
    let digits = !kept.is_empty() && kept.bytes().all(|b| b.is_ascii_digit());
    match kept.parse() {
        Ok(n) if digits => Ok(n),
        _ => Err(Problem::BadFile {
            file: file.to_owned(),
            text: kept,
        }),
    }
}

/// The ratchet's verdict on `declared` assumptions against the count file
/// `file` holding `text` (`None`: no file): its ok line, or why not.
pub fn judge(declared: usize, file: &str, text: Option<&str>) -> Result<String, Problem> {
    let recorded = recorded(file, text)?;
    if declared == recorded {
        Ok(format!("ok ({})", assumptions(declared)))
    } else {
        Err(Problem::Mismatch {
            declared,
            file: file.to_owned(),
            recorded,
        })
    }
}

#[cfg(test)]
mod tests;
