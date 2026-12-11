//! A destructor panicking while a run unwinds aborts the test binary.
//! nmax's hook keeps a run's panics quiet, so before the abort it must
//! print them, or the root cause is lost. The abort can't be caught in
//! process: the parent test runs a child copy of this binary.

use std::process::Command;

use nmax::{ClaimDecl, Clauses, Interface, StandInDecl, Tier, run_claim};

struct PanicsOnDrop;

impl Drop for PanicsOnDrop {
    fn drop(&mut self) {
        panic!("the drop's own panic");
    }
}

fn body(_: &()) {
    let _unwound = PanicsOnDrop;
    panic!("the root cause");
}

fn unit() {}

fn real() -> Result<(), Box<dyn std::error::Error>> {
    Ok(())
}

static IFACE: Interface<()> = Interface {
    about: "abort",
    real,
    unreachable: unit,
    version_probe: None,
    block_on: None,
};
static FAITHFUL: StandInDecl<()> = StandInDecl {
    id: "faithful",
    interface: &IFACE,
    make: unit,
    depends_on: &[],
};
static WRONG: StandInDecl<()> = StandInDecl {
    id: "wrong",
    interface: &IFACE,
    make: unit,
    depends_on: &[],
};
static CLAIM: ClaimDecl<()> = ClaimDecl {
    id: "aborts",
    interface: &IFACE,
    scope: "a toy subject in this test process",
    version: nmax::DeclaredVersion::Any,
    depends_on: &[],
    control: None,
    faithful: &[&FAITHFUL],
    clauses: Clauses::Statement {
        fails_if: &[&WRONG],
    },
    body,
};

#[test]
#[ignore = "aborts the process; run as a child by a_run_that_aborts_prints_its_root_cause"]
fn child_aborts() {
    let _ = run_claim(&CLAIM, Tier::Fast);
}

/// Claim:    when a destructor panics during unwinding, std panics once
///           more with "panic in a destructor during cleanup" (through the
///           hook) and aborts; nmax prints the run's kept panics first.
/// Fails if: std changed that message or skips the hook (nmax would stay
///           quiet: no "the root cause" line), or the abort didn't happen
///           (the child exits normally).
/// Control:  the child's stderr shows it reached the run (its announce
///           line) before aborting.
#[test]
fn a_run_that_aborts_prints_its_root_cause() {
    let out = Command::new(std::env::current_exe().expect("the test binary's path"))
        .args(["--exact", "child_aborts", "--ignored", "--nocapture"])
        .output()
        .expect("the child ran");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "the child aborted:\n{stderr}");
    assert!(
        stderr.contains("nmax: aborts: faithful stand-in faithful"),
        "the child reached the run:\n{stderr}"
    );
    assert!(
        stderr.contains("nmax: a panic in this run, at ") && stderr.contains(": the root cause"),
        "the root cause was printed:\n{stderr}"
    );
    assert!(
        stderr.contains("panic in a destructor during cleanup"),
        "std's own message followed:\n{stderr}"
    );
}
