//! A source claim's real tier with the GVL released (writer's call 9), in
//! two steps, each through `gvl::call_without_gvl` inside a loop shaped
//! like outpunch's `wait_for_log_records` (`logging.rs:190-202`):
//!
//! 1. the URL rules and the own-repo rule (git), run once: when Ruby skips
//!    the call (an interrupt was pending) it is called again after
//!    `thread_check_ints`, but once it ran its result stands. git's exit
//!    raises SIGCHLD, whose Ruby handler interrupts the calling thread, so a
//!    step that ran git again on each interrupt would never end (seen with
//!    one loop around `nmax_source::real_cancellable`: Ruby 3.3.5, a call on
//!    the main thread; with SIGCHLD at its system default the call returned);
//! 2. the fetches: Ruby's unblocking function sets a cancel flag, cleared at
//!    the start of each attempt, which `nmax-source` checks before each
//!    fetch. When Ruby skipped the call or the attempt ended cancelled,
//!    `thread_check_ints` raises a raising interrupt (`Thread#raise`,
//!    `Timeout`, `Thread#kill`), which ends the call there; after one that
//!    raises nothing (`Thread#wakeup`, a signal's handler) the fetches run
//!    again, the pages already fetched from the fetcher's per-process cache,
//!    so each attempt that starts a fetch ends it. The loop's bound is that
//!    progress, not a count of attempts.
//!
//! Between the steps `thread_check_ints` raises an interrupt that came
//! while git ran, before anything is fetched.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use magnus::{Error, Ruby};
use nmax_core::bind;
use nmax_core::quote::SourceUrl;
use nmax_fetch::Fetcher;
use nmax_source::{Cancel, Cancelled, Claim, Ran};

use crate::gvl::call_without_gvl;
use crate::read::SourceClaim;

/// Runs `step` with the GVL released until it ends uncancelled, handling
/// Ruby's interrupts between attempts.
fn without_gvl<T>(
    ruby: &Ruby,
    step: impl Fn(Cancel<'_>) -> Result<T, Cancelled>,
) -> Result<T, Error> {
    let cancelled = AtomicBool::new(false);
    let unblock = || cancelled.store(true, Ordering::SeqCst);
    let check = || cancelled.load(Ordering::SeqCst);
    loop {
        cancelled.store(false, Ordering::SeqCst);
        if let Some(Ok(done)) = call_without_gvl(|| step(&check), &unblock) {
            return Ok(done);
        }
        ruby.thread_check_ints()?;
    }
}

/// `claim`'s real tier, declared in `dir`, with `fetcher` under its
/// schemes; `relocate` may move each URL's fetch (the test bundle's local
/// network), its error raised as a refusal. Gives the header the red text
/// starts with, and what the tier came to.
pub fn real(
    ruby: &Ruby,
    claim: &SourceClaim,
    dir: &str,
    fetcher: &Fetcher,
    relocate: impl Fn(SourceUrl) -> Result<SourceUrl, String>,
) -> Result<(String, Ran), Error> {
    let header = bind::header(&claim.header);
    let pairs = claim.pairs();
    let sequenced = Claim {
        id: &claim.id,
        about: &claim.about,
        header: &header,
        sources: &pairs,
        dir: Path::new(dir),
    };
    let schemes = fetcher.config().schemes;
    let checked = without_gvl(ruby, |_| {
        Ok(nmax_source::own_check(
            sequenced.sources,
            sequenced.dir,
            schemes,
            nmax_source::git::system_git,
        ))
    })?;
    ruby.thread_check_ints()?;
    let (urls, own) = match checked {
        Ok(found) => found,
        Err(f) => {
            return Ok((
                header,
                Ran {
                    block: None,
                    verdict: Err(f),
                },
            ));
        }
    };
    let urls = urls
        .into_iter()
        .map(&relocate)
        .collect::<Result<Vec<_>, String>>()
        .map_err(|m| crate::refused(ruby, m))?;
    let ran = without_gvl(ruby, |cancelled| {
        nmax_source::fetch_and_judge_cancellable(&sequenced, &urls, &own, fetcher, cancelled)
    })?;
    Ok((header, ran))
}
