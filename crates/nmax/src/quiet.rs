//! Quiet runs: a panic inside an nmax run prints nothing; the run keeps
//! its message, location and (when `RUST_BACKTRACE` asks for one)
//! backtrace for its report. Every other panic goes to the hook that was
//! there before, so the test's own verdict prints as usual, last.
//!
//! A panic while unwinding from another aborts the process: std then
//! panics once more with [`ABORT_MESSAGE`]; for that one the panics kept
//! so far in the step are printed first, then the previous hook runs.
//!
//! Limits: a panic on a thread the body spawns is neither silenced nor
//! kept; capture is per run, not per poll, so a task an async runtime polls
//! during a run (one left over from another run included) has its panics
//! kept quiet with that run's; a hook another crate installs later replaces this one (locations
//! are then absent); a hook another thread installs while nmax installs
//! its own may be dropped (`take_hook` then `set_hook` is not atomic).

use std::backtrace::{Backtrace, BacktraceStatus};
use std::cell::{Cell, RefCell};
use std::mem;
use std::panic;
use std::path::{MAIN_SEPARATOR, Path};
use std::sync::Once;

/// The message std's last panic carries when a destructor panics during
/// unwinding, just before it aborts.
pub(crate) const ABORT_MESSAGE: &str = "panic in a destructor during cleanup";

/// One panic inside a run.
pub(crate) struct Kept {
    message: Option<String>,
    at: Option<String>,
    backtrace: Backtrace,
}

/// Where a run's ending panic happened, if the hook kept it.
#[derive(Clone, Default)]
pub(crate) struct Caught {
    pub at: Option<String>,
    /// Formatted, trimmed to the run's own frames; `None` unless captured.
    pub backtrace: Option<String>,
}

thread_local! {
    static IN_RUN: Cell<bool> = const { Cell::new(false) };
    static KEPT: RefCell<Vec<Kept>> = const { RefCell::new(Vec::new()) };
}

static INSTALL: Once = Once::new();

fn install() {
    INSTALL.call_once(|| {
        let previous = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            if !IN_RUN.with(Cell::get) {
                return previous(info);
            }
            let message = info.payload_as_str().map(str::to_owned);
            if message.as_deref() == Some(ABORT_MESSAGE) {
                KEPT.with(|k| {
                    for p in k.borrow().iter() {
                        eprintln!(
                            "nmax: a panic in this run, at {}: {}",
                            p.at.as_deref().unwrap_or("an unknown place"),
                            p.message.as_deref().unwrap_or("a panic with no message")
                        );
                    }
                });
                return previous(info);
            }
            let kept = Kept {
                message,
                at: info.location().map(ToString::to_string),
                backtrace: Backtrace::capture(),
            };
            KEPT.with(|k| k.borrow_mut().push(kept));
        }));
    });
}

/// Runs `f` (a step of a run: a factory, the body or a drop) quietly;
/// returns its result and the panics it kept, oldest first. A nested call
/// leaves the outer step's state as it found it.
pub(crate) fn quietly<R>(f: impl FnOnce() -> R) -> (R, Vec<Kept>) {
    /// Puts the outer step's state back, even if `f` unwinds.
    struct Restore {
        was_in_run: bool,
        outer: Vec<Kept>,
    }
    impl Drop for Restore {
        fn drop(&mut self) {
            IN_RUN.with(|r| r.set(self.was_in_run));
            KEPT.with(|k| *k.borrow_mut() = mem::take(&mut self.outer));
        }
    }
    install();
    let restore = Restore {
        was_in_run: IN_RUN.with(|r| r.replace(true)),
        outer: KEPT.with(|k| mem::take(&mut *k.borrow_mut())),
    };
    let r = f();
    let mine = KEPT.with(|k| mem::take(&mut *k.borrow_mut()));
    drop(restore);
    (r, mine)
}

/// Where the run's ending panic happened: the latest kept panic carrying
/// `message`. A run that ended on a panic the hook didn't see (one from
/// another thread, passed on with `resume_unwind`) gets none.
pub(crate) fn caught(kept: &[Kept], message: &str) -> Caught {
    kept.iter()
        .rev()
        .find(|p| p.message.as_deref() == Some(message))
        .map(|p| Caught {
            at: p.at.clone(),
            backtrace: (p.backtrace.status() == BacktraceStatus::Captured).then(|| {
                let src = shown_src(
                    Path::new(env!("CARGO_MANIFEST_DIR")),
                    std::env::current_dir().ok().as_deref(),
                );
                let src: Vec<&str> = src.iter().map(String::as_str).collect();
                trim(&p.backtrace.to_string(), &src)
            }),
        })
        .unwrap_or_default()
}

/// How a backtrace shows paths in nmax's source (`<manifest_dir>/src/`):
/// absolute, and, when `cwd` holds it, also as `./` and the rest, the way
/// std's short format prints a path under the current directory.
fn shown_src(manifest_dir: &Path, cwd: Option<&Path>) -> Vec<String> {
    let src = manifest_dir.join("src");
    let mut shown = vec![format!("{}{MAIN_SEPARATOR}", src.display())];
    if let Some(rest) = cwd.and_then(|c| src.strip_prefix(c).ok()) {
        shown.push(format!(
            ".{MAIN_SEPARATOR}{}{MAIN_SEPARATOR}",
            rest.display()
        ));
    }
    shown
}

/// The frames of a formatted backtrace from the first one outside std and
/// the panic machinery, up to the first of nmax's own frames after it; the
/// whole trace if that leaves nothing. A frame is told by its symbol or,
/// when the symbol prints bare (`debug = "line-tables-only"`), by its `at`
/// path: one starting with an entry of `own_src` is nmax's, one in Rust's
/// `library/` sources is std's.
fn trim(trace: &str, own_src: &[&str]) -> String {
    let mut frames: Vec<Vec<&str>> = Vec::new();
    for line in trace.lines() {
        let numbered = line
            .trim_start()
            .split_once(": ")
            .is_some_and(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        match frames.last_mut() {
            Some(f) if !numbered => f.push(line),
            _ => frames.push(vec![line]),
        }
    }
    let symbol = |f: &[&str]| {
        f[0].trim_start()
            .split_once(": ")
            .map_or("", |(_, s)| s)
            .to_owned()
    };
    let path = |f: &[&str]| {
        f.get(1)
            .and_then(|l| l.trim_start().strip_prefix("at "))
            .unwrap_or("")
            .to_owned()
    };
    let nmax = |f: &[&str]| {
        symbol(f).starts_with("nmax::") || {
            let p = path(f);
            own_src.iter().any(|o| p.starts_with(o))
        }
    };
    let machinery = |f: &[&str]| {
        let s = symbol(f);
        let p = path(f);
        [
            "std::", "core::", "alloc::", "<std::", "<core::", "<alloc::", "__rustc", "nmax::",
        ]
        .iter()
        .any(|m| s.starts_with(m))
            || p.starts_with("/rustc/")
            || p.contains("/lib/rustlib/src/rust/library/")
            || nmax(f)
    };
    let kept: Vec<&Vec<&str>> = frames
        .iter()
        .skip_while(|f| machinery(f))
        .take_while(|f| !nmax(f))
        .collect();
    if kept.is_empty() {
        return trace.to_owned();
    }
    kept.iter()
        .flat_map(|f| f.iter())
        .copied()
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::{shown_src, trim};
    use std::path::Path;

    const OWN: &[&str] = &["/w/crates/nmax/src/"];

    #[test]
    fn trim_keeps_the_frames_between_the_machinery_and_the_runner() {
        let trace = "   0: std::backtrace::Backtrace::capture
             at /rustc/x/backtrace.rs:1:1
   1: nmax::quiet::install::{{closure}}
   2: core::panicking::panic_fmt
   3: my_crate::geo::refuses
             at ./src/geo.rs:7:9
   4: my_crate::geo::claim_body
   5: nmax::run_body
   6: test::run_test";
        assert_eq!(
            trim(trace, OWN),
            "   3: my_crate::geo::refuses
             at ./src/geo.rs:7:9
   4: my_crate::geo::claim_body"
        );
    }

    #[test]
    fn trim_keeps_everything_when_no_frame_is_the_run_s_own() {
        let trace = "   0: std::x\n   1: nmax::run_body";
        assert_eq!(trim(trace, OWN), trace);
    }

    /// The negative corpus's quiet test under `debug = "line-tables-only"`
    /// (rustc 1.99.1): nmax's own frames print bare, with an `at` in its crate.
    const LINE_TABLES_ONLY: &str = "   0: std::backtrace_rs::backtrace::libunwind::trace
             at /rustc/58cf8f9c35b355199727627d07ae34a4e2846d67/library/std/src/../../backtrace/src/backtrace/libunwind.rs:117:9
   1: std::backtrace_rs::backtrace::trace_unsynchronized::<<std::backtrace::Backtrace>::create::{closure#0}>
             at /rustc/58cf8f9c35b355199727627d07ae34a4e2846d67/library/std/src/../../backtrace/src/backtrace/mod.rs:66:14
   2: <std::backtrace::Backtrace>::create
             at /rustc/58cf8f9c35b355199727627d07ae34a4e2846d67/library/std/src/backtrace.rs:331:13
   3: <std::backtrace::Backtrace>::capture
             at /rustc/58cf8f9c35b355199727627d07ae34a4e2846d67/library/std/src/backtrace.rs:296:9
   4: {closure#0}
             at /w/crates/nmax/src/quiet.rs:72:28
   5: <alloc::boxed::Box<dyn for<'a, 'b> core::ops::function::Fn<(&'a std::panic::PanicHookInfo<'b>,), Output = ()> + core::marker::Send + core::marker::Sync> as core::ops::function::Fn<(&std::panic::PanicHookInfo,)>>::call
             at /rustc/58cf8f9c35b355199727627d07ae34a4e2846d67/library/alloc/src/boxed.rs:2334:9
   6: std::panicking::panic_with_hook
             at /rustc/58cf8f9c35b355199727627d07ae34a4e2846d67/library/std/src/panicking.rs:823:13
   7: std::panicking::panic_handler::{closure#0}
             at /rustc/58cf8f9c35b355199727627d07ae34a4e2846d67/library/std/src/panicking.rs:681:13
   8: std::sys::backtrace::__rust_end_short_backtrace::<std::panicking::panic_handler::{closure#0}, !>
             at /rustc/58cf8f9c35b355199727627d07ae34a4e2846d67/library/std/src/sys/backtrace.rs:182:18
   9: __rustc::rust_begin_unwind
             at /rustc/58cf8f9c35b355199727627d07ae34a4e2846d67/library/std/src/panicking.rs:679:5
  10: core::panicking::panic_fmt
             at /rustc/58cf8f9c35b355199727627d07ae34a4e2846d67/library/core/src/panicking.rs:80:14
  11: geocode
             at ./src/toy.rs:29:27
  12: zero_results
             at ./src/red.rs:91:20
  13: noisy
             at ./src/red.rs:148:5
  14: {closure#0}<nmax_negative::toy::Geo>
             at /w/crates/nmax/src/lib.rs:839:53
  15: call_once<nmax::run_body::{closure#0}::{closure#0}::{closure_env#0}<nmax_negative::toy::Geo>, ()>
             at /Users/u/.rustup/toolchains/1.99.1-aarch64-apple-darwin/lib/rustlib/src/rust/library/core/src/ops/function.rs:250:5
  16: ___rust_try
  17: quietly<core::result::Result<(), alloc::boxed::Box<(dyn core::any::Any + core::marker::Send), alloc::alloc::Global>>, nmax::run_body::{closure#0}::{closure_env#0}<nmax_negative::toy::Geo>>
             at /w/crates/nmax/src/quiet.rs:99:13
  18: run_body<nmax_negative::toy::Geo>
             at /w/crates/nmax/src/lib.rs:838:35
  19: __pthread_cond_wait";

    #[test]
    fn trim_keeps_the_probe_s_frames_when_nmax_s_frames_print_bare() {
        assert_eq!(
            trim(LINE_TABLES_ONLY, OWN),
            "  11: geocode
             at ./src/toy.rs:29:27
  12: zero_results
             at ./src/red.rs:91:20
  13: noisy
             at ./src/red.rs:148:5"
        );
    }

    #[test]
    fn trim_skips_a_bare_frame_of_std_s_code_built_into_the_consumer() {
        let trace = "   9: core::panicking::panic_fmt
             at /rustc/58cf8f9c35b355199727627d07ae34a4e2846d67/library/core/src/panicking.rs:80:14
  10: core::panicking::panic_display::<&str>
             at /rustc/58cf8f9c35b355199727627d07ae34a4e2846d67/library/core/src/panicking.rs:259:5
  11: core::option::expect_failed
             at /rustc/58cf8f9c35b355199727627d07ae34a4e2846d67/library/core/src/option.rs:2257:5
  12: expect<i32>
             at /Users/u/.rustup/toolchains/1.99.1-aarch64-apple-darwin/lib/rustlib/src/rust/library/core/src/option.rs:969:21
  13: probe
             at ./src/main.rs:2:7
  14: run_body<my_crate::Geo>
             at /w/crates/nmax/src/lib.rs:838:35";
        assert_eq!(
            trim(trace, OWN),
            "  13: probe
             at ./src/main.rs:2:7"
        );
    }

    /// Assumption, unseen: without the `rust-src` component, a std generic
    /// built into the consumer prints bare with its `at` under
    /// `/rustc/<hash>/library/`, as std's own frames do. Formed from the
    /// `rust-src` form above (macOS, rustc 1.99.1, 2026-12-10), with the path
    /// that std's prebuilt frames show.
    #[test]
    fn trim_skips_a_bare_frame_of_std_s_code_without_rust_src() {
        let trace = "  11: core::option::expect_failed
             at /rustc/58cf8f9c35b355199727627d07ae34a4e2846d67/library/core/src/option.rs:2257:5
  12: expect<i32>
             at /rustc/58cf8f9c35b355199727627d07ae34a4e2846d67/library/core/src/option.rs:969:21
  13: probe
             at ./src/main.rs:2:7
  14: run_body<my_crate::Geo>
             at /w/crates/nmax/src/lib.rs:838:35";
        assert_eq!(
            trim(trace, OWN),
            "  13: probe
             at ./src/main.rs:2:7"
        );
    }

    #[test]
    fn nmax_s_source_is_shown_absolute_and_relative_to_a_cwd_above_it() {
        let src = |cwd: Option<&str>| shown_src(Path::new("/w/crates/nmax"), cwd.map(Path::new));
        assert_eq!(src(None), ["/w/crates/nmax/src/"]);
        assert_eq!(
            src(Some("/w/crates/nmax-negative")),
            ["/w/crates/nmax/src/"]
        );
        assert_eq!(
            src(Some("/w")),
            ["/w/crates/nmax/src/", "./crates/nmax/src/"]
        );
        assert_eq!(
            src(Some("/w/crates/nmax")),
            ["/w/crates/nmax/src/", "./src/"]
        );
    }
}
