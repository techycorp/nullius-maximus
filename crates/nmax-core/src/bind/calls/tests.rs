//! The binding's calls; texts copied from `bindings/node/ts/tests/integration/plan.test.ts`,
//! `real-judge.test.ts`, `report-text.test.ts` and the ratchet's tests.

use super::*;
use crate::events::{AssertFailure, Event};
use crate::model::{About, ClaimId, ClauseId, WorldId};
use crate::run::Outcome;

use super::super::data::{ClauseRow, ControlRef, ControlRow, RealRow, RunResult, Stated};

const TS: &Vocabulary = &Vocabulary::TS;
const PY: &Vocabulary = &Vocabulary::PYTHON;

fn geo() -> nb::Interface<u32> {
    nb::Interface {
        key: 1,
        about: crate::model::About::new("geo"),
    }
}

fn world(key: u32, id: &str) -> nb::World<u32> {
    nb::World {
        key,
        id: WorldId::new(id),
        interface: geo(),
        depends_on: vec![],
    }
}

fn stand_in(key: u32, id: &str) -> nb::WrongWorld<u32> {
    nb::WrongWorld::StandIn(world(key, id))
}

fn perturbation(key: u32, id: &str) -> nb::WrongWorld<u32> {
    nb::WrongWorld::Perturbation(world(key, id))
}

/// `real-judge.test.ts`'s control.
fn control() -> Claim {
    Claim {
        key: 3,
        id: ClaimId::new("ctl_k"),
        interface: geo(),
        control: ControlRef::None,
        faithful: vec![world(10, "f")],
        form: nb::Form::Statement {
            fails_if: vec![stand_in(11, "w")],
        },
    }
}

/// `real-judge.test.ts`'s claim: no faithful stand-in, a perturbation, the
/// control above.
fn claim() -> Claim {
    Claim {
        key: 2,
        id: ClaimId::new("geo_c"),
        interface: geo(),
        control: ControlRef::Claim {
            key: 3,
            id: ClaimId::new("ctl_k"),
        },
        faithful: vec![],
        form: nb::Form::Statement {
            fails_if: vec![perturbation(12, "p"), stand_in(11, "w")],
        },
    }
}

fn n() -> Neighbourhood {
    Neighbourhood {
        claim: claim(),
        control: Some(control()),
    }
}

fn no_probe() -> VersionInput {
    VersionInput {
        declared: DeclaredVersion::Any,
        probe: Observed::NoProbe,
    }
}

fn ctl() -> RunId {
    RunId::Control(ClaimId::new("ctl_k"))
}
fn pert() -> RunId {
    RunId::Perturbation(WorldId::new("p"))
}
fn proc() -> RunId {
    RunId::InProcess(WorldId::new("w"))
}

fn ran(run: RunId, ok: bool) -> Run {
    Run {
        run,
        result: RunResult::Rows {
            events: vec![Event {
                clause: ClauseId::new("statement"),
                site: None,
                failure: (!ok).then(|| AssertFailure {
                    cause: "no".to_owned(),
                    at: None,
                }),
            }],
            errors: vec![],
        },
        dispose: Dispose::Ok,
        at: None,
        backtrace: None,
    }
}

fn green_runs() -> Vec<Run> {
    vec![
        ran(ctl(), true),
        ran(RunId::Real, true),
        ran(pert(), false),
        ran(proc(), false),
    ]
}

fn made() -> RealValue {
    RealValue::Made {
        dispose: Dispose::Ok,
        at: None,
        backtrace: None,
    }
}

fn reasons(j: &Judged) -> Vec<String> {
    j.failure
        .as_deref()
        .unwrap_or_default()
        .lines()
        .skip(1)
        .map(str::to_owned)
        .collect()
}

#[test]
fn plan_names_the_runs_in_running_order() {
    let named = |ps: Vec<PlannedRun>| ps.into_iter().map(|p| p.name).collect::<Vec<_>>();
    let with_faithful = Claim {
        key: 2,
        id: ClaimId::new("claim"),
        interface: geo(),
        control: ControlRef::Claim {
            key: 3,
            id: ClaimId::new("k"),
        },
        faithful: vec![world(10, "f")],
        form: nb::Form::Statement {
            fails_if: vec![stand_in(11, "w"), perturbation(12, "p")],
        },
    };
    assert_eq!(
        named(plan(with_faithful.clone(), Tier::Fast)),
        vec!["faithful stand-in f", "wrong-world stand-in w"]
    );
    assert_eq!(
        named(plan(with_faithful, Tier::Real)),
        vec![
            "control k",
            "the real system",
            "perturbation p in the claim's process"
        ]
    );
    assert_eq!(
        plan(claim(), Tier::Real)
            .into_iter()
            .map(|p| p.run)
            .collect::<Vec<_>>(),
        vec![ctl(), RunId::Real, pert(), proc()]
    );
}

#[test]
fn validate_gives_the_violations_and_their_failure_text() {
    let valid = validate(n()).expect("the control is the one named");
    assert_eq!(
        valid,
        Validated {
            violations: vec![],
            failure: None
        }
    );
    let alone = validate(Neighbourhood {
        claim: claim(),
        control: None,
    });
    assert_eq!(
        alone,
        Err(
            "nmax: claim geo_c names control ctl_k (key 3), but the neighbourhood has no control"
                .to_owned()
        )
    );
    let unfaithful = validate(Neighbourhood {
        claim: Claim {
            faithful: vec![world(13, "f2")],
            ..claim()
        },
        control: Some(control()),
    })
    .expect("a neighbourhood");
    assert!(!unfaithful.violations.is_empty(), "{unfaithful:?}");
    assert_eq!(
        unfaithful.failure.as_deref().map(|f| f.lines().next()),
        Some(Some("the claim's declarations break a rule:"))
    );
}

#[test]
fn judge_is_green_on_runs_that_give_what_each_needs_and_red_with_reasons() {
    let fast = Neighbourhood {
        claim: Claim {
            control: ControlRef::None,
            faithful: vec![world(10, "f")],
            form: nb::Form::Statement {
                fails_if: vec![stand_in(11, "w")],
            },
            ..claim()
        },
        control: None,
    };
    let green = judge(
        fast.clone(),
        Tier::Fast,
        vec![
            ran(RunId::Faithful(WorldId::new("f")), true),
            ran(RunId::WrongWorld(WorldId::new("w")), false),
            ran(RunId::Unreachable(About::new("geo")), false),
        ],
        TS,
    )
    .expect("runs of the claim");
    assert!(green.green, "{green:?}");
    assert_eq!(green.failure, None);
    let red = judge(
        fast,
        Tier::Fast,
        vec![
            ran(RunId::Faithful(WorldId::new("f")), true),
            ran(RunId::WrongWorld(WorldId::new("w")), true),
            ran(RunId::Unreachable(About::new("geo")), false),
        ],
        TS,
    )
    .expect("runs of the claim");
    assert_eq!(
        (red.green, reasons(&red)),
        (
            false,
            vec!["  wrong-world stand-in w: needs an assertion failure, got a pass".to_owned()]
        )
    );
    assert!(red.block.starts_with("nmax: geo_c: runs"), "{}", red.block);
}

#[test]
fn real_skip_skips_the_real_run_after_a_control_that_failed() {
    assert_eq!(
        real_skip(n(), &RunId::Real, vec![ran(ctl(), false)], TS),
        Ok(Scheduled::Skip {
            reason: NoRow::SkippedControlFailed
        })
    );
    assert_eq!(
        real_skip(n(), &RunId::Real, vec![ran(ctl(), true)], TS),
        Ok(Scheduled::Run)
    );
    assert_eq!(real_skip(n(), &ctl(), vec![], PY), Ok(Scheduled::Run));
}

#[test]
fn judge_real_is_green_on_good_runs_and_words_a_failed_real_in_the_vocabulary() {
    let j = judge_real(n(), made(), green_runs(), no_probe(), TS).expect("runs of the claim");
    assert_eq!((j.green, j.failure.clone()), (true, None));
    let failed = || RealValue::Failed {
        message: "offline".to_owned(),
        at: Some("a.test.ts:4:9".to_owned()),
        backtrace: None,
    };
    let j = judge_real(n(), failed(), vec![], no_probe(), TS).expect("no runs");
    assert_eq!(
        reasons(&j),
        vec![
            "  control ctl_k: needs a pass, didn't run (real() failed: offline) at a.test.ts:4:9",
            "  the real system: needs a pass, didn't run (real() failed: offline) at a.test.ts:4:9",
            "  perturbation p in the claim's process: needs an assertion failure, didn't run (skipped: real() made no value)",
            "  wrong-world stand-in w in the claim's process: needs an assertion failure, didn't run (skipped: real() made no value)",
        ]
    );
    let threw = RealValue::Made {
        dispose: Dispose::Threw {
            message: "d".to_owned(),
        },
        at: Some("a.py:7".to_owned()),
        backtrace: None,
    };
    let j = judge_real(n(), threw, green_runs(), no_probe(), PY).expect("runs of the claim");
    assert_eq!(
        reasons(&j),
        vec![
            "  control ctl_k: needs a pass, didn't run (teardown raised: d) at a.py:7",
            "  the real system: needs a pass, didn't run (teardown raised: d) at a.py:7",
        ]
    );
}

#[test]
fn judge_real_refuses_runs_without_a_real_value_and_a_probe_out_of_step() {
    let failed = || RealValue::Failed {
        message: "offline".to_owned(),
        at: None,
        backtrace: None,
    };
    let pin = |probe| VersionInput {
        declared: DeclaredVersion::Range("=2.1.339".to_owned()),
        probe,
    };
    let got = vec![
        judge_real(n(), failed(), green_runs(), no_probe(), TS).map(|j| j.green),
        judge_real(
            n(),
            failed(),
            vec![],
            pin(Observed::Answered("2.1.339".to_owned())),
            TS,
        )
        .map(|j| j.green),
        judge_real(n(), made(), green_runs(), pin(Observed::NotRun), TS).map(|j| j.green),
    ];
    assert_eq!(
        got,
        vec![
            Err("nmax: 4 runs given for a real tier whose real() failed; no run happens without the real value".to_owned()),
            Err("nmax: a version probe that ran for a real tier whose real() failed; it runs only on the real value".to_owned()),
            Err("nmax: a version probe not run for a real tier whose real() made a value".to_owned()),
        ]
    );
}

#[test]
fn judge_real_joins_the_version_check() {
    let j = judge_real(
        n(),
        made(),
        green_runs(),
        VersionInput {
            declared: DeclaredVersion::Range("=2.1.339".to_owned()),
            probe: Observed::Answered("2.1.340".to_owned()),
        },
        TS,
    )
    .expect("runs of the claim");
    assert_eq!(
        (j.green, j.failure, j.version_note, j.version_field),
        (
            false,
            Some("the version check failed:\n  geo is 2.1.340, the claim says =2.1.339: read the changelog, then update the claim's version".to_owned()),
            Some("nmax: geo_c: version: geo is 2.1.340, the claim says =2.1.339: read the changelog, then update the claim's version".to_owned()),
            VersionField::Observed {
                text: "=2.1.339 (geo is 2.1.340)".to_owned()
            },
        )
    );
}

#[test]
fn validate_model_and_verdict_table_read_a_whole_model() {
    let m = Model {
        claims: vec![ModelClaim::Declared(control())],
        stand_ins: vec![world(10, "f"), world(11, "w")],
        perturbations: vec![],
        unreachable: vec![geo()],
    };
    assert_eq!(validate_model(m.clone()), vec![]);
    let unshaped = validate_model(Model {
        stand_ins: vec![world(10, "f")],
        ..m
    });
    assert_eq!(
        unshaped.iter().map(|v| v.rule.as_str()).collect::<Vec<_>>(),
        vec!["missing_stand_in"]
    );
    let row = |world: &str, outcome| ClauseRow {
        claim: ClaimId::new("ctl_k"),
        clause: ClauseId::new("statement"),
        world: WorldId::new(world),
        outcome,
    };
    let rows = RunRows {
        stand_in: vec![row("f", Outcome::Pass), row("w", Outcome::Pass)],
        ..RunRows::default()
    };
    let v =
        verdict_table(rows, ModelClaim::Declared(control()), Tier::Fast).expect("each row once");
    assert_eq!(
        v,
        Verdict {
            green: false,
            reasons: vec![
                "wrong-world stand-in w: needs an assertion failure, got a pass".to_owned(),
                "unreachable stand-in of geo: needs an assertion failure or an error, didn't run"
                    .to_owned(),
            ],
        }
    );
    let twice = RunRows {
        stand_in: vec![row("f", Outcome::Pass), row("f", Outcome::Pass)],
        ..RunRows::default()
    };
    assert_eq!(
        verdict_table(twice, ModelClaim::Declared(control()), Tier::Fast),
        Err(
            "nmax: run table: standIn row claim ctl_k, clause statement, world f given twice"
                .to_owned()
        )
    );
}

#[test]
fn table_of_runs_records_the_runs_rows() {
    let rows = table_of_runs(n(), green_runs(), TS).expect("runs of the claim");
    assert_eq!(
        rows,
        RunRows {
            stand_in: vec![],
            unreachable: vec![],
            real: vec![RealRow {
                claim: ClaimId::new("geo_c"),
                clause: ClauseId::new("statement"),
                outcome: Outcome::Pass,
            }],
            ctl: vec![ControlRow {
                claim: ClaimId::new("geo_c"),
                control: ClaimId::new("ctl_k"),
                outcome: Outcome::Pass,
            }],
            proc: vec![
                ClauseRow {
                    claim: ClaimId::new("geo_c"),
                    clause: ClauseId::new("statement"),
                    world: WorldId::new("p"),
                    outcome: Outcome::AssertFail,
                },
                ClauseRow {
                    claim: ClaimId::new("geo_c"),
                    clause: ClauseId::new("statement"),
                    world: WorldId::new("w"),
                    outcome: Outcome::AssertFail,
                },
            ],
        }
    );
}

fn header() -> Header {
    Header {
        stated: Stated::Statement("geocoding a known address returns OK".to_owned()),
        scope: "a toy geocoder in this process: no network".to_owned(),
        version: DeclaredVersion::Any,
        depends_on: vec![],
    }
}

#[test]
fn red_text_gives_the_header_the_failure_then_the_block() {
    let failure = "the claim's evidence doesn't hold:\n  wrong-world stand-in w: needs an assertion failure, got a pass";
    let declared = |text: &str| FailureText {
        text: text.to_owned(),
        version_field: VersionField::Declared,
    };
    assert_eq!(
        vec![
            red_text(
                &header(),
                &declared(failure),
                Some("nmax: geo_c: runs\n  faithful stand-in f: a pass")
            ),
            red_text(&header(), &declared("the neighbourhood is invalid"), None),
            red_text(
                &header(),
                &FailureText {
                    text: "f".to_owned(),
                    version_field: VersionField::Observed {
                        text: "=2.1.339 (geo is 2.1.340)".to_owned()
                    },
                },
                None
            ),
        ],
        vec![
            [
                "geocoding a known address returns OK",
                "  scope: a toy geocoder in this process: no network",
                "  version: any",
                "the claim's evidence doesn't hold:",
                "  wrong-world stand-in w: needs an assertion failure, got a pass",
                "nmax: geo_c: runs",
                "  faithful stand-in f: a pass",
            ]
            .join("\n"),
            "geocoding a known address returns OK\n  scope: a toy geocoder in this process: no network\n  version: any\nthe neighbourhood is invalid".to_owned(),
            "geocoding a known address returns OK\n  scope: a toy geocoder in this process: no network\n  version: =2.1.339 (geo is 2.1.340)\nf".to_owned(),
        ]
    );
}

#[test]
fn the_ratchet_counts_and_judges_in_the_vocabulary() {
    let names = |ns: &[&str]| ns.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
    assert_eq!(
        vec![
            ratchet_count(&names(&["a > nmax_assumption", "b > nmax_fast"]), TS),
            ratchet_count(
                &names(&["t.py::a::nmax_assumption", "t.py::b::nmax_fast"]),
                PY
            ),
            ratchet_count(&[], PY),
        ],
        vec![
            Counted::Counted { count: 1 },
            Counted::Counted { count: 1 },
            Counted::Refused {
                message: "pytest listed no test at all".to_owned()
            },
        ]
    );
    let ok = ratchet_judge(1, "nmax-assumptions", Some("1\n"), PY);
    assert!(matches!(ok, Ratcheted::Ok { .. }), "{ok:?}");
    let refused = ratchet_judge(2, "nmax-assumptions", Some("1\n"), PY);
    assert!(matches!(refused, Ratcheted::Refused { .. }), "{refused:?}");
}
