//! A `harness = false` target (Decision 34): no `#[test]` items are
//! compiled here, so the macros' generated tests don't exist; `main` calls
//! the runner as a library, as a custom harness
//! does. Exits non-zero unless the green claim is green in both tiers and
//! the red one is red. Its assumptions (no generated test exists here) are
//! printed on every run; under `--list` (cargo's listing, which the
//! assumption ratchet counts) only their list lines are printed, and the
//! claims don't run.

use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

use nmax::{Tier, asserting, claim, run_claim, stand_in};

pub struct Geo(&'static str);

nmax::interface! {
    GEO: Geo,
    about = "toy:custom-harness",
    real = || Ok(Geo("ZERO_RESULTS")),
    unreachable = || Geo(""),
}

#[stand_in(GEO)]
fn answers_zero() -> Geo {
    Geo("ZERO_RESULTS")
}

#[stand_in(GEO)]
fn answers_ok() -> Geo {
    Geo("OK")
}

nmax::assumption!(
    harness_example,
    about = "toy:custom-harness",
    statement = "a custom harness reports its assumptions itself",
    context = "an example for Decision 34's custom harnesses; nothing relies on it"
);

static RUNS: AtomicUsize = AtomicUsize::new(0);

#[claim(GEO,
    statement = "an impossible address returns ZERO_RESULTS",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [answers_zero],
    fails_if = [answers_ok])]
fn impossible(g: &Geo) {
    RUNS.fetch_add(1, SeqCst);
    let s = g.0;
    asserting(|| assert_eq!(s, "ZERO_RESULTS"));
}

/// Its wrong-world stand-in answers as the real one does: red.
#[claim(GEO,
    statement = "the same claim, with a wrong-world stand-in that passes",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [answers_zero],
    fails_if = [answers_zero])]
fn red_one(g: &Geo) {
    let s = g.0;
    asserting(|| assert_eq!(s, "ZERO_RESULTS"));
}

fn main() {
    let assumptions = [&harness_example::ASSUMPTION];
    if std::env::args().any(|a| a == "--list") {
        for a in assumptions {
            println!("{}", a.list_line());
        }
        return;
    }
    for a in assumptions {
        eprintln!("{}", a.report());
    }
    let mut wrong = Vec::new();
    for tier in [Tier::Fast, Tier::Real] {
        if let Err(f) = run_claim(&impossible::CLAIM, tier) {
            wrong.push(format!("{tier:?}: the green claim is red:\n{f}"));
        }
    }
    // faithful, wrong-world, unreachable stand-in; then the real run.
    if RUNS.load(SeqCst) != 4 {
        wrong.push(format!(
            "the green claim ran {} times, not 4",
            RUNS.load(SeqCst)
        ));
    }
    if run_claim(&red_one::CLAIM, Tier::Fast).is_ok() {
        wrong.push("the red claim is green".to_owned());
    }
    if wrong.is_empty() {
        println!("custom harness: ok");
    } else {
        eprintln!("custom harness:\n{}", wrong.join("\n"));
        std::process::exit(1);
    }
}
