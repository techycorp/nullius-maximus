//! The fetch rules, pure (R4 plan): the request, the redirect rule and
//! what response is accepted. The HTTP calls live in `nmax-fetch`.

use std::fmt;

use super::url::{Url, UrlError};

/// Redirects followed, all within one origin.
pub const MAX_REDIRECTS: usize = 5;

/// Production's body limit.
pub const MAX_BODY: usize = 10 * 1024 * 1024;

/// The request headers, besides `Host`.
pub fn request_headers(version: &str) -> [(&'static str, String); 3] {
    [
        ("Accept-Language", "en".to_owned()),
        ("Accept-Encoding", "identity".to_owned()),
        ("User-Agent", format!("nullius-maximus/{version}")),
    ]
}

/// What a page is, for text extraction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Html,
    Plain,
}

/// An accepted page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    /// The URL it was served from, after redirects.
    pub url: Url,
    pub kind: Kind,
    pub body: String,
}

/// Why a fetch failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FetchError {
    /// Couldn't connect, or the connection broke.
    Connection(String),
    /// No data for longer than the read timeout.
    ReadTimeout,
    /// The whole fetch, redirects included, took longer than its timeout.
    Timeout,
    Status(u16),
    CrossOrigin {
        from: Box<Url>,
        to: Box<Url>,
    },
    TooManyRedirects,
    BadRedirect(String),
    ContentEncoding(String),
    ContentType(String),
    Charset(String),
    MetaCharset(String),
    TooLarge {
        limit: usize,
    },
    NotUtf8,
}

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Connection(why) => write!(f, "connection failed: {why}"),
            Self::ReadTimeout => f.write_str("timed out waiting for data"),
            Self::Timeout => f.write_str("timed out"),
            Self::Status(s) => write!(f, "status {s}, not 200"),
            Self::CrossOrigin { from, to } => {
                write!(f, "redirect to another origin refused: {from} -> {to}")
            }
            Self::TooManyRedirects => write!(f, "more than {MAX_REDIRECTS} redirects"),
            Self::BadRedirect(why) => write!(f, "bad redirect: {why}"),
            Self::ContentEncoding(e) => write!(f, "content encoding `{e}` refused"),
            Self::ContentType(t) => {
                write!(f, "content type `{t}`, not text/html or text/plain")
            }
            Self::Charset(c) => write!(f, "charset `{c}`, not UTF-8"),
            Self::MetaCharset(c) => write!(f, "the page declares charset `{c}`, not UTF-8"),
            Self::TooLarge { limit } => write!(f, "body larger than {limit} bytes"),
            Self::NotUtf8 => f.write_str("body is not valid UTF-8"),
        }
    }
}

/// A fetch failure and the URL it happened at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FetchFailure {
    pub at: Url,
    pub error: FetchError,
}

/// Whether `status` is a redirect nmax follows.
pub fn is_redirect(status: u16) -> bool {
    matches!(status, 301 | 302 | 303 | 307 | 308)
}

/// The next URL of a redirect: resolved, and refused unless it keeps the
/// origin (scheme, host, port).
pub fn next_hop(from: &Url, location: Option<&str>) -> Result<Url, FetchError> {
    let location = location.ok_or_else(|| FetchError::BadRedirect("no Location".into()))?;
    let to = from
        .join(location)
        .map_err(|e: UrlError| FetchError::BadRedirect(e.to_string()))?;
    if to.origin() != from.origin() {
        return Err(FetchError::CrossOrigin {
            from: Box::new(from.clone()),
            to: Box::new(to),
        });
    }
    Ok(to)
}

fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.trim())
}

fn is_utf8_label(label: &str) -> bool {
    matches!(label.to_ascii_lowercase().as_str(), "utf-8" | "utf8")
}

/// `charset=` in a header value or a `<meta>` tag: the label, unquoted.
fn charset_param(s: &str) -> Option<String> {
    let lower = s.to_ascii_lowercase();
    let at = lower.find("charset")?;
    let rest = lower[at + "charset".len()..].trim_start();
    let rest = rest.strip_prefix('=')?.trim_start();
    let rest = rest.trim_start_matches(['"', '\'']);
    let end = rest
        .find(|c: char| {
            c == '"' || c == '\'' || c == ';' || c == '>' || c.is_whitespace() || c == '/'
        })
        .unwrap_or(rest.len());
    let label = &rest[..end];
    (!label.is_empty()).then(|| label.to_owned())
}

/// A non-UTF-8 charset declared by the first `<meta>` tag in the first
/// 1024 bytes that declares one, by `charset` or by `http-equiv=
/// content-type` with a `content` charset (the HTML prescan, simplified:
/// comments skipped, other tags ignored).
fn meta_charset(body: &[u8]) -> Option<String> {
    let head = String::from_utf8_lossy(&body[..body.len().min(1024)]).to_ascii_lowercase();
    let mut rest = head.as_str();
    while let Some(i) = rest.find('<') {
        rest = &rest[i..];
        if let Some(after) = rest.strip_prefix("<!--") {
            rest = after.find("-->").map_or("", |e| &after[e + 3..]);
            continue;
        }
        let Some(after) = rest.strip_prefix("<meta") else {
            rest = &rest[1..];
            continue;
        };
        if !after.starts_with(|c: char| c.is_ascii_whitespace() || c == '/') {
            rest = after;
            continue;
        }
        let (attrs, next) = attributes(after);
        rest = next;
        let get = |name: &str| {
            attrs
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.as_str())
        };
        let label = match get("charset") {
            Some(c) => Some(c.trim().to_owned()),
            None if get("http-equiv").map(str::trim) == Some("content-type") => {
                get("content").and_then(charset_param)
            }
            None => None,
        };
        if let Some(label) = label {
            return (!is_utf8_label(&label)).then_some(label);
        }
    }
    None
}

/// A tag's attributes up to its `>`, and the text after it.
fn attributes(mut s: &str) -> (Vec<(String, String)>, &str) {
    let mut attrs = Vec::new();
    loop {
        s = s.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '/');
        if s.is_empty() {
            return (attrs, s);
        }
        if let Some(after) = s.strip_prefix('>') {
            return (attrs, after);
        }
        let end = s
            .find(|c: char| c.is_ascii_whitespace() || matches!(c, '=' | '>' | '/'))
            .unwrap_or(s.len())
            .max(1);
        let name = s[..end].to_owned();
        s = s[end..].trim_start_matches(|c: char| c.is_ascii_whitespace());
        let mut value = String::new();
        if let Some(after) = s.strip_prefix('=') {
            s = after.trim_start_matches(|c: char| c.is_ascii_whitespace());
            match s.chars().next() {
                Some(q @ ('"' | '\'')) => {
                    let body = &s[1..];
                    let close = body.find(q).unwrap_or(body.len());
                    value = body[..close].to_owned();
                    s = body.get(close + 1..).unwrap_or("");
                }
                _ => {
                    let end = s
                        .find(|c: char| c.is_ascii_whitespace() || c == '>')
                        .unwrap_or(s.len());
                    value = s[..end].to_owned();
                    s = &s[end..];
                }
            }
        }
        attrs.push((name, value));
    }
}

/// The response rules: status 200, no content encoding, `text/html` or
/// `text/plain` in UTF-8, at most `limit` bytes of valid UTF-8.
pub fn accept(
    url: &Url,
    status: u16,
    headers: &[(String, String)],
    body: Vec<u8>,
    limit: usize,
) -> Result<Page, FetchError> {
    if status != 200 {
        return Err(FetchError::Status(status));
    }
    if let Some(enc) = header(headers, "content-encoding")
        && !enc.eq_ignore_ascii_case("identity")
    {
        return Err(FetchError::ContentEncoding(enc.to_owned()));
    }
    let ctype = header(headers, "content-type").unwrap_or("");
    let media = ctype
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let kind = match media.as_str() {
        "text/html" => Kind::Html,
        "text/plain" => Kind::Plain,
        _ => return Err(FetchError::ContentType(ctype.to_owned())),
    };
    let declared = ctype
        .split_once(';')
        .and_then(|(_, params)| charset_param(params));
    if let Some(c) = &declared
        && !is_utf8_label(c)
    {
        return Err(FetchError::Charset(c.clone()));
    }
    if body.len() > limit {
        return Err(FetchError::TooLarge { limit });
    }
    if kind == Kind::Html
        && declared.is_none()
        && let Some(c) = meta_charset(&body)
    {
        return Err(FetchError::MetaCharset(c));
    }
    let body = String::from_utf8(body).map_err(|_| FetchError::NotUtf8)?;
    Ok(Page {
        url: url.clone(),
        kind,
        body,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    fn h(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).into(), (*v).into()))
            .collect()
    }

    fn ok(headers: &[(&str, &str)], body: &str) -> Result<Page, FetchError> {
        accept(&url("https://e.com/"), 200, &h(headers), body.into(), 100)
    }

    #[test]
    fn plain_and_html_in_utf8_are_accepted() {
        let p = ok(&[("Content-Type", "text/plain; charset=utf-8")], "x").unwrap();
        assert_eq!((p.kind, p.body.as_str()), (Kind::Plain, "x"));
        let p = ok(&[("content-type", "Text/HTML; Charset=\"UTF-8\"")], "<p>x").unwrap();
        assert_eq!(p.kind, Kind::Html);
        assert!(ok(&[("Content-Type", "text/html")], "<p>x").is_ok());
        assert!(
            ok(
                &[
                    ("Content-Encoding", "identity"),
                    ("Content-Type", "text/plain")
                ],
                "x"
            )
            .is_ok()
        );
    }

    #[test]
    fn a_status_other_than_200_is_refused() {
        for s in [201, 204, 304, 403, 404, 429, 500, 503] {
            assert_eq!(
                accept(&url("https://e.com/"), s, &[], vec![], 100),
                Err(FetchError::Status(s))
            );
        }
    }

    #[test]
    fn content_encoding_type_and_charset_are_checked() {
        assert_eq!(
            ok(
                &[("Content-Encoding", "gzip"), ("Content-Type", "text/plain")],
                "x"
            ),
            Err(FetchError::ContentEncoding("gzip".into()))
        );
        assert_eq!(
            ok(&[("Content-Type", "application/json")], "{}"),
            Err(FetchError::ContentType("application/json".into()))
        );
        assert_eq!(ok(&[], "x"), Err(FetchError::ContentType(String::new())));
        assert_eq!(
            ok(&[("Content-Type", "text/plain; charset=iso-8859-1")], "x"),
            Err(FetchError::Charset("iso-8859-1".into()))
        );
    }

    #[test]
    fn a_meta_charset_counts_only_without_a_header_charset() {
        let html = "<html><head><meta charset=\"windows-1252\"></head>x";
        assert_eq!(
            ok(&[("Content-Type", "text/html")], html),
            Err(FetchError::MetaCharset("windows-1252".into()))
        );
        let equiv = "<meta http-equiv=content-type content='text/html; charset=latin1'>";
        assert_eq!(
            ok(&[("Content-Type", "text/html")], equiv),
            Err(FetchError::MetaCharset("latin1".into()))
        );
        assert!(ok(&[("Content-Type", "text/html")], "<meta charset=utf-8>x").is_ok());
        assert!(ok(&[("Content-Type", "text/html; charset=utf-8")], html).is_ok());
    }

    #[test]
    fn only_a_declaration_counts_as_a_meta_charset() {
        let html = |s: &str| ok(&[("Content-Type", "text/html")], s);
        assert!(html("<meta name=description content=\"Set charset=latin1 in MySQL\">x").is_ok());
        assert!(html("<!-- <meta charset=latin1> --><meta charset=utf-8>x").is_ok());
        assert!(html("<meta charset=utf-8><meta charset=latin1>x").is_ok());
        assert!(html("<metadata charset=latin1>x").is_ok());
        assert!(html("<p>charset=latin1</p>").is_ok());
        assert_eq!(
            html("<meta name=x content=y><META CHARSET = 'Latin1' >x"),
            Err(FetchError::MetaCharset("latin1".into()))
        );
    }

    #[test]
    fn size_and_utf8_are_checked() {
        let big = "x".repeat(101);
        assert_eq!(
            ok(&[("Content-Type", "text/plain")], &big),
            Err(FetchError::TooLarge { limit: 100 })
        );
        assert!(ok(&[("Content-Type", "text/plain")], &"x".repeat(100)).is_ok());
        assert_eq!(
            accept(
                &url("https://e.com/"),
                200,
                &h(&[("Content-Type", "text/plain")]),
                vec![0xff, 0xfe],
                100
            ),
            Err(FetchError::NotUtf8)
        );
    }

    #[test]
    fn redirects_keep_the_origin() {
        let from = url("https://e.com/a/b");
        assert_eq!(next_hop(&from, Some("/c")), Ok(url("https://e.com/c")));
        assert_eq!(
            next_hop(&from, Some("https://E.com:443/d")),
            Ok(url("https://e.com/d"))
        );
        for other in [
            "https://raw.e.com/c",
            "http://e.com/c",
            "https://e.com:8443/c",
        ] {
            assert_eq!(
                next_hop(&from, Some(other)),
                Err(FetchError::CrossOrigin {
                    from: Box::new(from.clone()),
                    to: Box::new(url(other))
                })
            );
        }
        assert!(matches!(
            next_hop(&from, None),
            Err(FetchError::BadRedirect(_))
        ));
        assert!(matches!(
            next_hop(&from, Some("ftp://e.com/x")),
            Err(FetchError::BadRedirect(_))
        ));
    }

    #[test]
    fn the_request_pins_language_encoding_and_agent() {
        let hs = request_headers("1.2.3");
        assert_eq!(hs[0], ("Accept-Language", "en".to_owned()));
        assert_eq!(hs[1], ("Accept-Encoding", "identity".to_owned()));
        assert_eq!(hs[2], ("User-Agent", "nullius-maximus/1.2.3".to_owned()));
    }
}
