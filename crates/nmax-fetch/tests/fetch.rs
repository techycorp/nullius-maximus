//! The fetcher against a local server: the request, redirects, the
//! response rules, the read timeout and the cache. Trusted base (Decision
//! 28): plain tests of the HTTP client under our policy.

use std::sync::{Arc, Barrier};
use std::thread;
use std::time::Duration;

use nmax_core::quote::{FetchError, Kind, Page, Schemes, Url};
use nmax_fetch::{Config, Fetcher};
use nmax_test_support::server::{Reply, Request, Server, ok, status};

fn local() -> Config {
    Config {
        read_timeout: Duration::from_secs(10),
        call_timeout: Duration::from_secs(20),
        max_body: 1000,
        proxy_from_env: false,
        schemes: Schemes::AllowHttp,
    }
}

fn url(s: &str) -> Url {
    Url::parse(s).unwrap()
}

fn fetch(server: &Server, path: &str) -> Result<Arc<Page>, FetchError> {
    Fetcher::new(local())
        .fetch(&url(&server.url(path)))
        .map_err(|f| f.error)
}

#[test]
fn plain_and_html_pages_are_fetched() {
    let s = Server::start(|r| match r.path.as_str() {
        "/p" => ok("text/plain; charset=utf-8", "plain words"),
        _ => ok("text/html", "<p>html words"),
    });
    let p = fetch(&s, "/p").unwrap();
    assert_eq!((p.kind, p.body.as_str()), (Kind::Plain, "plain words"));
    assert_eq!(p.url, url(&s.url("/p")));
    let h = fetch(&s, "/h").unwrap();
    assert_eq!((h.kind, h.body.as_str()), (Kind::Html, "<p>html words"));
}

#[test]
fn the_request_carries_the_pinned_headers() {
    let s = Server::start(|_| ok("text/plain", "x"));
    fetch(&s, "/").unwrap();
    let r = &s.requests()[0];
    assert_eq!(r.header("accept-language"), Some("en"));
    assert_eq!(r.header("accept-encoding"), Some("identity"));
    assert_eq!(
        r.header("user-agent"),
        Some(concat!("nullius-maximus/", env!("CARGO_PKG_VERSION")))
    );
}

#[test]
fn a_cookie_set_by_the_server_is_not_sent_back() {
    let s = Server::start(|r| match r.path.as_str() {
        "/set" => Reply::Answer {
            status: 200,
            headers: vec![
                ("Content-Type".into(), "text/plain".into()),
                ("Set-Cookie".into(), "session=1; Path=/".into()),
            ],
            body: b"x".to_vec(),
        },
        _ => ok("text/plain", "y"),
    });
    let f = Fetcher::new(local());
    f.fetch(&url(&s.url("/set"))).unwrap();
    f.fetch(&url(&s.url("/next"))).unwrap();
    let next = &s.requests()[1];
    assert_eq!(next.path, "/next");
    assert_eq!(next.header("cookie"), None);
}

#[test]
fn a_status_other_than_200_fails_with_it() {
    let s = Server::start(|r| match r.path.as_str() {
        "/404" => status(404, &[]),
        "/429" => status(429, &[]),
        _ => status(503, &[]),
    });
    assert_eq!(fetch(&s, "/404").unwrap_err(), FetchError::Status(404));
    assert_eq!(fetch(&s, "/429").unwrap_err(), FetchError::Status(429));
    assert_eq!(fetch(&s, "/x").unwrap_err(), FetchError::Status(503));
}

/// `/r/<n>` redirects to `/r/<n-1>`; `/r/0` answers.
fn chain(r: &Request) -> Reply {
    match r
        .path
        .strip_prefix("/r/")
        .and_then(|n| n.parse::<u32>().ok())
    {
        Some(0) => ok("text/plain", "the end"),
        Some(n) => status(302, &[("Location", &format!("/r/{}", n - 1))]),
        None => status(404, &[]),
    }
}

#[test]
fn five_same_origin_redirects_are_followed_and_six_refused() {
    let s = Server::start(chain);
    let five = Fetcher::new(local()).fetch(&url(&s.url("/r/5"))).unwrap();
    assert_eq!(
        (five.body.as_str(), five.url.path.as_str()),
        ("the end", "/r/0")
    );
    let six = Fetcher::new(local())
        .fetch(&url(&s.url("/r/6")))
        .unwrap_err();
    assert_eq!(six.error, FetchError::TooManyRedirects);
    assert_eq!(six.at, url(&s.url("/r/1")));
}

#[test]
fn a_redirect_to_another_origin_is_refused() {
    let other = Server::start(|_| ok("text/plain", "elsewhere"));
    let target = other.url("/x");
    let s = Server::start(move |_| status(301, &[("Location", &target)]));
    assert_eq!(
        fetch(&s, "/a").unwrap_err(),
        FetchError::CrossOrigin {
            from: Box::new(url(&s.url("/a"))),
            to: Box::new(url(&other.url("/x")))
        }
    );
    assert_eq!(other.hits(), 0);
}

#[test]
fn the_response_rules_apply() {
    let s = Server::start(|r| match r.path.as_str() {
        "/gzip" => Reply::Answer {
            status: 200,
            headers: vec![
                ("Content-Type".into(), "text/plain".into()),
                ("Content-Encoding".into(), "gzip".into()),
            ],
            body: b"x".to_vec(),
        },
        "/json" => ok("application/json", "{}"),
        "/latin1" => ok("text/plain; charset=iso-8859-1", "x"),
        "/meta" => ok("text/html", "<meta charset=shift_jis><p>x"),
        "/big" => ok("text/plain", &"x".repeat(1001)),
        "/fits" => ok("text/plain", &"x".repeat(1000)),
        _ => Reply::Answer {
            status: 200,
            headers: vec![("Content-Type".into(), "text/plain".into())],
            body: vec![b'a', 0xff],
        },
    });
    assert_eq!(
        fetch(&s, "/gzip").unwrap_err(),
        FetchError::ContentEncoding("gzip".into())
    );
    assert_eq!(
        fetch(&s, "/json").unwrap_err(),
        FetchError::ContentType("application/json".into())
    );
    assert_eq!(
        fetch(&s, "/latin1").unwrap_err(),
        FetchError::Charset("iso-8859-1".into())
    );
    assert_eq!(
        fetch(&s, "/meta").unwrap_err(),
        FetchError::MetaCharset("shift_jis".into())
    );
    assert_eq!(
        fetch(&s, "/big").unwrap_err(),
        FetchError::TooLarge { limit: 1000 }
    );
    assert!(fetch(&s, "/fits").is_ok());
    assert_eq!(fetch(&s, "/bad").unwrap_err(), FetchError::NotUtf8);
}

/// Asserts only which timeout ended the call, with no bound on how long
/// it took: without the read timeout, the 30 s call timeout would end it
/// with `Timeout`.
#[test]
fn a_server_that_never_answers_hits_the_read_timeout() {
    let s = Server::start(|_| Reply::Silent);
    let fetcher = Fetcher::new(Config {
        read_timeout: Duration::from_millis(200),
        call_timeout: Duration::from_secs(30),
        ..local()
    });
    let err = fetcher.fetch(&url(&s.url("/"))).unwrap_err();
    assert_eq!(err.error, FetchError::ReadTimeout);
}

/// Each hop waits 300 ms, so five redirects take at least 1.5 s: past a
/// 1 s budget for the whole fetch, though no single hop reaches it.
#[test]
fn the_call_timeout_covers_every_redirect() {
    let s = Server::start(|r| Reply::After(Duration::from_millis(300), Box::new(chain(r))));
    let fetcher = Fetcher::new(Config {
        read_timeout: Duration::from_secs(10),
        call_timeout: Duration::from_secs(1),
        ..local()
    });
    let err = fetcher.fetch(&url(&s.url("/r/5"))).unwrap_err();
    assert_eq!(err.error, FetchError::Timeout);
}

#[test]
fn a_raw_response_follows_no_redirect_and_applies_no_rule() {
    let s = Server::start(|_| status(302, &[("Location", "https://elsewhere.example/")]));
    let r = Fetcher::new(local())
        .raw_response(&url(&s.url("/")))
        .unwrap();
    assert_eq!(r.status, 302);
    assert_eq!(r.header("location"), Some("https://elsewhere.example/"));
}

#[test]
fn each_url_is_fetched_once_and_a_failure_is_kept() {
    let s = Server::start(|r| match r.path.as_str() {
        "/gone" => status(404, &[]),
        _ => ok("text/plain", "x"),
    });
    let f = Fetcher::new(local());
    let a = url(&s.url("/a"));
    assert!(f.fetch(&a).is_ok() && f.fetch(&a).is_ok());
    assert_eq!(s.hits(), 1);
    let gone = url(&s.url("/gone"));
    assert!(f.fetch(&gone).is_err() && f.fetch(&gone).is_err());
    assert_eq!(s.hits(), 2);
    f.fetch(&url(&s.url("/b"))).unwrap();
    assert_eq!(s.hits(), 3);
}

/// Catches a cache kept per thread. Once-only under contention rests on
/// `OnceLock` (trusted base): threads that don't overlap would pass even
/// a check-then-fetch race.
#[test]
fn threads_share_the_cache() {
    let s = Server::start(|_| ok("text/plain", "x"));
    let f = Arc::new(Fetcher::new(local()));
    let u = url(&s.url("/shared"));
    let barrier = Arc::new(Barrier::new(8));
    let handles: Vec<_> = (0..8)
        .map(|_| {
            let (f, u, b) = (Arc::clone(&f), u.clone(), Arc::clone(&barrier));
            thread::spawn(move || {
                b.wait();
                f.fetch(&u).is_ok()
            })
        })
        .collect();
    for h in handles {
        assert!(h.join().unwrap());
    }
    assert_eq!(s.hits(), 1);
}
