//! A red claim's panic message, as `#[nmax::claim]`'s generated test
//! writes it: exactly the claim's header, a newline, then the failure.
//!
//! The claim below is green in this suite. A child run of this binary sets
//! `NMAX_RED_TEXT_CHILD`, which makes its wrong-world stand-in answer like the
//! real subject, so there the claim is red with a known message.

use std::process::Command;

use nmax::{asserting, claim, stand_in};

pub struct Geo(&'static str);

nmax::interface! {
    GEO: Geo,
    about = "geo",
    real = || Ok(Geo("ZERO_RESULTS")),
    unreachable = || Geo(""),
}

/// Set in the child run only.
const CHILD: &str = "NMAX_RED_TEXT_CHILD";

#[stand_in(GEO)]
fn faithful() -> Geo {
    Geo("ZERO_RESULTS")
}

/// A wrong world here; in the child, it answers like the real one.
#[stand_in(GEO)]
fn lenient() -> Geo {
    if std::env::var_os(CHILD).is_some() {
        Geo("ZERO_RESULTS")
    } else {
        Geo("OK")
    }
}

#[claim(GEO,
    statement = "an impossible address returns ZERO_RESULTS",
    scope = "a toy geocoder in this process: no network",
    version = any,
    control = none,
    faithful = [faithful],
    fails_if = [lenient])]
fn impossible(g: &Geo) {
    let s = g.0;
    asserting(|| assert_eq!(s, "ZERO_RESULTS"));
}

/// Runs `impossible::nmax_fast` alone in a child of this binary, with
/// `CHILD` set when `red`; whether it passed, and its stderr.
fn child(red: bool) -> (bool, String) {
    let mut cmd = Command::new(std::env::current_exe().expect("the test binary's path"));
    cmd.args([
        "--exact",
        "impossible::nmax_fast",
        "--nocapture",
        "--test-threads=1",
    ])
    .env("RUST_BACKTRACE", "0");
    if red {
        cmd.env(CHILD, "1");
    } else {
        cmd.env_remove(CHILD);
    }
    let out = cmd.output().expect("the child test ran");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// The message of the one panic in `stderr`: the lines after
/// `thread '…' (…) panicked at …:` up to std's `note:` line.
fn panic_message(stderr: &str) -> &str {
    let (_, after) = stderr
        .split_once(") panicked at ")
        .unwrap_or_else(|| panic!("no panic in:\n{stderr}"));
    let (_, message) = after
        .split_once('\n')
        .unwrap_or_else(|| panic!("no message after the panic line:\n{stderr}"));
    message.split_once("\nnote: ").map_or(message, |(m, _)| m)
}

#[test]
fn a_red_claims_panic_is_its_header_a_newline_then_its_failure() {
    let (passed, _) = child(false);
    assert!(passed, "the claim is green without the child's wrong world");
    let (passed, stderr) = child(true);
    assert!(!passed, "the claim is red in the child:\n{stderr}");
    assert_eq!(
        panic_message(&stderr),
        "an impossible address returns ZERO_RESULTS\n  \
         scope: a toy geocoder in this process: no network\n  \
         version: any\n\
         the claim's evidence doesn't hold:\n  \
         wrong-world stand-in lenient: needs an assertion failure, got a pass"
    );
}
