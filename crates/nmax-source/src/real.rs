//! The real tier of a source claim: each page fetched once per fetcher,
//! each quote matched, then the core's block and verdict.

use std::borrow::Cow;
use std::path::Path;

use nmax_core::quote::{Check, Checked, Kind, Repo, SourceUrl, block, judge, matched};
use nmax_core::report::Failure;
use nmax_fetch::Fetcher;

use crate::git::GitCommand;
use crate::own_check;

/// A source claim as the sequencing reads it.
pub struct Claim<'a> {
    /// The claim's ID in reports (Rust's without its crate).
    pub id: &'a str,
    pub about: &'a str,
    /// The header the block starts with: the statement, scope, version and
    /// dependencies (`nmax_core::report::header`).
    pub header: &'a str,
    /// Its (url, quote) pairs, in order.
    pub sources: &'a [(&'a str, &'a str)],
    /// The directory git asks about for the claim's own repo.
    pub dir: &'a Path,
}

/// What a real tier came to: the printed block, when the sources passed
/// their rules and were fetched, and the verdict.
#[derive(Debug, PartialEq, Eq)]
pub struct Ran {
    pub block: Option<String>,
    pub verdict: Result<(), Failure>,
}

/// Fetches and matches one source; also the URL it was served from, when
/// a redirect moved it.
pub fn check(fetcher: &Fetcher, url: &SourceUrl, quote: &str) -> Checked {
    let page = match fetcher.fetch(&url.fetch) {
        Ok(page) => page,
        Err(f) => return (Check::Fetch(f), None),
    };
    let redirected = (page.url != url.fetch).then(|| page.url.clone());
    let text: Cow<'_, str> = match page.kind {
        Kind::Html => Cow::Owned(nmax_html::page_text(&page.body)),
        Kind::Plain => Cow::Borrowed(&page.body),
    };
    (matched(url, page.kind, &text, quote), redirected)
}

/// A real tier ended by its cancel check, before git or a fetch.
#[derive(Debug, PartialEq, Eq)]
pub struct Cancelled;

/// A check a binding passes, called before git and before each fetch:
/// `true` ends the real tier there (a pending interrupt). A fetch in
/// flight runs to its end.
pub type Cancel<'a> = &'a dyn Fn() -> bool;

/// Never cancels.
fn never() -> bool {
    false
}

/// Checks every source (no early exit, so a red names each failing one)
/// with `fetcher`, then the block and the verdict. `urls` are the
/// sources' URLs as the rules gave them, `own` the claim's own repos.
pub fn fetch_and_judge(
    claim: &Claim<'_>,
    urls: &[SourceUrl],
    own: &[Repo],
    fetcher: &Fetcher,
) -> Ran {
    match fetch_and_judge_cancellable(claim, urls, own, fetcher, &never) {
        Ok(ran) => ran,
        Err(Cancelled) => unreachable!("never() doesn't cancel"),
    }
}

/// [`fetch_and_judge`], calling `cancelled` before each fetch.
pub fn fetch_and_judge_cancellable(
    claim: &Claim<'_>,
    urls: &[SourceUrl],
    own: &[Repo],
    fetcher: &Fetcher,
    cancelled: Cancel<'_>,
) -> Result<Ran, Cancelled> {
    let quotes: Vec<&str> = claim.sources.iter().map(|(_, q)| *q).collect();
    let mut checks: Vec<Checked> = Vec::with_capacity(urls.len());
    for (u, q) in urls.iter().zip(&quotes) {
        if cancelled() {
            return Err(Cancelled);
        }
        checks.push(check(fetcher, u, q));
    }
    Ok(Ran {
        block: Some(block(claim.id, claim.header, urls, &quotes, &checks)),
        verdict: judge(claim.id, claim.about, urls, &quotes, &checks, own),
    })
}

/// A source claim's real tier with `fetcher`, asking `git` for its own
/// repo: the URL rules under the fetcher's schemes and the own-repo rule
/// first (a refusal fetches nothing and prints no block), then every
/// source fetched and matched.
pub fn real(claim: &Claim<'_>, fetcher: &Fetcher, git: GitCommand) -> Ran {
    match real_cancellable(claim, fetcher, git, &never) {
        Ok(ran) => ran,
        Err(Cancelled) => unreachable!("never() doesn't cancel"),
    }
}

/// [`real`], calling `cancelled` before git and before each fetch.
pub fn real_cancellable(
    claim: &Claim<'_>,
    fetcher: &Fetcher,
    git: GitCommand,
    cancelled: Cancel<'_>,
) -> Result<Ran, Cancelled> {
    if cancelled() {
        return Err(Cancelled);
    }
    match own_check(claim.sources, claim.dir, fetcher.config().schemes, git) {
        Ok((urls, own)) => fetch_and_judge_cancellable(claim, &urls, &own, fetcher, cancelled),
        Err(f) => Ok(Ran {
            block: None,
            verdict: Err(f),
        }),
    }
}

#[cfg(test)]
#[path = "../../nmax-fetch/tests/server/mod.rs"]
mod server;

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use nmax_core::quote::{GitHubFile, Schemes, Url, source_url};
    use nmax_fetch::Config;

    use super::server::{Server, ok, status};
    use super::*;

    fn local() -> Fetcher {
        Fetcher::new(Config {
            read_timeout: Duration::from_secs(10),
            call_timeout: Duration::from_secs(20),
            max_body: 100_000,
            proxy_from_env: false,
            schemes: Schemes::AllowHttp,
        })
    }

    const SHA: &str = "d64421a1fcd56d17b6a6347935246fbd22052b74";

    /// A GitHub file whose fetch URL points at the local server.
    fn github_at(server: &Server) -> SourceUrl {
        let written = format!("https://github.com/o/r/blob/{SHA}/src/x.rs");
        SourceUrl {
            fetch: Url::parse(&server.url(&format!("/o/r/{SHA}/src/x.rs"))).unwrap(),
            github: Some(GitHubFile {
                owner: "o".into(),
                repo: "r".into(),
                sha: SHA.into(),
                path: "src/x.rs".into(),
            }),
            written,
        }
    }

    use std::cell::Cell;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Counts its calls, for the git command below.
    static GIT_CALLS: AtomicUsize = AtomicUsize::new(0);

    fn counted_git(dir: &Path) -> std::process::Command {
        GIT_CALLS.fetch_add(1, Ordering::SeqCst);
        crate::git::system_git(dir)
    }

    fn plain_claim<'a>(sources: &'a [(&'a str, &'a str)]) -> Claim<'a> {
        Claim {
            id: "geo::cancel",
            about: "cargo:geo",
            header: "h",
            sources,
            dir: Path::new("."),
        }
    }

    #[test]
    fn a_cancel_before_a_fetch_ends_the_tier_there_and_fetches_nothing_more() {
        let s = Server::start(|_| ok("text/plain", "the quote"));
        let sources = [("", "the quote"), ("", "the quote"), ("", "the quote")];
        let urls: Vec<SourceUrl> = ["/a", "/b", "/c"]
            .iter()
            .map(|p| source_url(&s.url(p), Schemes::AllowHttp).unwrap())
            .collect();
        let calls = Cell::new(0);
        let cancelled = || {
            calls.set(calls.get() + 1);
            calls.get() > 1
        };
        let ran =
            fetch_and_judge_cancellable(&plain_claim(&sources), &urls, &[], &local(), &cancelled);
        assert_eq!((ran, s.hits(), calls.get()), (Err(Cancelled), 1, 2));
    }

    #[test]
    fn a_cancel_before_git_asks_git_nothing_and_fetches_nothing() {
        let s = Server::start(|_| ok("text/plain", "the quote"));
        let url = s.url("/a");
        let sources = [(url.as_str(), "the quote")];
        let before = GIT_CALLS.load(Ordering::SeqCst);
        let ran = real_cancellable(&plain_claim(&sources), &local(), counted_git, &|| true);
        assert_eq!(
            (ran, GIT_CALLS.load(Ordering::SeqCst) - before, s.hits()),
            (Err(Cancelled), 0, 0)
        );
    }

    #[test]
    fn a_check_that_never_cancels_fetches_every_source() {
        let s = Server::start(|_| ok("text/plain", "the quote"));
        let sources = [("", "the quote"), ("", "the quote")];
        let urls: Vec<SourceUrl> = ["/a", "/b"]
            .iter()
            .map(|p| source_url(&s.url(p), Schemes::AllowHttp).unwrap())
            .collect();
        let ran =
            fetch_and_judge_cancellable(&plain_claim(&sources), &urls, &[], &local(), &|| false);
        assert_eq!((ran.map(|r| r.verdict.is_ok()), s.hits()), (Ok(true), 2));
    }

    #[test]
    fn a_github_match_prints_the_blob_url_with_its_lines() {
        let s = Server::start(|_| ok("text/plain; charset=utf-8", "one\ntwo three\nfour\nfive"));
        let u = github_at(&s);
        let (c, _) = check(&local(), &u, "three four");
        assert!(
            matches!(&c, Check::Found(Some(a)) if *a == format!("https://github.com/o/r/blob/{SHA}/src/x.rs#L2-L3"))
        );
        let (c, _) = check(&local(), &u, "five");
        assert!(matches!(&c, Check::Found(Some(a)) if a.ends_with("#L4")));
    }

    #[test]
    fn the_block_names_every_url_the_quote_and_the_result() {
        let s = Server::start(|r| match r.path.as_str() {
            "/moved" => status(302, &[("Location", "/docs")]),
            "/docs" => ok("text/html", "<p>over your quota</p>"),
            _ => status(404, &[]),
        });
        let header = nmax_core::report::header(
            "quota exhaustion is refused",
            "a toy page served in this test process",
            "any",
            &[],
        );
        let sources = [("", "plain words"), ("", "over your quota"), ("", "x")];
        let claim = Claim {
            id: "geo::limit",
            about: "cargo:geo",
            header: &header,
            sources: &sources,
            dir: Path::new("."),
        };
        let urls = vec![
            github_at(&s),
            source_url(&s.url("/moved"), Schemes::AllowHttp).unwrap(),
            source_url(&s.url("/gone"), Schemes::AllowHttp).unwrap(),
        ];
        let ran = fetch_and_judge(&claim, &urls, &[], &local());
        assert_eq!(
            ran.block.as_deref(),
            Some(
                format!(
                    "nmax: geo::limit: quota exhaustion is refused\n  \
                     scope: a toy page served in this test process\n  \
                     version: any\n  \
                     source 1: https://github.com/o/r/blob/{SHA}/src/x.rs\n    \
                     fetched as {}\n    \
                     quote: \"plain words\"\n    \
                     fetch failed at {}: status 404, not 200\n  \
                     source 2: {}\n    \
                     redirected to {}\n    \
                     quote: \"over your quota\"\n    \
                     found once\n  \
                     source 3: {}\n    \
                     quote: \"x\"\n    \
                     fetch failed at {}: status 404, not 200",
                    s.url(&format!("/o/r/{SHA}/src/x.rs")),
                    s.url(&format!("/o/r/{SHA}/src/x.rs")),
                    s.url("/moved"),
                    s.url("/docs"),
                    s.url("/gone"),
                    s.url("/gone"),
                )
                .as_str()
            )
        );
    }
}
