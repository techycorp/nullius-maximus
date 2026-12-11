//! Assumptions (Decision 32): beliefs nothing checks, recorded so they
//! stay visible. No evidence, no links, no runs: outside the model and the
//! verdict. Their one rule is that every field says something.

use std::fmt;

/// A field of an assumption.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    About,
    Statement,
    Context,
}

impl Field {
    pub fn name(self) -> &'static str {
        match self {
            Self::About => "about",
            Self::Statement => "statement",
            Self::Context => "context",
        }
    }
}

/// A field that is empty, or only whitespace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Empty(pub Field);

impl fmt::Display for Empty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "an assumption's `{}` is empty", self.0.name())?;
        if self.0 == Field::Context {
            f.write_str(
                ": say how the belief was formed (where it was seen, the date and version)",
            )?;
        }
        Ok(())
    }
}

/// One field's rule: not empty after trimming.
pub fn check_field(field: Field, value: &str) -> Result<(), Empty> {
    if value.trim().is_empty() {
        Err(Empty(field))
    } else {
        Ok(())
    }
}

/// Every field that is empty after trimming, in field order.
pub fn check(about: &str, statement: &str, context: &str) -> Result<(), Vec<Empty>> {
    let errs: Vec<Empty> = [
        (Field::About, about),
        (Field::Statement, statement),
        (Field::Context, context),
    ]
    .into_iter()
    .filter_map(|(f, v)| check_field(f, v).err())
    .collect();
    if errs.is_empty() { Ok(()) } else { Err(errs) }
}

/// The report every run shows: a first line saying what it is, then one
/// line per field, each continuation line of a field indented under it.
pub fn report(about: &str, statement: &str, context: &str) -> String {
    let mut out = String::from("nmax: assumption (a report, not a check)");
    for (label, value) in [
        ("about:    ", about),
        ("statement:", statement),
        ("context:  ", context),
    ] {
        let mut lines = value.trim().lines();
        out.push_str(&format!("\n  {label} {}", lines.next().unwrap_or("")));
        for line in lines {
            out.push_str(&format!("\n             {}", line.trim()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_empty_field_is_named() {
        assert_eq!(check("a", "s", "c"), Ok(()));
        assert_eq!(
            check(" ", "s", "\n\t"),
            Err(vec![Empty(Field::About), Empty(Field::Context)])
        );
        assert_eq!(
            Empty(Field::Context).to_string(),
            "an assumption's `context` is empty: say how the belief was formed \
             (where it was seen, the date and version)"
        );
    }

    #[test]
    fn the_report_names_every_field_and_says_it_is_no_check() {
        assert_eq!(
            report(
                "cargo:googlemaps",
                "quota exhaustion returns OVER_QUERY_LIMIT",
                "seen in the toy's logs, toy API v3\nno test or page states it"
            ),
            "nmax: assumption (a report, not a check)
  about:     cargo:googlemaps
  statement: quota exhaustion returns OVER_QUERY_LIMIT
  context:   seen in the toy's logs, toy API v3
             no test or page states it"
        );
    }
}
