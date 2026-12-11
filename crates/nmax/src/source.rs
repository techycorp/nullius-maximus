//! Source claims (`unverified.source`, Decisions 14, 29, 30): a claim
//! backed by (url, quote) pairs, run in the real tier as the quote check.
//! The sequencing is `nmax-source`'s, the results and the block the
//! core's; this is the Rust declaration and the block's printing.

use std::path::Path;

use nmax_fetch::Fetcher;

use crate::git::{GitCommand, system_git};
use crate::{Failure, core_id};

/// One source: a page and an exact quote from it.
pub struct Source {
    pub url: &'static str,
    pub quote: &'static str,
}

/// A source claim, as `nmax::source!` declares it.
pub struct SourceDecl {
    /// `crate::module::name`, as for [`crate::StandInDecl::id`].
    pub id: &'static str,
    pub about: &'static str,
    pub statement: &'static str,
    /// As for [`crate::ClaimDecl::scope`].
    pub scope: &'static str,
    /// As for [`crate::ClaimDecl::version`]: the version the quoted pages
    /// describe.
    pub version: &'static str,
    /// As for [`crate::ClaimDecl::depends_on`].
    pub depends_on: &'static [&'static crate::AssumptionDecl],
    pub sources: &'static [Source],
    /// The declaring crate's directory (`CARGO_MANIFEST_DIR`): git finds
    /// the claim's own repo from there (Decision 32).
    pub dir: &'static str,
}

impl SourceDecl {
    /// What a red source claim's panic prints, and its block starts with:
    /// its statement, then its scope, version and each assumption it
    /// depends on.
    pub fn header(&self) -> String {
        crate::header(self.statement, self.scope, self.version, self.depends_on)
    }

    /// A red source claim's panic message: its header, then `failure`.
    pub fn red_text(&self, failure: &Failure) -> String {
        nmax_core::report::red_text(&self.header(), failure)
    }

    fn pairs(&self) -> Vec<(&'static str, &'static str)> {
        self.sources.iter().map(|s| (s.url, s.quote)).collect()
    }
}

/// The fast-tier check of a source claim (Q62 b), network-free: the URL
/// rules, then no source into the claim's own repo.
pub fn run_source_fast(decl: &SourceDecl) -> Result<(), Failure> {
    run_source_fast_with(decl, system_git)
}

/// [`run_source_fast`], asking `git` for the own repo.
pub fn run_source_fast_with(decl: &SourceDecl, git: GitCommand) -> Result<(), Failure> {
    nmax_source::fast(&decl.pairs(), Path::new(decl.dir), git)
}

/// Runs a source claim's quote check with the process-wide fetcher.
pub fn run_source(decl: &SourceDecl) -> Result<(), Failure> {
    run_source_with(decl, nmax_fetch::shared(), system_git)
}

/// Runs a source claim's quote check with `fetcher`, asking `git` for the
/// claim's own repo, prints its block (one `eprintln!`, so parallel tests
/// don't interleave) and judges it.
///
/// Every source is checked (no early exit), so a red names each failing
/// one. Every quote found: the `Real` run passes. Otherwise, if every page
/// was fetched, it is an assertion failure: the evidence doesn't hold. A
/// fetch failure anywhere leaves the run unrecorded, red, as a factory
/// that failed.
pub fn run_source_with(
    decl: &SourceDecl,
    fetcher: &Fetcher,
    git: GitCommand,
) -> Result<(), Failure> {
    let header = decl.header();
    let pairs = decl.pairs();
    let claim = nmax_source::Claim {
        id: core_id(decl.id),
        about: decl.about,
        header: &header,
        sources: &pairs,
        dir: Path::new(decl.dir),
    };
    let ran = nmax_source::real(&claim, fetcher, git);
    if let Some(block) = ran.block {
        eprintln!("{block}");
    }
    ran.verdict
}
