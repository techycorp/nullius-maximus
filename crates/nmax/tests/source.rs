//! Source claims run against a local server: every source checked, one
//! `Real` row, each failing source named with its reason.

#[path = "../../nmax-fetch/tests/server/mod.rs"]
mod server;

use std::time::Duration;

use nmax::{
    Failure, Outcome, Reason, Red, RunId, Source, SourceDecl, SourceError, run_source_with,
};
use nmax_core::quote::{Schemes, UrlError};
use nmax_fetch::{Config, Fetcher};
use server::{Server, ok, status};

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

fn decl(sources: Vec<(String, &'static str)>) -> SourceDecl {
    SourceDecl {
        id: "tests::geo::over_query_limit",
        about: "cargo:googlemaps",
        statement: "quota exhaustion returns OVER_QUERY_LIMIT",
        scope: "a toy page served in this test process",
        version: "any",
        depends_on: &[],
        // In this repo, whose origin is not the local test server.
        dir: ".",
        sources: Box::leak(
            sources
                .into_iter()
                .map(|(url, quote)| Source {
                    url: leak(url),
                    quote,
                })
                .collect::<Vec<_>>()
                .into_boxed_slice(),
        ),
    }
}

/// The docs page every test fetches, and a page that names `<3.0` twice.
fn docs() -> Server {
    Server::start(|r| match r.path.as_str() {
        "/docs" => ok(
            "text/html; charset=utf-8",
            "<html><body><h1>Status codes</h1>\
             <p><code>OVER_QUERY_LIMIT</code> indicates that you are over your quota.</p>\
             <p>Supported: <b>&lt;3.0</b>.</p></body></html>",
        ),
        "/twice" => ok("text/plain", "requires <3.0; tested on <3.0"),
        "/moved" => status(302, &[("Location", "/login")]),
        "/login" => ok("text/html", "<p>Please sign in</p>"),
        _ => status(404, &[]),
    })
}

fn red(cause: Option<&str>, got: Option<Outcome>) -> Failure {
    Failure::Red(vec![Red {
        reason: Reason::Run {
            run: RunId::Real,
            clause: None,
            got,
        },
        got_shown: None,
        cause: cause.map(str::to_owned),
        at: None,
    }])
}

#[test]
fn every_quote_found_is_green() {
    let s = docs();
    let d = decl(vec![
        (
            s.url("/docs"),
            "OVER_QUERY_LIMIT indicates that you are over your quota.",
        ),
        (s.url("/docs"), "<3.0"),
    ]);
    assert_eq!(run_source_with(&d, &local(), nmax::git::system_git), Ok(()));
}

#[test]
fn two_quotes_on_one_url_fetch_it_once() {
    let s = docs();
    let d = decl(vec![
        (s.url("/docs"), "over your quota"),
        (s.url("/docs"), "Status codes"),
    ]);
    assert_eq!(run_source_with(&d, &local(), nmax::git::system_git), Ok(()));
    assert_eq!(s.hits(), 1);
}

#[test]
fn a_missing_quote_is_an_assertion_failure_naming_it() {
    let s = docs();
    let d = decl(vec![(s.url("/docs"), "under your quota")]);
    let cause = format!("{}: quote not found: \"under your quota\"", s.url("/docs"));
    assert_eq!(
        run_source_with(&d, &local(), nmax::git::system_git),
        Err(red(Some(&cause), Some(Outcome::AssertFail)))
    );
}

#[test]
fn a_quote_found_twice_is_an_assertion_failure() {
    let s = docs();
    let d = decl(vec![(s.url("/twice"), "<3.0")]);
    let cause = format!(
        "{}: quote found 2 times, not once: \"<3.0\"",
        s.url("/twice")
    );
    assert_eq!(
        run_source_with(&d, &local(), nmax::git::system_git),
        Err(red(Some(&cause), Some(Outcome::AssertFail)))
    );
}

#[test]
fn only_the_failing_source_is_named() {
    let s = docs();
    let d = decl(vec![
        (s.url("/docs"), "over your quota"),
        (s.url("/docs"), "under your quota"),
    ]);
    let cause = format!("{}: quote not found: \"under your quota\"", s.url("/docs"));
    assert_eq!(
        run_source_with(&d, &local(), nmax::git::system_git),
        Err(red(Some(&cause), Some(Outcome::AssertFail)))
    );
}

#[test]
fn every_failing_source_is_named() {
    let s = docs();
    let d = decl(vec![
        (s.url("/docs"), "under your quota"),
        (s.url("/docs"), "over your quota"),
        (s.url("/twice"), "<3.0"),
    ]);
    let cause = format!(
        "{}: quote not found: \"under your quota\"\n{}: quote found 2 times, not once: \"<3.0\"",
        s.url("/docs"),
        s.url("/twice")
    );
    assert_eq!(
        run_source_with(&d, &local(), nmax::git::system_git),
        Err(red(Some(&cause), Some(Outcome::AssertFail)))
    );
}

#[test]
fn a_fetch_failure_leaves_no_row_and_every_failure_is_named() {
    let s = docs();
    let d = decl(vec![
        (s.url("/docs"), "under your quota"),
        (s.url("/gone"), "anything"),
    ]);
    let cause = format!(
        "{}: quote not found: \"under your quota\"\n{}: fetch failed: status 404, not 200: \"anything\"",
        s.url("/docs"),
        s.url("/gone")
    );
    assert_eq!(
        run_source_with(&d, &local(), nmax::git::system_git),
        Err(red(Some(&cause), None))
    );
}

#[test]
fn a_redirect_is_named_in_the_failure() {
    let s = docs();
    let d = decl(vec![(s.url("/moved"), "over your quota")]);
    let cause = format!(
        "{}: quote not found (redirected to {}): \"over your quota\"",
        s.url("/moved"),
        s.url("/login")
    );
    assert_eq!(
        run_source_with(&d, &local(), nmax::git::system_git),
        Err(red(Some(&cause), Some(Outcome::AssertFail)))
    );
}

#[test]
fn bad_sources_fail_before_any_fetch() {
    let s = docs();
    let none = SourceDecl {
        sources: &[],
        ..decl(vec![])
    };
    assert_eq!(
        run_source_with(&none, &local(), nmax::git::system_git),
        Err(Failure::Source(vec![SourceError::NoSources]))
    );
    let empty = decl(vec![(s.url("/docs"), " \u{200B} ")]);
    assert_eq!(
        run_source_with(&empty, &local(), nmax::git::system_git),
        Err(Failure::Source(vec![SourceError::EmptyQuote { index: 0 }]))
    );
    let https_only = Fetcher::new(Config {
        proxy_from_env: false,
        ..Config::production()
    });
    let http = decl(vec![(s.url("/docs"), "over your quota")]);
    assert_eq!(
        run_source_with(&http, &https_only, nmax::git::system_git),
        Err(Failure::Source(vec![SourceError::Url {
            index: 0,
            error: UrlError::NotHttps
        }]))
    );
    assert_eq!(s.hits(), 0);
}

#[test]
fn a_red_with_several_failing_sources_prints_one_line_each() {
    let s = docs();
    let d = decl(vec![
        (s.url("/docs"), "under your quota"),
        (s.url("/twice"), "<3.0"),
    ]);
    let text = run_source_with(&d, &local(), nmax::git::system_git)
        .unwrap_err()
        .to_string();
    assert_eq!(
        text,
        format!(
            "the claim's evidence doesn't hold:\n  the real system: needs a pass, got an assertion failure:\n    {}: quote not found: \"under your quota\"\n    {}: quote found 2 times, not once: \"<3.0\"",
            s.url("/docs"),
            s.url("/twice")
        )
    );
    let none = SourceDecl {
        sources: &[],
        ..decl(vec![])
    };
    assert_eq!(
        run_source_with(&none, &local(), nmax::git::system_git)
            .unwrap_err()
            .to_string(),
        "the claim's sources break a rule:\n  a source claim needs at least one source"
    );
}
