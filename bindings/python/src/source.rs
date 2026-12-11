//! Source claims' tiers through `nmax-source`, with the GIL released
//! around git and the fetches (`py.detach`), so other Python threads run
//! meanwhile.
//!
//! The real tier runs in two steps, as Ruby's `bindings/ruby/ext/nmax/src/source.rs`:
//! the URL rules and the own-repo rule (git) once, then the fetches, each
//! preceded by a cancel check that briefly re-attaches and runs Python's
//! pending signal handlers (`check_signals`). A handler that raises (SIGINT's
//! `KeyboardInterrupt`) ends the call there with its exception; a fetch in
//! flight runs to its end.

use std::path::Path;
use std::sync::Mutex;

use nmax_core::bind;
use nmax_core::quote::SourceUrl;
use nmax_core::report::Failure;
use nmax_fetch::Fetcher;
use nmax_source::{Cancelled, Claim, Ran};
use pyo3::prelude::*;

use crate::dto::{self, SourceJudged};
use crate::map;

/// A source claim's (url, quote) pairs.
fn pairs(sources: &[dto::Source]) -> Vec<(&str, &str)> {
    sources
        .iter()
        .map(|s| (s.url.as_str(), s.quote.as_str()))
        .collect()
}

/// A tier's result: green, or the header followed by the failure.
fn judged(header: &str, block: Option<String>, verdict: Result<(), Failure>) -> SourceJudged {
    SourceJudged {
        green: verdict.is_ok(),
        failure: verdict
            .err()
            .map(|f| nmax_core::report::red_text(header, &f)),
        block,
    }
}

/// The fast tier, network-free: the URL rules, then no source into the own
/// repo of the git repository holding `dir`; git runs with the GIL released.
pub fn fast(py: Python<'_>, claim: dto::SourceClaim, dir: &str) -> SourceJudged {
    let header = bind::header(&map::header(claim.header));
    let pairs = pairs(&claim.sources);
    let verdict =
        py.detach(|| nmax_source::fast(&pairs, Path::new(dir), nmax_source::git::system_git));
    judged(&header, None, verdict)
}

/// The real tier with `fetcher`; `relocate` may move each URL's fetch (the
/// local network of nmax's own tests), its error raised as a refusal.
pub fn real(
    py: Python<'_>,
    claim: dto::SourceClaim,
    dir: &str,
    fetcher: &Fetcher,
    relocate: impl Fn(SourceUrl) -> Result<SourceUrl, String>,
) -> PyResult<SourceJudged> {
    let header = bind::header(&map::header(claim.header));
    let pairs = pairs(&claim.sources);
    let sequenced = Claim {
        id: &claim.id,
        about: &claim.about,
        header: &header,
        sources: &pairs,
        dir: Path::new(dir),
    };
    let schemes = fetcher.config().schemes;
    let checked = py.detach(|| {
        nmax_source::own_check(
            sequenced.sources,
            sequenced.dir,
            schemes,
            nmax_source::git::system_git,
        )
    });
    let (urls, own) = match checked {
        Ok(found) => found,
        Err(f) => return Ok(judged(&header, None, Err(f))),
    };
    let urls = urls
        .into_iter()
        .map(relocate)
        .collect::<Result<Vec<_>, String>>()
        .map_err(crate::refused)?;
    let raised: Mutex<Option<PyErr>> = Mutex::new(None);
    let cancelled = || {
        Python::attach(|py| match py.check_signals() {
            Ok(()) => false,
            Err(e) => {
                *raised
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(e);
                true
            }
        })
    };
    let ran = py.detach(|| {
        nmax_source::fetch_and_judge_cancellable(&sequenced, &urls, &own, fetcher, &cancelled)
    });
    match ran {
        Ok(Ran { block, verdict }) => Ok(judged(&header, block, verdict)),
        Err(Cancelled) => Err(raised
            .into_inner()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .unwrap_or_else(|| {
                pyo3::exceptions::PyRuntimeError::new_err(
                    "nmax: internal: a source claim cancelled with no exception",
                )
            })),
    }
}

/// The local network: `http` allowed, no proxy, its own fetcher per
/// process, and each GitHub source's raw file fetched from `raw_base`
/// followed by its raw path (`/<owner>/<repo>/<sha>/<path>`), as
/// nmax-node's `local` module does.
#[cfg(feature = "local-network")]
pub mod local {
    use std::sync::OnceLock;

    use nmax_core::quote::{Schemes, SourceUrl, Url};
    use nmax_fetch::{Config, Fetcher};

    pub fn fetcher() -> &'static Fetcher {
        static LOCAL: OnceLock<Fetcher> = OnceLock::new();
        LOCAL.get_or_init(|| {
            Fetcher::new(Config {
                proxy_from_env: false,
                schemes: Schemes::AllowHttp,
                ..Config::production()
            })
        })
    }

    pub fn relocated(mut url: SourceUrl, raw_base: &str) -> Result<SourceUrl, String> {
        if url.github.is_some() {
            let moved = format!("{}{}", raw_base.trim_end_matches('/'), url.fetch.path);
            url.fetch =
                Url::parse(&moved).map_err(|e| format!("nmax: raw_base {raw_base:?}: {e}"))?;
        }
        Ok(url)
    }
}
