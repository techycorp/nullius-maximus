//! The checks on a source claim's list of (url, quote) pairs (Decision 29,
//! Decision 30): at least one; each URL by the URL rules; each quote
//! non-empty after normalization; no pair twice.

use std::fmt;

use super::normalize::normalize;
use super::own::{Repo, own_repo};
use super::url::{Schemes, SourceUrl, Url, UrlError, source_url};

/// What is wrong with a claim's sources. `index` counts from 0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceError {
    NoSources,
    Url {
        index: usize,
        error: UrlError,
    },
    EmptyQuote {
        index: usize,
    },
    /// The same fetched URL and normalized quote as source `of`.
    Duplicate {
        index: usize,
        of: usize,
    },
    /// The URL points into the claim's own repo (Decision 32).
    OwnRepo {
        index: usize,
        repo: Repo,
    },
    /// git couldn't tell the claim's own repo, so the own-repo rule
    /// couldn't run (Decision 32): `reason` says why.
    OwnRepoUnknown {
        reason: String,
    },
}

impl fmt::Display for SourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSources => f.write_str("a source claim needs at least one source"),
            Self::Url { index, error } => write!(f, "source {}: {error}", index + 1),
            Self::EmptyQuote { index } => {
                write!(
                    f,
                    "source {}: the quote is empty after normalization",
                    index + 1
                )
            }
            Self::Duplicate { index, of } => write!(
                f,
                "source {} repeats source {} (same page, same quote)",
                index + 1,
                of + 1
            ),
            Self::OwnRepo { index, repo } => write!(
                f,
                "source {} points into this claim's own repo ({repo}): evidence we wrote \
                 ourselves is circular; write a test, or declare an assumption",
                index + 1
            ),
            Self::OwnRepoUnknown { reason } => write!(
                f,
                "can't tell this claim's own repo, so sources can't be checked against it: \
                 {reason}"
            ),
        }
    }
}

/// The sources (as `urls`, in order) that point into one of `own`, the
/// claim's own repo's remotes (Decision 32).
pub fn check_own(urls: &[&Url], own: &[Repo]) -> Vec<SourceError> {
    urls.iter()
        .enumerate()
        .filter_map(|(index, u)| {
            own_repo(u, own).map(|repo| SourceError::OwnRepo {
                index,
                repo: repo.clone(),
            })
        })
        .collect()
}

/// Checks a claim's sources; on success, each source's URL as fetched.
pub fn check_sources(
    pairs: &[(&str, &str)],
    schemes: Schemes,
) -> Result<Vec<SourceUrl>, Vec<SourceError>> {
    if pairs.is_empty() {
        return Err(vec![SourceError::NoSources]);
    }
    let mut errors = Vec::new();
    let mut urls = Vec::new();
    let mut seen: Vec<(String, String, usize)> = Vec::new();
    for (index, (url, quote)) in pairs.iter().enumerate() {
        let quote = normalize(quote).text;
        if quote.is_empty() {
            errors.push(SourceError::EmptyQuote { index });
        }
        match source_url(url, schemes) {
            Ok(u) => {
                let key = (u.fetch.to_string(), quote);
                match seen.iter().find(|(k, q, _)| (k, q) == (&key.0, &key.1)) {
                    Some((_, _, of)) => errors.push(SourceError::Duplicate { index, of: *of }),
                    None => seen.push((key.0, key.1, index)),
                }
                urls.push(u);
            }
            Err(error) => errors.push(SourceError::Url { index, error }),
        }
    }
    if errors.is_empty() {
        Ok(urls)
    } else {
        Err(errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "d64421a1fcd56d17b6a6347935246fbd22052b74";

    #[test]
    fn a_list_of_good_sources_passes_in_order() {
        let urls = check_sources(
            &[
                ("https://e.com/a", "x"),
                ("https://e.com/a", "y"),
                ("https://f.org/", "x"),
            ],
            Schemes::HttpsOnly,
        )
        .unwrap();
        let fetched: Vec<String> = urls.iter().map(|u| u.fetch.to_string()).collect();
        assert_eq!(
            fetched,
            ["https://e.com/a", "https://e.com/a", "https://f.org/"]
        );
    }

    #[test]
    fn a_source_into_the_own_repo_is_refused_and_named() {
        let own = [crate::quote::parse_remote("git@github.com:o/r.git").unwrap()];
        let urls = check_sources(
            &[
                ("https://docs.rs/r", "x"),
                (&format!("https://github.com/o/r/blob/{SHA}/x.rs"), "y"),
            ],
            Schemes::HttpsOnly,
        )
        .unwrap();
        let fetched: Vec<&Url> = urls.iter().map(|u| &u.fetch).collect();
        let errs = check_own(&fetched, &own);
        assert_eq!(
            errs,
            [SourceError::OwnRepo {
                index: 1,
                repo: own[0].clone()
            }]
        );
        assert!(
            errs[0]
                .to_string()
                .starts_with("source 2 points into this claim's own repo (github.com/o/r)"),
            "{}",
            errs[0]
        );
        assert_eq!(check_own(&fetched, &[]), []);
    }

    #[test]
    fn no_sources_is_refused() {
        assert_eq!(
            check_sources(&[], Schemes::HttpsOnly),
            Err(vec![SourceError::NoSources])
        );
    }

    #[test]
    fn every_pair_is_checked_and_every_error_reported() {
        let errs = check_sources(
            &[
                ("https://e.com/", "ok"),
                ("https://github.com/o/r/blob/main/x.rs", "fine"),
                ("https://e.com/b", " \u{200B} "),
            ],
            Schemes::HttpsOnly,
        )
        .unwrap_err();
        assert_eq!(
            errs,
            [
                SourceError::Url {
                    index: 1,
                    error: UrlError::NotPinned
                },
                SourceError::EmptyQuote { index: 2 },
            ]
        );
    }

    #[test]
    fn a_pair_written_two_ways_is_a_duplicate() {
        let blob = format!("https://github.com/o/r/blob/{SHA}/x.rs#L4");
        let raw = format!("https://raw.githubusercontent.com/o/r/{SHA}/x.rs");
        assert_eq!(
            check_sources(&[(&blob, "a  b"), (&raw, "a b")], Schemes::HttpsOnly),
            Err(vec![SourceError::Duplicate { index: 1, of: 0 }])
        );
    }
}
