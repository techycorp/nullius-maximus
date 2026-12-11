//! The claim's own repo (Decision 32): a source URL pointing into it is
//! refused, since evidence we wrote ourselves is circular. Pure: the
//! wrapper asks git for the remote URLs; this parses them and matches.

use std::fmt;

use super::url::Url;

/// A repository, as a remote URL names it: host and path, lowercased,
/// without user info, port or a trailing `.git`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repo {
    pub host: String,
    pub path: Vec<String>,
}

impl fmt::Display for Repo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.host, self.path.join("/"))
    }
}

/// Parses a git remote URL: `scheme://[user@]host[:port]/path` (ssh, git,
/// http, https) or scp form `[user@]host:path`. `None` for local paths,
/// `file://` URLs and anything without a host and a path.
pub fn parse_remote(remote: &str) -> Option<Repo> {
    let remote = remote.trim();
    let remote = remote.split(['?', '#']).next().unwrap_or_default();
    let (authority, path) = if let Some((scheme, rest)) = remote.split_once("://") {
        let scheme = scheme.to_ascii_lowercase();
        if !matches!(
            scheme.as_str(),
            "ssh" | "git" | "http" | "https" | "git+ssh" | "ssh+git"
        ) {
            return None;
        }
        rest.split_once('/')?
    } else {
        let (authority, path) = remote.split_once(':')?;
        // A slash before the colon makes it a path; one letter, a drive.
        if authority.contains('/') || authority.len() <= 1 {
            return None;
        }
        (authority, path)
    };
    let host_port = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let host = if let Some(bracketed) = host_port.strip_prefix('[') {
        format!("[{}]", bracketed.split_once(']')?.0)
    } else {
        host_port.split(':').next()?.to_owned()
    };
    let host = canonical_host(&host.trim_end_matches('.').to_ascii_lowercase());
    let mut path = segments(path);
    if let Some(last) = path.last_mut() {
        if let Some(stem) = last.strip_suffix(".git") {
            *last = stem.to_owned();
        }
        if last.is_empty() {
            path.pop();
        }
    }
    // An `@` left in host or path is a password holding `/` or `:`:
    // nothing is parsed, so no part of it can ever be printed.
    if host.is_empty()
        || path.is_empty()
        || host.contains('@')
        || path.iter().any(|p| p.contains('@'))
    {
        return None;
    }
    Some(Repo { host, path })
}

/// `ssh.github.com` (SSH over port 443) is `github.com`; a leading `www.`
/// names the same host.
fn canonical_host(host: &str) -> String {
    let host = host.strip_prefix("www.").unwrap_or(host);
    if host == "ssh.github.com" {
        "github.com".to_owned()
    } else {
        host.to_owned()
    }
}

/// What `git remote get-url` answered, read as the claim's own repos:
/// exit 0, the URLs it printed; exit 2 (no such remote) or exit 128 saying
/// "not a git repository", none; anything else, why the own repo can't be
/// told, with git's first stderr line unless it could hold a URL.
pub fn read_get_url(code: Option<i32>, stdout: &str, stderr: &str) -> Result<Vec<Repo>, String> {
    match code {
        Some(0) => Ok(stdout.lines().filter_map(parse_remote).collect()),
        Some(2) => Ok(Vec::new()),
        Some(128) if stderr.contains("not a git repository") => Ok(Vec::new()),
        _ => {
            let code = code.map_or("no exit code".to_owned(), |c| format!("exit {c}"));
            let line = stderr
                .lines()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("")
                .trim();
            if line.is_empty() || line.contains("://") || line.contains('@') {
                Err(format!("git remote get-url failed ({code})"))
            } else {
                Err(format!("git remote get-url failed ({code}): {line}"))
            }
        }
    }
}

fn segments(path: &str) -> Vec<String> {
    path.split('/')
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

/// The own repo `url` points into, if any: same host and the repo's path
/// as a prefix of the URL's, segment by segment, ignoring case; for a repo
/// on `github.com`, `raw.githubusercontent.com/<owner>/<repo>/…` too.
pub fn own_repo<'a>(url: &Url, own: &'a [Repo]) -> Option<&'a Repo> {
    let path = segments(&url.path);
    let url_host = canonical_host(&url.host);
    own.iter().find(|repo| {
        let host = url_host == repo.host
            || (repo.host == "github.com" && url_host == "raw.githubusercontent.com");
        let n = repo.path.len();
        host && path.len() >= n
            && path[..n - 1] == repo.path[..n - 1]
            && path[n - 1].strip_suffix(".git").unwrap_or(&path[n - 1]) == repo.path[n - 1]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(host: &str, path: &str) -> Repo {
        Repo {
            host: host.into(),
            path: path.split('/').map(str::to_owned).collect(),
        }
    }

    #[test]
    fn remote_forms_parse_to_host_and_path() {
        let gh = Some(repo("github.com", "o/r"));
        for remote in [
            "git@github.com:o/r.git",
            "github.com:o/r",
            "ssh://git@github.com/o/r.git",
            "ssh://git@github.com:22/o/r",
            "https://github.com/o/r",
            "https://github.com/o/r.git/",
            "https://x-access-token:SECRET@github.com/O/R.git",
            "HTTPS://GitHub.com./o/r",
            "git://github.com/o/r.git",
        ] {
            assert_eq!(parse_remote(remote), gh, "{remote}");
        }
        assert_eq!(
            parse_remote("https://gitlab.com/g/sub/r.git"),
            Some(repo("gitlab.com", "g/sub/r"))
        );
        assert_eq!(
            parse_remote("http://127.0.0.1:8080/o/r"),
            Some(repo("127.0.0.1", "o/r"))
        );
    }

    #[test]
    fn user_info_never_survives_parsing() {
        let r = parse_remote("https://x-access-token:SECRET@github.com/o/r.git").unwrap();
        assert!(!r.to_string().contains("SECRET"), "{r}");
        assert!(!r.to_string().contains("token"), "{r}");
    }

    #[test]
    fn local_and_hostless_remotes_are_not_repos() {
        for remote in [
            "/srv/git/r.git",
            "../r",
            "file:///home/me/.cargo/git/db/r-123",
            "C:/repos/r",
            "github.com:",
            "https://github.com/",
            "",
        ] {
            assert_eq!(parse_remote(remote), None, "{remote}");
        }
    }

    #[test]
    fn a_url_inside_the_repo_matches_and_one_outside_does_not() {
        let own = [repo("github.com", "o/r")];
        let at = |u: &str| own_repo(&Url::parse(u).unwrap(), &own).is_some();
        assert!(at("https://github.com/o/r/blob/abc/README.md"));
        assert!(at("https://github.com/O/R"));
        assert!(at("https://raw.githubusercontent.com/o/r/abc/x.rs"));
        assert!(!at("https://github.com/o/r-two/blob/abc/x.rs"));
        assert!(!at("https://github.com/o"));
        assert!(!at("https://github.com/other/r/blob/abc/x.rs"));
        assert!(!at("https://gitlab.com/o/r/-/blob/abc/x.rs"));
        assert!(!at("https://raw.githubusercontent.com/other/r/abc/x.rs"));
        assert!(!at("https://docs.rs/r"));
    }

    #[test]
    fn raw_github_matches_only_a_github_com_repo() {
        let own = [repo("gitlab.com", "o/r")];
        let u = Url::parse("https://raw.githubusercontent.com/o/r/abc/x").unwrap();
        assert_eq!(own_repo(&u, &own), None);
    }

    #[test]
    fn subgroup_paths_match_by_segment() {
        let own = [repo("gitlab.com", "g/sub/r")];
        let at = |u: &str| own_repo(&Url::parse(u).unwrap(), &own).is_some();
        assert!(at("https://gitlab.com/g/sub/r/-/blob/abc/x"));
        assert!(!at("https://gitlab.com/g/sub/other"));
        assert!(!at("https://gitlab.com/g/sub"));
    }

    #[test]
    fn a_query_or_fragment_is_dropped_and_a_stray_at_parses_nothing() {
        assert_eq!(
            parse_remote("https://gitlab.com/o/r.git?private_token=SECRET"),
            Some(repo("gitlab.com", "o/r"))
        );
        assert_eq!(parse_remote("https://u:pa/ss@github.com/o/r"), None);
        assert_eq!(parse_remote("https://u:pa#ss@github.com/o/r"), None);
    }

    #[test]
    fn ssh_github_com_and_www_are_github_com() {
        let own = [parse_remote("ssh://git@ssh.github.com:443/o/r.git").unwrap()];
        assert_eq!(own[0], repo("github.com", "o/r"));
        for u in [
            "https://www.github.com/o/r/blob/x",
            "https://github.com/o/r.git/info",
            "https://GitHub.com/O/R",
        ] {
            assert!(own_repo(&Url::parse(u).unwrap(), &own).is_some(), "{u}");
        }
        assert!(own_repo(&Url::parse("https://github.com/o/r.gitx").unwrap(), &own).is_none());
    }

    #[test]
    fn git_answers_read_as_own_repos_or_a_reason() {
        let origin = "https://github.com/o/r.git\ngit@github.com:o/r-push.git\n";
        assert_eq!(
            read_get_url(Some(0), origin, ""),
            Ok(vec![
                repo("github.com", "o/r"),
                repo("github.com", "o/r-push")
            ])
        );
        assert_eq!(
            read_get_url(Some(2), "", "error: No such remote 'origin'"),
            Ok(vec![])
        );
        assert_eq!(
            read_get_url(
                Some(128),
                "",
                "fatal: not a git repository (or any of the parent directories): .git"
            ),
            Ok(vec![])
        );
        assert_eq!(
            read_get_url(Some(128), "", "fatal: detected dubious ownership in repository at '/w'\nmore"),
            Err("git remote get-url failed (exit 128): fatal: detected dubious ownership in repository at '/w'".into())
        );
        assert_eq!(
            read_get_url(
                Some(1),
                "",
                "fatal: bad config line 1 in https://x:SECRET@h/o"
            ),
            Err("git remote get-url failed (exit 1)".into())
        );
        assert_eq!(
            read_get_url(None, "", ""),
            Err("git remote get-url failed (no exit code)".into())
        );
    }
}
