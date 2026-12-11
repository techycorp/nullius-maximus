//! The real tier's scheduling rules, as the Rust wrapper applied them
//! before T1c.

use super::*;
use crate::events::{AssertFailure, Event, fold};
use crate::model::ClauseId;

const R: &Vocabulary = &Vocabulary::RUST;
const TS: &Vocabulary = &Vocabulary::TS;

type S = &'static str;

fn ran(passed: bool) -> Ran<S> {
    Ran {
        clauses: vec![ClauseId::from("statement")],
        named: false,
        run: fold([Event {
            clause: ClauseId::from("statement"),
            site: Some("a:1"),
            failure: (!passed).then(|| AssertFailure {
                cause: "no".to_owned(),
                at: None,
            }),
        }]),
    }
}

fn errored() -> Ran<S> {
    let mut r = ran(true);
    r.run.error("panicked: boom".to_owned());
    r
}

fn done(run: RunId, result: Result<Ran<S>, &str>) -> Done<S> {
    Done {
        run,
        result: result.map_err(str::to_owned),
        at: Some("run.rs:1:1".to_owned()),
        backtrace: Some("   1: run".to_owned()),
    }
}

fn control() -> RunId {
    RunId::Control("k".into())
}

fn perturbation() -> RunId {
    RunId::Perturbation("p".into())
}

fn in_process() -> RunId {
    RunId::InProcess("g".into())
}

#[test]
fn only_the_control_and_the_real_run_use_the_real_value() {
    assert!(uses_real_value(&control()));
    assert!(uses_real_value(&RunId::Real));
    assert!(!uses_real_value(&perturbation()));
    assert!(!uses_real_value(&in_process()));
}

#[test]
fn a_failed_real_gives_its_cause_to_the_runs_that_use_it_and_skips_the_rest() {
    let runs = [control(), RunId::Real, perturbation(), in_process()];
    let out: Vec<Done<S>> = without_real_value(
        &runs,
        "real() failed: no credentials",
        Some("real.rs:3:5"),
        Some("   2: real"),
        R,
    );
    let with_cause = |run: RunId| Done {
        run,
        result: Err("real() failed: no credentials".to_owned()),
        at: Some("real.rs:3:5".to_owned()),
        backtrace: Some("   2: real".to_owned()),
    };
    let skipped = |run: RunId| Done {
        run,
        result: Err("skipped: real() made no value".to_owned()),
        at: None,
        backtrace: None,
    };
    assert_eq!(
        out,
        vec![
            with_cause(control()),
            with_cause(RunId::Real),
            skipped(perturbation()),
            skipped(in_process()),
        ]
    );
}

#[test]
fn a_control_that_didnt_pass_skips_the_real_run() {
    for c in [
        done(control(), Ok(ran(false))),
        done(control(), Ok(errored())),
        done(control(), Err("factory panicked: x")),
    ] {
        assert_eq!(
            skipped(&RunId::Real, &[c], R).as_deref(),
            Some("skipped: the control failed")
        );
    }
}

#[test]
fn a_passing_control_or_none_runs_the_real_run_and_nothing_else_is_skipped() {
    let ok = done(control(), Ok(ran(true)));
    assert_eq!(skipped(&RunId::Real, std::slice::from_ref(&ok), R), None);
    assert_eq!(skipped::<S>(&RunId::Real, &[], R), None);
    let failed = done(control(), Ok(ran(false)));
    for run in [control(), perturbation(), in_process()] {
        assert_eq!(skipped(&run, std::slice::from_ref(&failed), R), None);
    }
}

#[test]
fn a_spoiled_run_joins_its_earlier_cause() {
    assert_eq!(
        spoiled(&Ok(ran(true)), "drop boom", R),
        "drop panicked: drop boom"
    );
    assert_eq!(
        spoiled(&Ok(errored()), "drop boom", R),
        "panicked: boom; then drop panicked: drop boom"
    );
    assert_eq!(
        spoiled::<S>(&Err("factory failed: e".to_owned()), "x", TS),
        "factory failed: e; then dispose threw: x"
    );
}

#[test]
fn the_real_values_end_spoils_only_the_runs_that_used_it() {
    let before = vec![
        done(control(), Ok(ran(true))),
        done(RunId::Real, Ok(errored())),
        done(perturbation(), Ok(ran(false))),
        done(in_process(), Err("factory panicked: x")),
    ];
    let after = after_real_value_end(
        before.clone(),
        "real drop",
        Some("drop.rs:9:9"),
        Some("   3: drop"),
        R,
    );
    let spoiled = |run: RunId, cause: &str| Done {
        run,
        result: Err(cause.to_owned()),
        at: Some("drop.rs:9:9".to_owned()),
        backtrace: Some("   3: drop".to_owned()),
    };
    assert_eq!(
        after,
        vec![
            spoiled(control(), "drop panicked: real drop"),
            spoiled(RunId::Real, "panicked: boom; then drop panicked: real drop"),
            before[2].clone(),
            before[3].clone(),
        ]
    );
}

/// A red of the evidence: run `run` gave an assertion failure.
fn red(run: RunId) -> Red {
    Red {
        reason: crate::run::Reason::Run {
            run,
            clause: None,
            got: Some(Outcome::AssertFail),
        },
        got_shown: None,
        cause: Some("expected 200".to_owned()),
        at: Some("a.rs:1:1".to_owned()),
    }
}

/// One check per outcome of the plan's call 6.
fn checks() -> Vec<VersionCheck> {
    use crate::version::{DeclaredVersion as D, Observed as O, check};
    let range = D::Range("=2.1.339".to_owned());
    let a = |s: &str| O::Answered(s.to_owned());
    vec![
        check("x:cli", &D::Any, O::NoProbe),
        check("x:cli", &range, O::NoProbe),
        check("x:cli", &range, O::NotRun),
        check("x:cli", &range, a("2.1.339")),
        check("x:cli", &range, a("2.1.340")),
        check("x:cli", &range, a("2.1.340 (x)")),
        check("x:cli", &D::Range(">=1,,<2".to_owned()), a("1.5")),
        check(
            "x:cli",
            &range,
            O::Failed {
                cause: "boom".to_owned(),
                at: None,
            },
        ),
    ]
}

#[test]
fn the_join_is_red_exactly_when_the_verdict_or_the_check_is_and_carries_a_probed_check() {
    use crate::version::CheckOutcome as C;
    let outcomes: Vec<C> = checks().into_iter().map(|c| c.outcome).collect();
    assert_eq!(outcomes.len(), 8);
    assert!(matches!(outcomes[0], C::Unversioned) && matches!(outcomes[1], C::NotChecked));
    assert!(matches!(outcomes[2], C::NotRun) && matches!(outcomes[3], C::Met(_)));
    assert!(matches!(outcomes[4], C::Outside(_)) && matches!(outcomes[5], C::NotAVersion { .. }));
    assert!(matches!(outcomes[6], C::DeclaredUnparsed { .. }));
    assert!(matches!(outcomes[7], C::ProbeFailed { .. }));
    let verdicts = || -> Vec<Result<(), Vec<Red>>> {
        vec![
            Ok(()),
            Err(vec![red(RunId::Real)]),
            Err(vec![red(RunId::Real), red(perturbation())]),
        ]
    };
    for (i, check) in checks().into_iter().enumerate() {
        for (j, verdict) in verdicts().into_iter().enumerate() {
            let red_check = check.is_red();
            let joined = join(verdict, check.clone());
            let want_reds = verdicts().swap_remove(j).err().unwrap_or_default();
            let case = format!("check {i}, verdict {j}");
            match joined {
                Ok(()) => assert!(j == 0 && !red_check, "{case}: green"),
                Err(Failure::Checked { check: c, reds }) => {
                    assert!(check.probed(), "{case}: a check without a probe");
                    assert!(j > 0 || red_check, "{case}: red");
                    assert_eq!(*c, check, "{case}");
                    assert_eq!(reds, want_reds, "{case}");
                }
                Err(Failure::Red(reds)) => {
                    assert!(!check.probed(), "{case}: a probed check dropped");
                    assert!(j > 0, "{case}: red");
                    assert_eq!(reds, want_reds, "{case}");
                }
                Err(other) => panic!("{case}: {other:?}"),
            }
        }
    }
}

#[test]
fn a_checked_failures_text_puts_the_version_reason_before_the_evidences() {
    let outside = checks().swap_remove(4);
    let failure = join(
        Err(vec![red(RunId::Real), red(perturbation())]),
        outside.clone(),
    )
    .expect_err("red");
    assert_eq!(
        failure.to_string(),
        "the version check failed:\n  \
         x:cli is 2.1.340, the claim says =2.1.339: read the changelog, then update the claim's version\n\
         the claim's evidence doesn't hold:\n  \
         the real system: needs a pass, got an assertion failure (expected 200) at a.rs:1:1\n  \
         perturbation p in the claim's process: needs an assertion failure, got an assertion failure (expected 200) at a.rs:1:1"
    );
    let only = join(Ok(()), outside).expect_err("red");
    assert_eq!(
        only.to_string(),
        "the version check failed:\n  \
         x:cli is 2.1.340, the claim says =2.1.339: read the changelog, then update the claim's version"
    );
    let failed = join(Ok(()), checks().swap_remove(7)).expect_err("red");
    assert_eq!(
        failed.to_string(),
        "the version check failed:\n  x:cli's version probe failed (boom)"
    );
    let multi = crate::version::check(
        "x:cli",
        &crate::version::DeclaredVersion::Any,
        crate::version::Observed::Failed {
            cause: "one\ntwo".to_owned(),
            at: Some("p.rs:2:2".to_owned()),
        },
    );
    assert_eq!(
        join(Ok(()), multi).expect_err("red").to_string(),
        "the version check failed:\n  x:cli's version probe failed at p.rs:2:2:\n    one\n    two"
    );
    let met = join(Err(vec![red(RunId::Real)]), checks().swap_remove(3)).expect_err("red");
    assert_eq!(
        met.to_string(),
        "the claim's evidence doesn't hold:\n  \
         the real system: needs a pass, got an assertion failure (expected 200) at a.rs:1:1"
    );
}

#[test]
fn the_header_version_field_states_what_the_probe_came_to_on_a_checked_failure() {
    use crate::report::version_field;
    use crate::version::DeclaredVersion as D;
    let range = D::Range("=2.1.339".to_owned());
    let reds = || vec![red(RunId::Real)];
    let cases = [
        (3, "=2.1.339 (x:cli is 2.1.339)"),
        (4, "=2.1.339 (x:cli is 2.1.340)"),
        (5, "=2.1.339 (its version probe answered \"2.1.340 (x)\")"),
        (7, "=2.1.339 (its version probe failed)"),
        (2, "=2.1.339 (not probed: real() failed)"),
    ];
    for (i, want) in cases {
        let failure = join(Err(reds()), checks().swap_remove(i)).expect_err("red");
        assert_eq!(version_field(&range, &failure), want, "check {i}");
    }
    for i in [0, 1] {
        let failure = join(Err(reds()), checks().swap_remove(i)).expect_err("red");
        assert_eq!(version_field(&range, &failure), "=2.1.339", "check {i}");
    }
    assert_eq!(
        version_field(&D::Range(">= 1.2, <2".to_owned()), &Failure::Red(reds())),
        ">= 1.2, <2"
    );
}
