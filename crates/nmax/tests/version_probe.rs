//! The version probe in the Rust wrapper (Decision 43, Q83 a; the plan
//! the archive's green-block-and-version-probe plan, V3), through
//! `run_claim(_, Tier::Real)` on hand-built declarations of a toy service
//! whose every value has an ID: the probe is called once per real tier on
//! the value `real()` made, never on a perturbation's or in the fast tier;
//! each red is compared with its whole red text, header included; after a
//! red check every planned run still runs (a `--nocapture` child prints the
//! blocks and the version notes).

use std::error::Error;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

use nmax::{
    ClaimDecl, Clauses, DeclaredVersion, Failure, Interface, PerturbationDecl, StandInDecl, Tier,
    asserting, run_claim,
};

type Made = Result<Svc, Box<dyn Error>>;

/// A service's answer, and the ID of the value that gave it.
pub struct Svc {
    id: usize,
    status: u16,
}

fn svc(status: u16) -> Svc {
    static NEXT: AtomicUsize = AtomicUsize::new(1);
    Svc {
        id: NEXT.fetch_add(1, SeqCst),
        status,
    }
}

fn unreachable() -> Svc {
    svc(503)
}

fn ok() -> Svc {
    svc(200)
}

fn body(s: &Svc) {
    asserting(|| assert_eq!(s.status, 200));
}

const STATEMENT: &str = "the status is 200";

/// The interface's `version_probe` field: none, or the module's `probe`.
macro_rules! probe_field {
    (none) => {
        None
    };
    (($answer:expr)) => {
        Some(probe)
    };
}

/// The module's probe's answer.
macro_rules! probe_answer {
    (none) => {
        unreachable!("no probe")
    };
    (($answer:expr)) => {
        $answer
    };
}

/// Declares, in a module `$m`, an interface `SVC` (about `toy:svc`) whose
/// real value `$real` (`real_ok` or `real_fails`) makes and whose version
/// probe is `$probe` (`none`, or an answer in parentheses), recording in
/// `REAL` each real value's ID and in `PROBED` each ID it was called with;
/// a faithful stand-in; a perturbation `$pert` (`status_500`, which breaks the
/// claim, or `same`, which doesn't), recording in `PERTURBED` the ID of
/// each value it made; and a claim `C` with ID `$m` and version `$v`.
macro_rules! case {
    ($m:ident, version = $v:expr, probe = $probe:tt, real = $real:ident, perturbation = $pert:ident) => {
        mod $m {
            #[allow(unused_imports)]
            use super::*;
            pub static REAL: Mutex<Vec<usize>> = Mutex::new(Vec::new());
            pub static PROBED: Mutex<Vec<usize>> = Mutex::new(Vec::new());
            pub static PERTURBED: Mutex<Vec<usize>> = Mutex::new(Vec::new());
            #[allow(dead_code)]
            fn real_ok() -> Made {
                let s = svc(200);
                REAL.lock().unwrap().push(s.id);
                Ok(s)
            }
            #[allow(dead_code)]
            fn real_fails() -> Made {
                Err("no credentials".into())
            }
            #[allow(dead_code, unreachable_code)]
            fn probe(s: &Svc) -> Result<String, Box<dyn Error>> {
                PROBED.lock().unwrap().push(s.id);
                probe_answer!($probe)
            }
            #[allow(dead_code)]
            fn status_500(_: &Svc) -> Made {
                let s = svc(500);
                PERTURBED.lock().unwrap().push(s.id);
                Ok(s)
            }
            #[allow(dead_code)]
            fn same(r: &Svc) -> Made {
                let s = svc(r.status);
                PERTURBED.lock().unwrap().push(s.id);
                Ok(s)
            }
            pub static SVC: Interface<Svc> = Interface {
                about: "toy:svc",
                real: $real,
                unreachable,
                version_probe: probe_field!($probe),
                block_on: None,
            };
            pub static OK: StandInDecl<Svc> = StandInDecl {
                id: "ok",
                interface: &SVC,
                make: ok,
                depends_on: &[],
            };
            pub static P: PerturbationDecl<Svc> = PerturbationDecl {
                id: stringify!($pert),
                interface: &SVC,
                make: $pert,
            };
            pub static C: ClaimDecl<Svc> = ClaimDecl {
                id: stringify!($m),
                interface: &SVC,
                scope: "a toy service in this test process",
                version: $v,
                depends_on: &[],
                control: None,
                faithful: &[&OK],
                clauses: Clauses::Statement { fails_if: &[&P] },
                body,
            };
        }
    };
}

const PIN: DeclaredVersion = DeclaredVersion::Range("=2.1.339");
const AT_LEAST: DeclaredVersion = DeclaredVersion::Range(">=2.1.339");
const SHAS: DeclaredVersion = DeclaredVersion::Exact(&["sha256:a", "sha256:b"]);

case!(
    pin_met,
    version = PIN,
    probe = (Ok("2.1.339.4".to_owned())),
    real = real_ok,
    perturbation = status_500
);
case!(
    pin_outside,
    version = PIN,
    probe = (Ok("2.1.340".to_owned())),
    real = real_ok,
    perturbation = status_500
);
case!(
    at_least_met,
    version = AT_LEAST,
    probe = (Ok("2.1.340".to_owned())),
    real = real_ok,
    perturbation = status_500
);
case!(
    at_least_outside,
    version = AT_LEAST,
    probe = (Ok("2.1.338".to_owned())),
    real = real_ok,
    perturbation = status_500
);
case!(
    exact_met,
    version = SHAS,
    probe = (Ok("sha256:b".to_owned())),
    real = real_ok,
    perturbation = status_500
);
case!(
    exact_outside,
    version = SHAS,
    probe = (Ok("sha256:b\n".to_owned())),
    real = real_ok,
    perturbation = status_500
);
case!(
    any_met,
    version = DeclaredVersion::Any,
    probe = (Ok("whatever".to_owned())),
    real = real_ok,
    perturbation = status_500
);
case!(
    probe_err,
    version = PIN,
    probe = (Err("no such file".into())),
    real = real_ok,
    perturbation = status_500
);
case!(
    probe_panics,
    version = DeclaredVersion::Any,
    probe = (panic!("probe boom")),
    real = real_ok,
    perturbation = status_500
);
case!(
    not_a_version,
    version = PIN,
    probe = (Ok("2.1.340 (Claude Code)".to_owned())),
    real = real_ok,
    perturbation = status_500
);
case!(
    unparsed,
    version = DeclaredVersion::Range(">=1,,<2"),
    probe = (Ok("1.5".to_owned())),
    real = real_ok,
    perturbation = status_500
);
case!(
    evidence_red,
    version = AT_LEAST,
    probe = (Ok("2.1.340".to_owned())),
    real = real_ok,
    perturbation = same
);
case!(
    both_red,
    version = PIN,
    probe = (Ok("2.1.340".to_owned())),
    real = real_ok,
    perturbation = same
);
case!(
    not_run,
    version = PIN,
    probe = (Ok("2.1.339".to_owned())),
    real = real_fails,
    perturbation = status_500
);
case!(
    not_run_twin,
    version = PIN,
    probe = none,
    real = real_fails,
    perturbation = status_500
);
case!(
    counted,
    version = AT_LEAST,
    probe = (Ok("2.1.340".to_owned())),
    real = real_ok,
    perturbation = status_500
);
case!(
    no_probe,
    version = PIN,
    probe = none,
    real = real_ok,
    perturbation = status_500
);
case!(
    no_probe_red,
    version = PIN,
    probe = none,
    real = real_ok,
    perturbation = same
);
case!(
    no_probe_any,
    version = DeclaredVersion::Any,
    probe = none,
    real = real_ok,
    perturbation = status_500
);

/// `c`'s red text for `failure`, a panic's `line:column` in this file
/// written `L:C`.
fn text(c: &ClaimDecl<Svc>, failure: &Failure) -> String {
    let t = c.red_text(STATEMENT, failure);
    let file = "version_probe.rs:";
    match t.find(file) {
        None => t,
        Some(i) => {
            let start = i + file.len();
            let end = start
                + t[start..]
                    .find(|ch: char| !(ch.is_ascii_digit() || ch == ':'))
                    .unwrap_or(t.len() - start);
            format!("{}L:C{}", &t[..start], &t[end..])
        }
    }
}

/// The red text of `c`'s real tier.
fn red(c: &'static ClaimDecl<Svc>) -> String {
    match run_claim(c, Tier::Real) {
        Err(f) => text(c, &f),
        Ok(()) => panic!("{} is green", c.id),
    }
}

/// `c`'s header with `version` as its version field.
fn header(version: &str) -> String {
    format!("{STATEMENT}\n  scope: a toy service in this test process\n  version: {version}")
}

#[test]
fn an_answer_the_declared_version_holds_is_green() {
    assert_eq!(run_claim(&pin_met::C, Tier::Real), Ok(()));
    assert_eq!(run_claim(&at_least_met::C, Tier::Real), Ok(()));
    assert_eq!(run_claim(&exact_met::C, Tier::Real), Ok(()));
    assert_eq!(run_claim(&any_met::C, Tier::Real), Ok(()));
    for probed in [
        &pin_met::PROBED,
        &at_least_met::PROBED,
        &exact_met::PROBED,
        &any_met::PROBED,
    ] {
        assert_eq!(probed.lock().unwrap().len(), 1);
    }
}

#[test]
fn an_answer_outside_the_declared_version_is_red_with_the_annotated_header() {
    assert_eq!(
        red(&pin_outside::C),
        format!(
            "{}\nthe version check failed:\n  toy:svc is 2.1.340, the claim says =2.1.339: read the changelog, then update the claim's version",
            header("=2.1.339 (toy:svc is 2.1.340)")
        )
    );
    assert_eq!(
        red(&at_least_outside::C),
        format!(
            "{}\nthe version check failed:\n  toy:svc is 2.1.338, the claim says >=2.1.339: read the changelog, then update the claim's version",
            header(">=2.1.339 (toy:svc is 2.1.338)")
        )
    );
    assert_eq!(
        red(&exact_outside::C),
        format!(
            "{}\nthe version check failed:\n  toy:svc is \"sha256:b\\n\", the claim says exact(\"sha256:a\", \"sha256:b\"): read the changelog, then update the claim's version",
            header("exact(\"sha256:a\", \"sha256:b\") (toy:svc is \"sha256:b\\n\")")
        )
    );
}

#[test]
fn a_probe_that_fails_or_answers_no_version_is_red() {
    assert_eq!(
        red(&probe_err::C),
        format!(
            "{}\nthe version check failed:\n  toy:svc's version probe failed (no such file)",
            header("=2.1.339 (its version probe failed)")
        )
    );
    let panicked = red(&probe_panics::C);
    assert!(
        panicked.starts_with(&format!(
            "{}\nthe version check failed:\n  toy:svc's version probe failed (probe boom) at ",
            header("any (its version probe failed)")
        )),
        "{panicked}"
    );
    assert!(panicked.ends_with("version_probe.rs:L:C"), "{panicked}");
    assert_eq!(
        red(&not_a_version::C),
        format!(
            "{}\nthe version check failed:\n  toy:svc's version probe answered \"2.1.340 (Claude Code)\", which isn't a version: `2.1.340 (Claude Code)`: a space where none is allowed (only after `,` and between an operator and its version)",
            header("=2.1.339 (its version probe answered \"2.1.340 (Claude Code)\")")
        )
    );
    assert_eq!(
        red(&unparsed::C),
        format!(
            "{}\nthe version check failed:\n  the claim's version doesn't parse: comparison 2 is blank: comparisons are joined by `,`, none left empty",
            header(">=1,,<2 (its version probe answered \"1.5\")")
        )
    );
}

#[test]
fn a_claim_red_on_its_evidence_states_the_version_found_and_both_reds_come_version_first() {
    let evidence = "the claim's evidence doesn't hold:\n  perturbation same in the claim's process: needs an assertion failure, got a pass";
    assert_eq!(
        red(&evidence_red::C),
        format!("{}\n{evidence}", header(">=2.1.339 (toy:svc is 2.1.340)"))
    );
    assert_eq!(
        red(&both_red::C),
        format!(
            "{}\nthe version check failed:\n  toy:svc is 2.1.340, the claim says =2.1.339: read the changelog, then update the claim's version\n{evidence}",
            header("=2.1.339 (toy:svc is 2.1.340)")
        )
    );
}

#[test]
fn the_probe_runs_once_on_the_real_value_never_on_a_perturbations_nor_in_the_fast_tier() {
    assert_eq!(run_claim(&counted::C, Tier::Fast), Ok(()));
    assert_eq!(*counted::PROBED.lock().unwrap(), Vec::<usize>::new());
    assert_eq!(run_claim(&counted::C, Tier::Real), Ok(()));
    let real = counted::REAL.lock().unwrap().clone();
    let perturbed = counted::PERTURBED.lock().unwrap().clone();
    assert_eq!(real.len(), 1);
    assert_eq!(perturbed.len(), 1);
    assert_ne!(real, perturbed);
    assert_eq!(*counted::PROBED.lock().unwrap(), real);
}

#[test]
fn a_probe_with_no_real_value_isnt_called_and_only_the_header_says_so() {
    let with_probe = red(&not_run::C);
    let without = red(&not_run_twin::C);
    assert_eq!(*not_run::PROBED.lock().unwrap(), Vec::<usize>::new());
    let (head, rest) = with_probe.split_once('\n').expect("a header");
    assert_eq!(head, STATEMENT);
    assert!(
        rest.starts_with(
            "  scope: a toy service in this test process\n  version: =2.1.339 (not probed: real() failed)\nthe claim's evidence doesn't hold:\n"
        ),
        "{with_probe}"
    );
    assert_eq!(
        with_probe.replace(" (not probed: real() failed)", ""),
        without
    );
}

#[test]
fn without_a_probe_the_outcome_and_text_are_as_before() {
    assert_eq!(run_claim(&no_probe::C, Tier::Real), Ok(()));
    assert_eq!(run_claim(&no_probe_any::C, Tier::Real), Ok(()));
    match run_claim(&no_probe_red::C, Tier::Real) {
        Err(f @ Failure::Red(_)) => assert_eq!(
            text(&no_probe_red::C, &f),
            format!(
                "{}\nthe claim's evidence doesn't hold:\n  perturbation same in the claim's process: needs an assertion failure, got a pass",
                header("=2.1.339")
            )
        ),
        other => panic!("{other:?}"),
    }
}

/// A claim with a control, a perturbation and an in-process run (no
/// faithful stand-in), on a probe answering outside its version.
mod full {
    use super::*;
    fn real() -> Made {
        Ok(svc(200))
    }
    fn probe(_: &Svc) -> Result<String, Box<dyn Error>> {
        Ok("2.1.340".to_owned())
    }
    fn status_500(_: &Svc) -> Made {
        Ok(svc(500))
    }
    fn broken() -> Svc {
        svc(500)
    }
    pub static SVC: Interface<Svc> = Interface {
        about: "toy:svc",
        real,
        unreachable,
        version_probe: Some(probe),
        block_on: None,
    };
    pub static OK: StandInDecl<Svc> = StandInDecl {
        id: "ok",
        interface: &SVC,
        make: ok,
        depends_on: &[],
    };
    pub static BROKEN: StandInDecl<Svc> = StandInDecl {
        id: "broken",
        interface: &SVC,
        make: broken,
        depends_on: &[],
    };
    pub static P: PerturbationDecl<Svc> = PerturbationDecl {
        id: "status_500",
        interface: &SVC,
        make: status_500,
    };
    pub static K: ClaimDecl<Svc> = ClaimDecl {
        id: "full_control",
        interface: &SVC,
        scope: "a toy service in this test process",
        version: DeclaredVersion::Any,
        depends_on: &[],
        control: None,
        faithful: &[&OK],
        clauses: Clauses::Statement {
            fails_if: &[&BROKEN],
        },
        body,
    };
    pub static C: ClaimDecl<Svc> = ClaimDecl {
        id: "full",
        interface: &SVC,
        scope: "a toy service in this test process",
        version: PIN,
        depends_on: &[],
        control: Some(&K),
        faithful: &[],
        clauses: Clauses::Statement {
            fails_if: &[&P, &BROKEN],
        },
        body,
    };
}

/// Runs, one at a time, the real tiers the next test reads.
#[test]
#[ignore = "run by after_a_red_check_every_run_still_runs_and_the_notes_are_printed"]
fn child_real_tiers() {
    assert!(matches!(
        run_claim(&full::C, Tier::Real),
        Err(Failure::Checked { .. })
    ));
    assert_eq!(run_claim(&pin_met::C, Tier::Real), Ok(()));
    assert_eq!(run_claim(&no_probe::C, Tier::Real), Ok(()));
    assert_eq!(run_claim(&no_probe_any::C, Tier::Real), Ok(()));
    assert!(run_claim(&not_run::C, Tier::Real).is_err());
}

/// The lines of the child's stderr that start with `prefix`.
fn lines_of<'a>(stderr: &'a str, prefix: &str) -> Vec<&'a str> {
    stderr.lines().filter(|l| l.starts_with(prefix)).collect()
}

/// After a red check the control, the real run, the perturbation and the
/// in-process run all ran (the block lists each with its outcome); the
/// version note comes before the block; "version not checked" only for a
/// claim with a version and no probe; no note for a probe not run.
/// Control: the child passed, so each verdict was as expected.
#[test]
fn after_a_red_check_every_run_still_runs_and_the_notes_are_printed() {
    let out = std::process::Command::new(std::env::current_exe().expect("the test binary's path"))
        .args([
            "--exact",
            "child_real_tiers",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .output()
        .expect("the child ran");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "the child passed:\n{stderr}");

    let lines: Vec<&str> = stderr.lines().collect();
    let note = "nmax: full: version: toy:svc is 2.1.340, the claim says =2.1.339: read the changelog, then update the claim's version";
    let at_note = lines.iter().position(|l| *l == note).expect(note);
    let at_block = lines
        .iter()
        .position(|l| *l == "nmax: full: runs")
        .expect("full's block");
    assert!(at_note < at_block, "{stderr}");
    let block: Vec<&str> = lines[at_block + 1..]
        .iter()
        .copied()
        .take_while(|l| l.starts_with("  "))
        .filter(|l| !l.starts_with("    "))
        .map(|l| l.split(" at ").next().unwrap_or(l))
        .collect();
    assert_eq!(
        block,
        [
            "  control full_control: a pass",
            "  the real system: a pass",
            "  perturbation status_500 in the claim's process: an assertion failure",
            "  wrong-world stand-in broken in the claim's process: an assertion failure",
        ],
        "{stderr}"
    );

    assert_eq!(
        lines_of(&stderr, "nmax: pin_met: version"),
        ["nmax: pin_met: version: toy:svc is 2.1.339.4; the claim says =2.1.339"]
    );
    assert_eq!(
        lines_of(&stderr, "nmax: no_probe: version"),
        [
            "nmax: no_probe: version not checked: toy:svc has no version probe; the claim says =2.1.339"
        ]
    );
    assert!(
        lines_of(&stderr, "nmax: no_probe_any: runs").len() == 1,
        "{stderr}"
    );
    assert_eq!(
        lines_of(&stderr, "nmax: no_probe_any: version"),
        Vec::<&str>::new()
    );
    assert!(
        lines_of(&stderr, "nmax: not_run: runs").len() == 1,
        "{stderr}"
    );
    assert_eq!(
        lines_of(&stderr, "nmax: not_run: version"),
        Vec::<&str>::new()
    );
}
