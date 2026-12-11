//! A source claim's results, pure: how one source checked against its
//! page's text, the claim's printed block, and the verdict on every
//! source's result. The fetching and the own-repo lookup are
//! `nmax-source`'s.

use std::fmt::Write as _;

use super::fetch::{FetchFailure, Kind};
use super::normalize::{QuoteError, find, lines, normalize};
use super::own::{Repo, own_repo};
use super::url::{SourceUrl, Url};
use crate::model::{Claim, ClaimId, ClauseId, Evidence};
use crate::report::{Failure, Red, implicit_clause};
use crate::run::{Outcome, RunId, RunTable, Tier, plan, verdict};

/// How one source checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Check {
    /// Found once; the GitHub blob URL of its lines, for code.
    Found(Option<String>),
    Quote(QuoteError),
    Fetch(FetchFailure),
}

/// A source's check, and the URL its page was served from when a
/// redirect moved it.
pub type Checked = (Check, Option<Url>);

/// Matches `quote` against a page's text (`kind` as served): found once,
/// with the blob URL of its lines for a GitHub file served as plain text,
/// or why not.
pub fn matched(url: &SourceUrl, kind: Kind, text: &str, quote: &str) -> Check {
    match find(&normalize(text), quote) {
        Ok(found) => Check::Found(match (&url.github, kind) {
            (Some(g), Kind::Plain) => {
                let (first, last) = lines(text, found);
                Some(g.blob_lines(first, last))
            }
            _ => None,
        }),
        Err(e) => Check::Quote(e),
    }
}

/// The rows a source claim's real run records: its one implicit clause
/// passed, failed, or the run errored.
fn implicit_rows(outcome: Outcome) -> Vec<(ClauseId, Outcome)> {
    let k = implicit_clause();
    let mut record = crate::Clauses::default();
    match outcome {
        Outcome::Pass => record.note(&k, true),
        Outcome::AssertFail => record.note(&k, false),
        Outcome::Error => record.errored = true,
    }
    record.outcomes(&[k])
}

/// The verdict on a source claim `id` about `about`, whose sources (`urls`
/// with their `quotes`, in order) checked as `checks`, `own` being the
/// claim's own repos.
///
/// Every quote found: the `Real` run passes. Otherwise, if every page was
/// fetched, it is an assertion failure: the evidence doesn't hold. A fetch
/// failure anywhere leaves the run unrecorded, red, as a factory that
/// failed. A redirect into the own repo fails its source.
pub fn judge(
    id: &str,
    about: &str,
    urls: &[SourceUrl],
    quotes: &[&str],
    checks: &[Checked],
    own: &[Repo],
) -> Result<(), Failure> {
    let id = ClaimId::from(id);
    let claim = Claim {
        id: id.clone(),
        about: about.into(),
        clauses: vec![implicit_clause()],
        needs: vec![],
        evidence: Evidence::UnverifiedSource,
    };
    let runs = plan(&claim, Tier::Real);
    debug_assert_eq!(runs, [RunId::Real]);
    let failures: Vec<String> = urls
        .iter()
        .zip(quotes)
        .zip(checks)
        .filter_map(|((u, quote), (c, redirected))| {
            match redirected.as_ref().and_then(|r| own_repo(r, own)) {
                Some(repo) => Some(format!(
                    "{}: redirected into this claim's own repo ({repo}): evidence we wrote \
                     ourselves is circular: {quote:?}",
                    u.written
                )),
                None => failure(u, quote, c, redirected.as_ref()),
            }
        })
        .collect();
    let fetch_failed = checks.iter().any(|(c, _)| matches!(c, Check::Fetch(_)));
    let mut table = RunTable::default();
    if !fetch_failed {
        let outcome = if failures.is_empty() {
            Outcome::Pass
        } else {
            Outcome::AssertFail
        };
        table.record(&id, &RunId::Real, &implicit_rows(outcome));
    }
    verdict(&table, &claim, Tier::Real).map_err(|reasons| {
        let cause = (!failures.is_empty()).then(|| failures.join("\n"));
        Failure::Red(
            reasons
                .into_iter()
                .map(|reason| Red {
                    reason,
                    got_shown: None,
                    cause: cause.clone(),
                    at: None,
                })
                .collect(),
        )
    })
}

/// One failing source's line in the red's cause.
fn failure(url: &SourceUrl, quote: &str, c: &Check, redirected: Option<&Url>) -> Option<String> {
    let moved = redirected.map_or(String::new(), |r| format!(" (redirected to {r})"));
    match c {
        Check::Found(_) => None,
        Check::Quote(e) => Some(format!("{}: {e}{moved}: {quote:?}", url.written)),
        Check::Fetch(f) => {
            let at = if f.at == url.fetch {
                String::new()
            } else {
                format!(" at {}", f.at)
            };
            Some(format!(
                "{}: fetch failed{at}: {}: {quote:?}",
                url.written, f.error
            ))
        }
    }
}

/// The claim's printed block: `nmax: <id>: ` and its `header` (the
/// statement with its scope, version and dependencies), then what a human
/// checks with a browser's find: each source's URL as written, as fetched
/// and as redirected, its quote and its result.
pub fn block(
    id: &str,
    header: &str,
    urls: &[SourceUrl],
    quotes: &[&str],
    checks: &[Checked],
) -> String {
    let mut out = format!("nmax: {id}: {header}");
    for (i, ((u, quote), (c, redirected))) in urls.iter().zip(quotes).zip(checks).enumerate() {
        let _ = write!(out, "\n  source {}: {}", i + 1, u.written);
        let fetched = u.fetch.to_string();
        if fetched != u.written {
            let _ = write!(out, "\n    fetched as {fetched}");
        }
        if let Some(r) = redirected {
            let _ = write!(out, "\n    redirected to {r}");
        }
        let _ = write!(out, "\n    quote: {quote:?}\n    ");
        let _ = match c {
            Check::Found(Some(anchor)) => write!(out, "found once, at {anchor}"),
            Check::Found(None) => write!(out, "found once"),
            Check::Quote(e) => write!(out, "{e}"),
            Check::Fetch(f) => write!(out, "fetch failed at {}: {}", f.at, f.error),
        };
    }
    out
}
