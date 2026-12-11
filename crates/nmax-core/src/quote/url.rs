//! URLs: a small parser for the forms a source cites, and the code-host
//! rules (Decision 7, R4 plan): GitHub blob URLs rewritten to raw, code
//! URLs pinned to a full commit SHA.

use std::fmt;

/// `http` or `https`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scheme {
    Http,
    Https,
}

impl Scheme {
    fn default_port(self) -> u16 {
        match self {
            Self::Http => 80,
            Self::Https => 443,
        }
    }
}

/// An absolute `http(s)` URL without user info or fragment. Non-ASCII
/// characters in the path and query are percent-encoded as UTF-8.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Url {
    pub scheme: Scheme,
    /// Lowercased, without a trailing `.`; an IPv6 literal keeps its
    /// brackets.
    pub host: String,
    /// `None` when the URL gives none, or gives the scheme's default.
    pub port: Option<u16>,
    /// Starts with `/`.
    pub path: String,
    pub query: Option<String>,
}

/// Why a URL is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UrlError {
    /// Not an absolute `http://` or `https://` URL, or malformed.
    Malformed(String),
    /// A source must be `https` (the fetch layer alone takes `http`).
    NotHttps,
    /// A code-host file URL not pinned to a full 40-hex commit SHA.
    NotPinned,
    /// A GitHub file form other than `blob` (`raw`, `tree`, `blame`).
    GitHubForm(String),
    /// A query on a GitHub file URL.
    GitHubQuery,
}

impl fmt::Display for UrlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(why) => write!(f, "not a URL nmax can fetch: {why}"),
            Self::NotHttps => f.write_str("a source URL must be https"),
            Self::NotPinned => f.write_str("a code URL must be pinned to a full 40-hex commit SHA"),
            Self::GitHubForm(form) => write!(
                f,
                "a GitHub `{form}` URL: cite the file's `blob/<sha>` URL or its raw.githubusercontent.com URL"
            ),
            Self::GitHubQuery => f.write_str("a GitHub file URL can't carry a query"),
        }
    }
}

fn malformed(why: &str) -> UrlError {
    UrlError::Malformed(why.to_owned())
}

impl Url {
    /// Parses an absolute `http(s)` URL; the fragment is dropped. Dot
    /// segments are kept as written (see [`Url::join`] and [`source_url`]).
    pub fn parse(s: &str) -> Result<Self, UrlError> {
        if s.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(malformed("contains whitespace or a control character"));
        }
        let (scheme, rest) = match s.split_once("://") {
            Some((sc, rest)) if sc.eq_ignore_ascii_case("https") => (Scheme::Https, rest),
            Some((sc, rest)) if sc.eq_ignore_ascii_case("http") => (Scheme::Http, rest),
            _ => return Err(malformed("not an absolute http:// or https:// URL")),
        };
        let rest = rest.split_once('#').map_or(rest, |(before, _)| before);
        let end = rest.find(['/', '?']).unwrap_or(rest.len());
        let (authority, tail) = rest.split_at(end);
        if authority.contains('@') {
            return Err(malformed("user info in the URL"));
        }
        let (host, port) = split_port(authority)?;
        let host = host.strip_suffix('.').unwrap_or(host);
        if host.is_empty() {
            return Err(malformed("no host"));
        }
        if !host.starts_with('[') && host.contains(':') {
            return Err(malformed("bad port"));
        }
        let (path, query) = match tail.split_once('?') {
            Some((p, q)) => (p, Some(encode(q))),
            None => (tail, None),
        };
        let path = if path.is_empty() { "/" } else { path };
        Ok(Self {
            scheme,
            host: host.to_ascii_lowercase(),
            port: port.filter(|p| *p != scheme.default_port()),
            path: encode(path),
            query,
        })
    }

    /// Scheme, host and port, default ports filled in.
    pub fn origin(&self) -> (Scheme, &str, u16) {
        (
            self.scheme,
            &self.host,
            self.port.unwrap_or(self.scheme.default_port()),
        )
    }

    /// Resolves a redirect's `Location` against this URL (RFC 3986 5.2):
    /// dot segments removed, the fragment dropped.
    pub fn join(&self, location: &str) -> Result<Self, UrlError> {
        let location = location.trim();
        let location = location.split_once('#').map_or(location, |(l, _)| l);
        let mut url = if has_scheme(location) {
            Self::parse(location)?
        } else if let Some(rest) = location.strip_prefix("//") {
            Self::parse(&format!("{}://{rest}", self.scheme.name()))?
        } else {
            let base = format!("{}://{}", self.scheme.name(), self.authority());
            let (path, query) = match location.split_once('?') {
                Some((p, q)) => (p, Some(q)),
                None => (location, None),
            };
            let path = if path.is_empty() {
                self.path.clone()
            } else if path.starts_with('/') {
                path.to_owned()
            } else {
                format!("{}{path}", &self.path[..=self.path.rfind('/').unwrap_or(0)])
            };
            let query = match query {
                Some(q) => format!("?{q}"),
                None if location.is_empty() => self
                    .query
                    .as_ref()
                    .map_or(String::new(), |q| format!("?{q}")),
                None => String::new(),
            };
            Self::parse(&format!("{base}{path}{query}"))?
        };
        url.path = remove_dot_segments(&url.path);
        Ok(url)
    }

    /// Whether a path segment is `.` or `..`, also percent-encoded.
    fn has_dot_segment(&self) -> bool {
        self.path.split('/').any(|seg| {
            let seg = seg.to_ascii_lowercase().replace("%2e", ".");
            seg == "." || seg == ".."
        })
    }

    fn authority(&self) -> String {
        match self.port {
            Some(p) => format!("{}:{p}", self.host),
            None => self.host.clone(),
        }
    }

    fn segments(&self) -> Vec<&str> {
        self.path.split('/').filter(|s| !s.is_empty()).collect()
    }
}

impl Scheme {
    fn name(self) -> &'static str {
        match self {
            Self::Http => "http",
            Self::Https => "https",
        }
    }
}

/// `scheme:` at the start (RFC 3986: a letter, then letters, digits, `+`,
/// `-`, `.`).
fn has_scheme(s: &str) -> bool {
    let Some((scheme, _)) = s.split_once(':') else {
        return false;
    };
    let mut chars = scheme.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

/// RFC 3986 5.2.4, on a path that starts with `/`.
fn remove_dot_segments(path: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    let segs: Vec<&str> = path.split('/').skip(1).collect();
    for (i, seg) in segs.iter().enumerate() {
        let last = i + 1 == segs.len();
        match *seg {
            "." => {
                if last {
                    out.push("");
                }
            }
            ".." => {
                out.pop();
                if last {
                    out.push("");
                }
            }
            s => out.push(s),
        }
    }
    format!("/{}", out.join("/"))
}

/// Percent-encodes every non-ASCII character as its UTF-8 bytes.
fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_ascii() {
            out.push(c);
        } else {
            let mut buf = [0; 4];
            for b in c.encode_utf8(&mut buf).bytes() {
                out.push_str(&format!("%{b:02X}"));
            }
        }
    }
    out
}

fn split_port(authority: &str) -> Result<(&str, Option<u16>), UrlError> {
    let (host, port) = if let Some(rest) = authority.strip_prefix('[') {
        let close = rest
            .find(']')
            .ok_or_else(|| malformed("unclosed IPv6 host"))?;
        let host = &authority[..close + 2];
        match &rest[close + 1..] {
            "" => (host, None),
            p => (
                host,
                Some(p.strip_prefix(':').ok_or_else(|| malformed("bad port"))?),
            ),
        }
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (authority, None),
        }
    };
    let port = match port {
        None | Some("") => None,
        Some(p) => Some(p.parse::<u16>().map_err(|_| malformed("bad port"))?),
    };
    Ok((host, port))
}

impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}://{}{}",
            self.scheme.name(),
            self.authority(),
            self.path
        )?;
        if let Some(q) = &self.query {
            write!(f, "?{q}")?;
        }
        Ok(())
    }
}

/// A GitHub file at a commit: what the line anchor is built from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitHubFile {
    pub owner: String,
    pub repo: String,
    pub sha: String,
    /// The file's path in the repo, without a leading `/`.
    pub path: String,
}

impl GitHubFile {
    /// `https://github.com/<o>/<r>/blob/<sha>/<path>#L<first>-L<last>`.
    pub fn blob_lines(&self, first: usize, last: usize) -> String {
        let anchor = if first == last {
            format!("#L{first}")
        } else {
            format!("#L{first}-L{last}")
        };
        format!(
            "https://github.com/{}/{}/blob/{}/{}{anchor}",
            self.owner, self.repo, self.sha, self.path
        )
    }
}

/// A source's URL: as written, and the URL nmax fetches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceUrl {
    pub written: String,
    pub fetch: Url,
    /// Set for a GitHub file, for the line anchor.
    pub github: Option<GitHubFile>,
}

/// Whether `http` is allowed: never in declarations; the local test server
/// needs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Schemes {
    HttpsOnly,
    AllowHttp,
}

fn is_sha(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Whether a gitlab.com, codeberg.org or bitbucket.org URL names a file or
/// tree at a full SHA, when it names one at all (Q51 a: these are not
/// rewritten).
fn pinned_elsewhere(host: &str, segs: &[&str]) -> Result<(), UrlError> {
    let pinned = match host {
        // `/<group>/…/<project>/-/<form>/<ref>/…`
        "gitlab.com" => match segs.iter().position(|s| *s == "-") {
            Some(i) => match &segs[i + 1..] {
                [form, rest @ ..] if matches!(*form, "blob" | "raw" | "blame" | "tree") => {
                    rest.first().is_some_and(|r| is_sha(r))
                }
                _ => true,
            },
            None => true,
        },
        // `/<o>/<r>/{src,raw,blame}/{commit,branch,tag}/<ref>/…`, or the
        // ref straight after the form
        "codeberg.org" => match segs {
            [_, _, "src" | "raw" | "blame", rest @ ..] => match rest {
                ["commit", sha, ..] => is_sha(sha),
                [sha, ..] => is_sha(sha),
                [] => false,
            },
            _ => true,
        },
        // `/<o>/<r>/{src,raw,annotate}/<ref>/…`
        "bitbucket.org" => match segs {
            [_, _, "src" | "raw" | "annotate", rest @ ..] => {
                rest.first().is_some_and(|r| is_sha(r))
            }
            _ => true,
        },
        _ => true,
    };
    if pinned {
        Ok(())
    } else {
        Err(UrlError::NotPinned)
    }
}

/// Applies the URL rules to a source's URL.
pub fn source_url(written: &str, schemes: Schemes) -> Result<SourceUrl, UrlError> {
    let url = Url::parse(written)?;
    if url.scheme == Scheme::Http && schemes == Schemes::HttpsOnly {
        return Err(UrlError::NotHttps);
    }
    if url.has_dot_segment() {
        return Err(malformed("a `.` or `..` path segment"));
    }
    let segs = url.segments();
    let host = url.host.strip_prefix("www.").unwrap_or(&url.host);
    let github = match host {
        "github.com" => match segs.as_slice() {
            [o, r, "blob", sha, path @ ..] if !path.is_empty() => {
                if url.query.is_some() {
                    return Err(UrlError::GitHubQuery);
                }
                if !is_sha(sha) {
                    return Err(UrlError::NotPinned);
                }
                Some(file(o, r, sha, path))
            }
            [_, _, "blob", sha, ..] if is_sha(sha) => {
                return Err(malformed("a GitHub blob URL without a file path"));
            }
            [_, _, "blob", ..] => return Err(UrlError::NotPinned),
            [_, _, form @ ("raw" | "tree" | "blame"), ..] => {
                return Err(UrlError::GitHubForm((*form).to_owned()));
            }
            _ => None,
        },
        "raw.githubusercontent.com" => {
            if url.query.is_some() {
                return Err(UrlError::GitHubQuery);
            }
            match segs.as_slice() {
                [o, r, sha, path @ ..] if is_sha(sha) && !path.is_empty() => {
                    Some(file(o, r, sha, path))
                }
                _ => return Err(UrlError::NotPinned),
            }
        }
        host => {
            pinned_elsewhere(host, &segs)?;
            None
        }
    };
    let fetch = match &github {
        Some(g) => Url {
            scheme: Scheme::Https,
            host: "raw.githubusercontent.com".to_owned(),
            port: None,
            path: format!("/{}/{}/{}/{}", g.owner, g.repo, g.sha, g.path),
            query: None,
        },
        None => url,
    };
    Ok(SourceUrl {
        written: written.to_owned(),
        fetch,
        github,
    })
}

fn file(owner: &str, repo: &str, sha: &str, path: &[&str]) -> GitHubFile {
    GitHubFile {
        owner: owner.to_owned(),
        repo: repo.to_owned(),
        sha: sha.to_owned(),
        path: path.join("/"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "d64421a1fcd56d17b6a6347935246fbd22052b74";

    fn fetched(s: &str) -> String {
        source_url(s, Schemes::HttpsOnly).unwrap().fetch.to_string()
    }

    fn refused(s: &str) -> UrlError {
        source_url(s, Schemes::HttpsOnly).unwrap_err()
    }

    #[test]
    fn a_blob_url_is_rewritten_to_raw() {
        let blob = format!("https://github.com/tokio-rs/tokio/blob/{SHA}/tokio/src/lib.rs");
        assert_eq!(
            fetched(&blob),
            format!("https://raw.githubusercontent.com/tokio-rs/tokio/{SHA}/tokio/src/lib.rs")
        );
    }

    #[test]
    fn a_blob_urls_fragment_is_dropped_and_its_file_kept() {
        let s = source_url(
            &format!("https://github.com/o/r/blob/{SHA}/a/b.rs#L3-L9"),
            Schemes::HttpsOnly,
        )
        .unwrap();
        assert_eq!(
            s.fetch.to_string(),
            format!("https://raw.githubusercontent.com/o/r/{SHA}/a/b.rs")
        );
        assert_eq!(
            s.github.unwrap().blob_lines(3, 4),
            format!("https://github.com/o/r/blob/{SHA}/a/b.rs#L3-L4")
        );
    }

    #[test]
    fn a_raw_url_at_a_sha_is_taken_as_is() {
        let raw = format!("https://raw.githubusercontent.com/o/r/{SHA}/x.md");
        assert_eq!(fetched(&raw), raw);
    }

    #[test]
    fn github_file_urls_not_pinned_or_not_blob_are_refused() {
        assert_eq!(
            refused("https://github.com/o/r/blob/main/x.rs"),
            UrlError::NotPinned
        );
        assert_eq!(
            refused("https://github.com/o/r/blob/d64421a1/x.rs"),
            UrlError::NotPinned
        );
        assert_eq!(
            refused("https://raw.githubusercontent.com/o/r/main/x.rs"),
            UrlError::NotPinned
        );
        assert_eq!(
            refused("https://raw.githubusercontent.com/o/r/refs/heads/main/x.rs"),
            UrlError::NotPinned
        );
        assert_eq!(
            refused(&format!("https://github.com/o/r/raw/{SHA}/x.rs")),
            UrlError::GitHubForm("raw".into())
        );
        assert_eq!(
            refused(&format!("https://github.com/o/r/tree/{SHA}/src")),
            UrlError::GitHubForm("tree".into())
        );
        assert_eq!(
            refused(&format!("https://github.com/o/r/blob/{SHA}/x.rs?plain=1")),
            UrlError::GitHubQuery
        );
        assert_eq!(
            refused("https://github.com/o/r/blob/main"),
            UrlError::NotPinned
        );
        assert!(matches!(
            refused(&format!("https://github.com/o/r/blob/{SHA}/")),
            UrlError::Malformed(_)
        ));
    }

    #[test]
    fn www_and_a_trailing_dot_get_the_github_rules() {
        assert_eq!(
            refused("https://www.github.com/o/r/blob/main/x.rs"),
            UrlError::NotPinned
        );
        assert_eq!(
            refused("https://github.com./o/r/blob/main/x.rs"),
            UrlError::NotPinned
        );
        assert_eq!(
            fetched(&format!("https://www.github.com/o/r/blob/{SHA}/x.rs")),
            format!("https://raw.githubusercontent.com/o/r/{SHA}/x.rs")
        );
    }

    /// GitHub answers a raw URL with `..` segments by redirecting to the
    /// resolved path (seen in review, 2026-12-05): a pinned prefix
    /// followed by `../` would reach any branch.
    #[test]
    fn dot_segments_are_refused_in_sources() {
        for bad in [
            format!("https://raw.githubusercontent.com/o/r/{SHA}/../../../o/r/main/x.md"),
            format!("https://github.com/o/r/blob/{SHA}/../main/x.md"),
            format!("https://github.com/o/r/blob/{SHA}/%2E%2e/x.md"),
            "https://docs.example.com/a/./b".to_owned(),
        ] {
            assert!(
                matches!(refused(&bad), UrlError::Malformed(_)),
                "{bad} should be refused"
            );
        }
        assert!(source_url("https://docs.example.com/a/..b/c", Schemes::HttpsOnly).is_ok());
    }

    #[test]
    fn other_github_pages_are_fetched_as_written() {
        assert_eq!(
            fetched("https://github.com/o/r/issues/12?x=1"),
            "https://github.com/o/r/issues/12?x=1"
        );
    }

    #[test]
    fn known_code_hosts_need_a_sha_but_are_not_rewritten() {
        assert_eq!(
            refused("https://gitlab.com/o/r/-/blob/main/x.rs"),
            UrlError::NotPinned
        );
        assert_eq!(
            refused("https://codeberg.org/o/r/src/branch/main/x.rs"),
            UrlError::NotPinned
        );
        for unpinned in [
            "https://gitlab.com/o/r/-/blame/main/x.rs",
            "https://gitlab.com/o/r/-/tree/main/src",
            "https://gitlab.com/g/sub/r/-/raw/main/x.rs",
            "https://codeberg.org/o/r/src/commit/abc/x.rs",
            "https://codeberg.org/o/r/raw/branch/main/x.rs",
            "https://bitbucket.org/o/r/src/main/x.rs",
            "https://bitbucket.org/o/r/raw/main/x.rs",
        ] {
            assert_eq!(refused(unpinned), UrlError::NotPinned, "{unpinned}");
        }
        for pinned in [
            format!("https://gitlab.com/o/r/-/raw/{SHA}/x.rs"),
            format!("https://gitlab.com/g/sub/r/-/blob/{SHA}/x.rs"),
            format!("https://codeberg.org/o/r/src/commit/{SHA}/x.rs"),
            format!("https://bitbucket.org/o/r/src/{SHA}/x.rs"),
            "https://gitlab.com/o/r/-/issues/3".to_owned(),
            "https://gitlab.com/o/src/-/issues/3".to_owned(),
            "https://codeberg.org/o/r/issues/3".to_owned(),
        ] {
            assert_eq!(fetched(&pinned), pinned);
        }
    }

    #[test]
    fn unknown_hosts_are_fetched_as_written_without_the_fragment() {
        assert_eq!(
            fetched("https://Docs.Example.com/a/b?lang=en#part"),
            "https://docs.example.com/a/b?lang=en"
        );
        assert_eq!(fetched("https://example.com"), "https://example.com/");
    }

    #[test]
    fn http_is_refused_in_sources_unless_allowed() {
        assert_eq!(refused("http://example.com/x"), UrlError::NotHttps);
        assert!(source_url("http://127.0.0.1:8080/x", Schemes::AllowHttp).is_ok());
    }

    #[test]
    fn malformed_urls_are_refused() {
        for bad in [
            "example.com/x",
            "ftp://example.com/x",
            "https://",
            "https://a b.com/",
            "https://user@example.com/",
            "https://example.com:99999/",
            "https://[::1/",
            "https://e.com:80:90/",
        ] {
            assert!(
                matches!(refused(bad), UrlError::Malformed(_)),
                "{bad} should be malformed"
            );
        }
    }

    #[test]
    fn origins_compare_with_default_ports_filled_in() {
        let a = Url::parse("https://example.com/a").unwrap();
        let b = Url::parse("https://EXAMPLE.com:443/b").unwrap();
        let c = Url::parse("https://example.com:8443/b").unwrap();
        let d = Url::parse("http://example.com/b").unwrap();
        assert_eq!(a.origin(), b.origin());
        assert_ne!(a.origin(), c.origin());
        assert_ne!(a.origin(), d.origin());
        assert_eq!(b.to_string(), "https://example.com/b");
        let v6 = Url::parse("http://[::1]:8080/x").unwrap();
        assert_eq!(v6.origin(), (Scheme::Http, "[::1]", 8080));
    }

    #[test]
    fn redirect_locations_resolve_against_the_url() {
        let base = Url::parse("https://example.com:8443/docs/a/page?x=1").unwrap();
        let j = |l: &str| base.join(l).unwrap().to_string();
        assert_eq!(j("https://other.org/z"), "https://other.org/z");
        assert_eq!(j("//other.org/z"), "https://other.org/z");
        assert_eq!(j("/root"), "https://example.com:8443/root");
        assert_eq!(j("sibling"), "https://example.com:8443/docs/a/sibling");
        assert_eq!(j("?y=2"), "https://example.com:8443/docs/a/page?y=2");
        assert_eq!(
            j("/login?next=https://other.org/a"),
            "https://example.com:8443/login?next=https://other.org/a"
        );
        assert_eq!(j("#top"), "https://example.com:8443/docs/a/page?x=1");
        assert_eq!(j(""), "https://example.com:8443/docs/a/page?x=1");
        assert_eq!(j("../b/c"), "https://example.com:8443/docs/b/c");
        assert_eq!(j("./c#frag"), "https://example.com:8443/docs/a/c");
        assert_eq!(j("/x/../../y/."), "https://example.com:8443/y/");
        assert_eq!(j("HTTPS://other.org/z"), "https://other.org/z");
    }

    #[test]
    fn non_ascii_is_percent_encoded() {
        assert_eq!(
            fetched("https://de.example.org/wiki/Straße?q=ä"),
            "https://de.example.org/wiki/Stra%C3%9Fe?q=%C3%A4"
        );
    }
}
