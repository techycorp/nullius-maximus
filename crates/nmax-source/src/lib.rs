//! nmax-source: a source claim's sequencing, shared by the Rust wrapper and
//! the Node binding (the TS plan's T7): the claim's own repo from git, the
//! URL and own-repo rules (the fast tier), and, with the `fetch` feature,
//! each page fetched once per fetcher and each quote matched (the real
//! tier). Each source's result, the block and the verdict are the core's
//! (`nmax_core::quote::checked`).

use std::path::Path;

use nmax_core::quote::{
    Repo, Schemes, SourceError, SourceUrl, Url, check_own, check_sources, read_get_url,
};
use nmax_core::report::Failure;

pub mod git;

use git::GitCommand;

/// The claim's own repo, as the URLs of the `origin` remote of the git
/// repository containing `dir`, fetch and push (`git remote get-url`, so
/// `insteadOf` and `pushurl` apply and linked worktrees resolve). None when
/// git isn't installed, `dir` is in no repository or there is no `origin`;
/// any other failure of git is an error: the rule couldn't run.
pub fn own_repos(dir: &Path, git: GitCommand) -> Result<Vec<Repo>, String> {
    let mut repos: Vec<Repo> = Vec::new();
    for push in [false, true] {
        let mut args = vec!["remote", "get-url", "--all"];
        if push {
            args.push("--push");
        }
        args.push("origin");
        let out = match git(dir).args(&args).output() {
            Ok(o) => o,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(format!("git didn't start: {}", e.kind())),
        };
        let found = read_get_url(
            out.status.code(),
            &String::from_utf8_lossy(&out.stdout),
            &String::from_utf8_lossy(&out.stderr),
        )?;
        for r in found {
            if !repos.contains(&r) {
                repos.push(r);
            }
        }
    }
    Ok(repos)
}

/// The URL rules on `sources` ((url, quote) pairs) under `schemes`, then
/// the own-repo rule, asking `git` about `dir`; on success, the URLs and
/// the own repos (to check redirects against).
pub fn own_check(
    sources: &[(&str, &str)],
    dir: &Path,
    schemes: Schemes,
    git: GitCommand,
) -> Result<(Vec<SourceUrl>, Vec<Repo>), Failure> {
    let urls = check_sources(sources, schemes).map_err(Failure::Source)?;
    let own = own_repos(dir, git)
        .map_err(|reason| Failure::Source(vec![SourceError::OwnRepoUnknown { reason }]))?;
    let fetched: Vec<&Url> = urls.iter().map(|u| &u.fetch).collect();
    let errs = check_own(&fetched, &own);
    if errs.is_empty() {
        Ok((urls, own))
    } else {
        Err(Failure::Source(errs))
    }
}

/// The fast-tier check of a source claim (Q62 b), network-free: the URL
/// rules (https only), then no source into the claim's own repo.
pub fn fast(sources: &[(&str, &str)], dir: &Path, git: GitCommand) -> Result<(), Failure> {
    own_check(sources, dir, Schemes::HttpsOnly, git).map(|_| ())
}

#[cfg(feature = "fetch")]
mod real;

#[cfg(feature = "fetch")]
pub use real::{
    Cancel, Cancelled, Claim, Ran, check, fetch_and_judge, fetch_and_judge_cancellable, real,
    real_cancellable,
};
