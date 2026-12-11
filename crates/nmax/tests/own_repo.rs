//! Decision 32: a source into the claim's own repo is refused, in the fast
//! tier (Q62 b) and before any fetch in the real tier; a redirect into it
//! is red. The own repo is a temp git repository whose `origin` is the
//! local test server, made with the git CLI (the claims in `git.rs` record
//! the git behaviour this relies on).

#[path = "../../nmax-fetch/tests/server/mod.rs"]
mod server;
mod tempgit;

use std::time::Duration;

use nmax::{Failure, Source, SourceDecl, SourceError, run_source_fast_with, run_source_with};
use nmax_core::quote::Schemes;
use nmax_fetch::{Config, Fetcher};
use server::{Server, ok, status};
use tempgit::{Temp, command, git};

fn local() -> Fetcher {
    Fetcher::new(Config {
        read_timeout: Duration::from_secs(10),
        call_timeout: Duration::from_secs(20),
        max_body: 100_000,
        proxy_from_env: false,
        schemes: Schemes::AllowHttp,
    })
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// A repository whose `origin` is `origin`, with a crate directory in it.
fn repo(origin: &str) -> (Temp, &'static str) {
    let t = Temp::new();
    git(&t.0, &["init", "-q"]);
    git(&t.0, &["remote", "add", "origin", origin]);
    let krate = t.0.join("crates").join("x");
    std::fs::create_dir_all(&krate).expect("crate dir");
    let dir = leak(krate.to_str().expect("utf-8 path").to_owned());
    (t, dir)
}

fn decl(dir: &'static str, urls: Vec<String>) -> SourceDecl {
    SourceDecl {
        id: "tests::own::claim",
        about: "toy:docs",
        statement: "the page says so",
        scope: "a toy page served in this test process",
        version: "any",
        depends_on: &[],
        sources: Box::leak(
            urls.into_iter()
                .map(|url| Source {
                    url: leak(url),
                    quote: "the words",
                })
                .collect::<Vec<_>>()
                .into_boxed_slice(),
        ),
        dir,
    }
}

fn site() -> Server {
    Server::start(|r| match r.path.as_str() {
        "/o/r/docs" | "/other/docs" => ok("text/plain", "the words"),
        "/other/moved" => status(302, &[("Location", "/o/r/docs")]),
        _ => status(404, &[]),
    })
}

/// Control: the same source from a repository whose origin is elsewhere is
/// fetched and green, so the refusal below is the own-repo rule's.
#[test]
fn a_source_into_the_own_repo_is_refused_before_any_fetch() {
    let s = site();
    let (_elsewhere, other_dir) = repo("https://example.com/someone/else.git");
    let green = decl(other_dir, vec![s.url("/o/r/docs")]);
    assert_eq!(run_source_with(&green, &local(), command), Ok(()));
    assert_eq!(s.hits(), 1);

    let (_t, dir) = repo(&s.url("/o/r.git"));
    let own = decl(dir, vec![s.url("/other/docs"), s.url("/o/r/docs")]);
    let err = run_source_with(&own, &local(), command).unwrap_err();
    assert!(
        matches!(&err, Failure::Source(e) if matches!(e[..], [SourceError::OwnRepo { index: 1, .. }])),
        "{err}"
    );
    assert!(
        err.to_string()
            .contains("source 2 points into this claim's own repo (127.0.0.1/o/r)"),
        "{err}"
    );
    assert_eq!(s.hits(), 1, "nothing more was fetched");
}

#[test]
fn the_fast_tier_refuses_it_without_the_network() {
    let (_t, dir) = repo("git@github.com:o/r.git");
    let sha = "d64421a1fcd56d17b6a6347935246fbd22052b74";
    let own = decl(dir, vec![format!("https://github.com/o/r/blob/{sha}/x.rs")]);
    let err = run_source_fast_with(&own, command).unwrap_err();
    assert!(
        matches!(&err, Failure::Source(e) if matches!(e[..], [SourceError::OwnRepo { index: 0, .. }])),
        "{err}"
    );
    let elsewhere = decl(
        dir,
        vec![format!("https://github.com/o/r2/blob/{sha}/x.rs")],
    );
    assert_eq!(run_source_fast_with(&elsewhere, command), Ok(()));
}

/// Control: the same source is refused from a repository whose origin is
/// `github.com/o/r`, so git runs and the green below is "no repository".
#[test]
fn no_repository_refuses_nothing() {
    let sha = "d64421a1fcd56d17b6a6347935246fbd22052b74";
    let url = format!("https://github.com/o/r/blob/{sha}/x.rs");
    let (_r, in_repo) = repo("https://github.com/o/r.git");
    assert!(run_source_fast_with(&decl(in_repo, vec![url.clone()]), command).is_err());
    let t = Temp::new();
    let dir = leak(t.0.to_str().expect("utf-8 path").to_owned());
    assert_eq!(run_source_fast_with(&decl(dir, vec![url]), command), Ok(()));
}

/// The push URL counts: origin fetches from elsewhere, pushes to `o/r`.
#[test]
fn the_push_url_is_the_own_repo_too() {
    let sha = "d64421a1fcd56d17b6a6347935246fbd22052b74";
    let (t, dir) = repo("https://example.com/upstream/r.git");
    git(
        &t.0,
        &["config", "remote.origin.pushurl", "git@github.com:o/r.git"],
    );
    let own = decl(dir, vec![format!("https://github.com/o/r/blob/{sha}/x.rs")]);
    let err = run_source_fast_with(&own, command).unwrap_err();
    assert!(
        matches!(&err, Failure::Source(e) if matches!(e[..], [SourceError::OwnRepo { index: 0, .. }])),
        "{err}"
    );
}

/// git fails for a reason other than "no repository" or "no origin" (here
/// a config file it can't parse): the rule can't run, so the claim is red,
/// in both tiers, and nothing is fetched.
#[test]
fn a_git_failure_is_red_not_a_pass() {
    let s = site();
    let (t, dir) = repo("https://example.com/o/r.git");
    std::fs::write(t.0.join(".git").join("config"), "[broken").expect("config");
    let fast = decl(dir, vec!["https://example.org/docs".to_owned()]);
    let real_tier = decl(dir, vec![s.url("/other/docs")]);
    for err in [
        run_source_fast_with(&fast, command).unwrap_err(),
        run_source_with(&real_tier, &local(), command).unwrap_err(),
    ] {
        assert!(
            matches!(&err, Failure::Source(e) if matches!(e[..], [SourceError::OwnRepoUnknown { .. }])),
            "{err}"
        );
        let text = err.to_string();
        assert!(
            text.contains("can't tell this claim's own repo") && text.contains("exit 128"),
            "{text}"
        );
    }
    assert_eq!(s.hits(), 0);
}

#[test]
fn a_redirect_into_the_own_repo_is_red() {
    let s = site();
    let (_t, dir) = repo(&s.url("/o/r"));
    let d = decl(dir, vec![s.url("/other/moved")]);
    let err = run_source_with(&d, &local(), command)
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("/other/moved: redirected into this claim's own repo (127.0.0.1/o/r)"),
        "{err}"
    );
}
