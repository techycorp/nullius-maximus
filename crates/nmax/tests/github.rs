//! nmax's own facts about GitHub, as nmax claims (Decision 28): what the
//! raw URL nmax derives from a blob URL answers, and one real source claim
//! end to end. Fast runs in `just check`; the real tier runs in `just real`.
//!
//! The file: tokio's `oneshot.rs` at a pinned commit, a small file in a
//! large, long-lived repo (the file of Decision 7's observation).

use std::sync::OnceLock;

use nmax::{asserting, claim, stand_in};
use nmax_core::quote::{FetchError, Schemes, Url, source_url};
use nmax_fetch::{Config, Fetcher, RawResponse};

const BLOB: &str = "https://github.com/tokio-rs/tokio/blob/d64421a1fcd56d17b6a6347935246fbd22052b74/tokio/src/sync/oneshot.rs";
const RAW: &str = "https://raw.githubusercontent.com/tokio-rs/tokio/d64421a1fcd56d17b6a6347935246fbd22052b74/tokio/src/sync/oneshot.rs";

/// Two lines of the file at their line numbers (1-based).
const LINES: [(usize, &str); 2] = [
    (
        7,
        "//! The `Sender` handle is used by the producer to send the value.",
    ),
    (622, "    pub fn send(mut self, t: T) -> Result<(), T> {"),
];

/// The web, as one GET with no redirect followed and no rule applied.
pub struct Web {
    answer: fn(&Url) -> Result<RawResponse, FetchError>,
}

fn real_answer(url: &Url) -> Result<RawResponse, FetchError> {
    static FETCHER: OnceLock<Fetcher> = OnceLock::new();
    FETCHER
        .get_or_init(|| Fetcher::new(Config::production()))
        .raw_response(url)
}

fn refused(_: &Url) -> Result<RawResponse, FetchError> {
    Err(FetchError::Connection("connection refused".into()))
}

nmax::interface! {
    WEB: Web,
    about = "github:raw",
    real = || Ok(Web { answer: real_answer }),
    unreachable = || Web { answer: refused },
}

fn response(status: u16, headers: &[(&str, &str)], body: Vec<u8>) -> RawResponse {
    RawResponse {
        status,
        headers: headers
            .iter()
            .map(|(k, v)| ((*k).into(), (*v).into()))
            .collect(),
        body,
    }
}

/// A stand-in for the file: [`LINES`] at their numbers, other lines filler.
fn file() -> String {
    let last = LINES.iter().map(|(n, _)| *n).max().unwrap_or(0) + 3;
    (1..=last)
        .map(|n| {
            LINES
                .iter()
                .find(|(m, _)| *m == n)
                .map_or_else(|| format!("// line {n}"), |(_, t)| (*t).to_owned())
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn as_observed(url: &Url) -> Result<RawResponse, FetchError> {
    Ok(if url.to_string() == RAW {
        response(
            200,
            &[("Content-Type", "text/plain; charset=utf-8")],
            file().into_bytes(),
        )
    } else {
        response(
            404,
            &[("Content-Type", "text/plain; charset=utf-8")],
            b"404: Not Found".to_vec(),
        )
    })
}

fn html(_: &Url) -> Result<RawResponse, FetchError> {
    let page = format!("<html><body><pre>{}</pre></body></html>", file());
    Ok(response(
        200,
        &[("Content-Type", "text/html; charset=utf-8")],
        page.into_bytes(),
    ))
}

fn not_found(_: &Url) -> Result<RawResponse, FetchError> {
    Ok(response(
        404,
        &[("Content-Type", "text/plain; charset=utf-8")],
        b"404: Not Found".to_vec(),
    ))
}

/// What `github.com/<o>/<r>/raw/<sha>/<path>` answers today: a redirect to
/// another host.
fn cross_origin(_: &Url) -> Result<RawResponse, FetchError> {
    Ok(response(302, &[("Location", RAW)], Vec::new()))
}

#[stand_in(WEB)]
fn github_as_observed() -> Web {
    Web {
        answer: as_observed,
    }
}

#[stand_in(WEB)]
fn raw_is_html() -> Web {
    Web { answer: html }
}

#[stand_in(WEB)]
fn raw_is_404() -> Web {
    Web { answer: not_found }
}

#[stand_in(WEB)]
fn raw_redirects_cross_origin() -> Web {
    Web {
        answer: cross_origin,
    }
}

/// The URL is derived at run time, so the faithful stand-in (which answers
/// only the raw path) also checks the rewrite. The request is outside
/// `asserting`: a connection failure is an error, not an assertion.
#[claim(WEB,
    statement = "the raw URL nmax derives from a GitHub blob URL at a full SHA answers 200, without a redirect, text/plain; charset=utf-8, with the file's content",
    scope = "one pinned file (tokio's oneshot.rs at d64421a), fetched with nmax-fetch's production config as the quote check fetches; other repositories and files are taken to answer alike",
    version = any,
    control = none,
    faithful = [github_as_observed],
    fails_if = [raw_is_html, raw_is_404, raw_redirects_cross_origin])]
fn raw_serves_the_file(web: &Web) {
    let url = source_url(BLOB, Schemes::HttpsOnly)
        .expect("a pinned blob URL")
        .fetch;
    let r = (web.answer)(&url).expect("an answer");
    asserting(|| {
        assert_eq!(r.status, 200);
        assert_eq!(r.header("location"), None);
        assert_eq!(r.header("content-type"), Some("text/plain; charset=utf-8"));
        let body = std::str::from_utf8(&r.body).expect("UTF-8");
        let lines: Vec<&str> = body.split('\n').collect();
        for (n, text) in LINES {
            assert_eq!(lines.get(n - 1).copied(), Some(text), "line {n}");
        }
    });
}

nmax::source!(
    oneshot_sender_doc,
    about = "github:tokio-rs/tokio",
    statement = "a tokio oneshot Sender is the producer's handle, and send takes it by value, so it sends at most once",
    scope = "tokio's source at one commit, quoted as an example of a code source claim; nmax runs no tokio",
    version = exact("d64421a1fcd56d17b6a6347935246fbd22052b74"),
    sources = [
        (
            url = "https://github.com/tokio-rs/tokio/blob/d64421a1fcd56d17b6a6347935246fbd22052b74/tokio/src/sync/oneshot.rs",
            quote = "The `Sender` handle is used by the producer to send the value."
        ),
        (
            url = "https://github.com/tokio-rs/tokio/blob/d64421a1fcd56d17b6a6347935246fbd22052b74/tokio/src/sync/oneshot.rs",
            quote = "pub fn send(mut self, t: T) -> Result<(), T> {"
        ),
    ]
);

/// The source claim's declaration, field by field.
#[test]
fn the_source_macro_builds_the_declaration() {
    let d = &oneshot_sender_doc::SOURCE;
    assert_eq!(d.id, "github::oneshot_sender_doc");
    assert_eq!(d.about, "github:tokio-rs/tokio");
    assert!(d.statement.starts_with("a tokio oneshot Sender"));
    assert!(d.scope.starts_with("tokio's source at one commit"));
    assert_eq!(
        d.version,
        r#"exact("d64421a1fcd56d17b6a6347935246fbd22052b74")"#
    );
    assert!(d.depends_on.is_empty());
    let pairs: Vec<(&str, &str)> = d.sources.iter().map(|s| (s.url, s.quote)).collect();
    assert_eq!(
        pairs,
        [
            (
                BLOB,
                "The `Sender` handle is used by the producer to send the value."
            ),
            (BLOB, "pub fn send(mut self, t: T) -> Result<(), T> {"),
        ]
    );
}
