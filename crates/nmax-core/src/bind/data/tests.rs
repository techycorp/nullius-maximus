//! The conversions to the core's types; refusal texts copied from
//! `bindings/node/ts/tests/integration/misspelt-keys.test.ts` and
//! `events-to-table.test.ts`, the header's from `report-text.test.ts`.

use super::*;
use crate::events::AssertFailure;
use crate::model::{Claim as ModelClaim_, Model as ModelOf};
use crate::{WorldDecl, validate};

const TS: &Vocabulary = &Vocabulary::TS;
const PY: &Vocabulary = &Vocabulary::PYTHON;

fn geo() -> nb::Interface<u32> {
    nb::Interface {
        key: 1,
        about: About::new("geo"),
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

fn claim(key: u32, id: &str, control: ControlRef) -> Claim {
    Claim {
        key,
        id: ClaimId::new(id),
        interface: geo(),
        control,
        faithful: vec![world(10, "f")],
        form: nb::Form::Statement {
            fails_if: vec![nb::WrongWorld::StandIn(world(11, "w"))],
        },
    }
}

fn with_control() -> Claim {
    claim(
        2,
        "c",
        ControlRef::Claim {
            key: 3,
            id: ClaimId::new("k"),
        },
    )
}

#[test]
fn claim_data_keeps_the_declaration_and_names_the_control_by_id() {
    let d = claim_data(with_control());
    assert_eq!(
        d,
        nb::ClaimData {
            key: 2,
            id: ClaimId::new("c"),
            interface: geo(),
            control: Some(ClaimId::new("k")),
            faithful: vec![world(10, "f")],
            form: nb::Form::Statement {
                fails_if: vec![nb::WrongWorld::StandIn(world(11, "w"))],
            },
        }
    );
}

#[test]
fn declarations_refuse_a_control_the_claim_doesnt_name() {
    let control = claim(3, "k", ControlRef::None);
    let got = vec![
        declarations(Neighbourhood {
            claim: with_control(),
            control: Some(control.clone()),
        })
        .map(|(c, k)| (c.id.to_string(), k.map(|k| k.id.to_string()))),
        declarations(Neighbourhood {
            claim: claim(2, "c", ControlRef::None),
            control: None,
        })
        .map(|(c, k)| (c.id.to_string(), k.map(|k| k.id.to_string()))),
        declarations(Neighbourhood {
            claim: with_control(),
            control: None,
        })
        .map(|_| (String::new(), None)),
        declarations(Neighbourhood {
            claim: with_control(),
            control: Some(Claim {
                key: 4,
                ..control.clone()
            }),
        })
        .map(|_| (String::new(), None)),
        declarations(Neighbourhood {
            claim: claim(2, "c", ControlRef::None),
            control: Some(control),
        })
        .map(|_| (String::new(), None)),
    ];
    assert_eq!(
        got,
        vec![
            Ok(("c".to_owned(), Some("k".to_owned()))),
            Ok(("c".to_owned(), None)),
            Err("nmax: claim c names control k (key 3), but the neighbourhood has no control".to_owned()),
            Err("nmax: claim c names control k (key 3), but the neighbourhood's control is k (key 4)".to_owned()),
            Err("nmax: claim c has no control, but the neighbourhood gives control k (key 3)".to_owned()),
        ]
    );
}

#[test]
fn a_model_takes_declared_claims_through_claim_of_and_raw_ones_as_given() {
    let raw = RawClaim {
        id: ClaimId::new("s"),
        about: About::new("geo"),
        clauses: vec![ClauseId::new("statement")],
        needs: vec![],
        evidence: RawEvidence::Tested {
            control: ControlRef::Claim {
                key: 9,
                id: ClaimId::new("k"),
            },
            faithful: vec![WorldId::new("f")],
            fails_if: vec![(ClauseId::new("statement"), WorldId::new("w"))],
            perturbs: vec![],
        },
    };
    let m = model(Model {
        claims: vec![
            ModelClaim::Declared(with_control()),
            ModelClaim::Raw(raw),
            ModelClaim::Raw(RawClaim {
                id: ClaimId::new("q"),
                about: About::new("geo"),
                clauses: vec![],
                needs: vec![],
                evidence: RawEvidence::Source,
            }),
        ],
        stand_ins: vec![world(10, "f")],
        perturbations: vec![world(12, "p")],
        unreachable: vec![geo()],
    });
    assert_eq!(
        m,
        ModelOf {
            claims: vec![
                nb::claim_of(&claim_data(with_control())),
                ModelClaim_ {
                    id: ClaimId::new("s"),
                    about: About::new("geo"),
                    clauses: vec![ClauseId::new("statement")],
                    needs: vec![],
                    evidence: Evidence::VerifiedTest {
                        control: Some(ClaimId::new("k")),
                        faithful: vec![WorldId::new("f")],
                        fails_if: vec![(ClauseId::new("statement"), WorldId::new("w"))],
                        perturbs: vec![],
                    },
                },
                ModelClaim_ {
                    id: ClaimId::new("q"),
                    about: About::new("geo"),
                    clauses: vec![],
                    needs: vec![],
                    evidence: Evidence::UnverifiedSource,
                },
            ],
            stand_ins: vec![WorldDecl {
                id: WorldId::new("f"),
                about: About::new("geo"),
            }],
            perturbations: vec![WorldDecl {
                id: WorldId::new("p"),
                about: About::new("geo"),
            }],
            unreachable: vec![About::new("geo")],
        }
    );
}

#[test]
fn a_violation_names_its_rule_its_ids_and_its_text() {
    let m = crate::Model {
        claims: vec![nb::claim_of(&claim_data(with_control()))],
        stand_ins: vec![],
        perturbations: vec![],
        unreachable: vec![],
    };
    let errors = validate(&m);
    let first = errors.first().expect("an invalid model");
    let v = violation(first);
    assert_eq!(v.rule, first.rule());
    assert_eq!(v.text, first.to_string());
    let missing = errors
        .iter()
        .find(|e| matches!(e, ValidationError::MissingStandIn { .. }))
        .expect("a missing stand-in");
    assert_eq!(
        violation(missing),
        Violation {
            rule: missing.rule().to_owned(),
            claim: Some("c".to_owned()),
            stand_in: Some("w".to_owned()),
            text: missing.to_string(),
            ..Violation::default()
        }
    );
}

fn rows_run(run: RunId, events: Vec<Event<String>>, errors: Vec<Errored>) -> Run {
    Run {
        run,
        result: RunResult::Rows { events, errors },
        dispose: Dispose::Ok,
        at: None,
        backtrace: None,
    }
}

fn clauses() -> Clauses {
    let c = claim_data(with_control());
    Clauses::of(&c, None)
}

#[test]
fn done_folds_events_records_errors_and_words_them_in_the_vocabulary() {
    let failed = Event {
        clause: ClauseId::new("statement"),
        site: Some("a.py:3".to_owned()),
        failure: Some(AssertFailure {
            cause: "no".to_owned(),
            at: None,
        }),
    };
    let r = rows_run(
        RunId::Faithful(WorldId::new("f")),
        vec![failed],
        vec![Errored::Threw {
            message: "boom".to_owned(),
        }],
    );
    let ts = done(r.clone(), &clauses(), TS).expect("a run of the claim");
    let py = done(r, &clauses(), PY).expect("a run of the claim");
    let causes = |d: &Done<String>| {
        d.result
            .as_ref()
            .map(|ran| ran.run.errors().to_vec())
            .unwrap_or_default()
    };
    assert_eq!(
        (causes(&ts), causes(&py)),
        (
            vec!["threw: boom".to_owned()],
            vec!["raised: boom".to_owned()]
        )
    );
    assert_eq!(ts.run, RunId::Faithful(WorldId::new("f")));
}

#[test]
fn done_gives_a_no_row_its_cause_and_a_raising_end_spoils_the_run() {
    let no_row = Run {
        run: RunId::WrongWorld(WorldId::new("w")),
        result: RunResult::NoRow {
            reason: NoRow::FactoryEnded {
                message: "m".to_owned(),
            },
        },
        dispose: Dispose::Ok,
        at: Some("a.py:9".to_owned()),
        backtrace: None,
    };
    let spoiled = Run {
        dispose: Dispose::Threw {
            message: "d".to_owned(),
        },
        ..rows_run(
            RunId::Faithful(WorldId::new("f")),
            vec![Event {
                clause: ClauseId::new("statement"),
                site: None,
                failure: None,
            }],
            vec![],
        )
    };
    let got: Vec<Result<String, String>> = [
        done(no_row.clone(), &clauses(), TS),
        done(no_row, &clauses(), PY),
        done(spoiled.clone(), &clauses(), TS),
        done(spoiled, &clauses(), PY),
    ]
    .into_iter()
    .map(|d| d.map(|d| d.result.err().unwrap_or_default()))
    .collect();
    assert_eq!(
        got,
        vec![
            Ok("factory threw: m".to_owned()),
            Ok("factory raised: m".to_owned()),
            Ok("dispose threw: d".to_owned()),
            Ok("teardown raised: d".to_owned()),
        ]
    );
}

#[test]
fn done_refuses_a_run_of_a_control_the_claim_doesnt_have() {
    let r = rows_run(RunId::Control(ClaimId::new("k")), vec![], vec![]);
    let c = claim_data(claim(2, "geo_c", ControlRef::None));
    assert_eq!(
        done(r, &Clauses::of(&c, None), TS).map(|d| d.run),
        Err("nmax: a run of control k, which isn't claim geo_c's control".to_owned())
    );
}

#[test]
fn no_row_words_each_kind_in_the_vocabulary() {
    let got: Vec<String> = [
        NoRow::RealFailed {
            message: "offline".to_owned(),
        },
        NoRow::FactoryFailed {
            message: "m".to_owned(),
        },
        NoRow::FactoryEnded {
            message: "m".to_owned(),
        },
        NoRow::SkippedNoValue,
        NoRow::SkippedControlFailed,
    ]
    .iter()
    .flat_map(|n| [no_row(n, TS), no_row(n, PY)])
    .collect();
    assert_eq!(
        got,
        vec![
            "real() failed: offline",
            "real() failed: offline",
            "factory failed: m",
            "factory failed: m",
            "factory threw: m",
            "factory raised: m",
            "skipped: real() made no value",
            "skipped: real() made no value",
            "skipped: the control failed",
            "skipped: the control failed",
        ]
    );
}

fn clause_row(world: &str, outcome: Outcome) -> ClauseRow {
    ClauseRow {
        claim: ClaimId::new("c"),
        clause: ClauseId::new("statement"),
        world: WorldId::new(world),
        outcome,
    }
}

#[test]
fn a_tables_rows_round_trip_and_a_row_given_twice_is_refused() {
    let rows = RunRows {
        stand_in: vec![
            clause_row("f", Outcome::Pass),
            clause_row("w", Outcome::AssertFail),
        ],
        unreachable: vec![UnreachableRow {
            claim: ClaimId::new("c"),
            about: About::new("geo"),
            outcome: Outcome::Error,
        }],
        real: vec![RealRow {
            claim: ClaimId::new("c"),
            clause: ClauseId::new("statement"),
            outcome: Outcome::Pass,
        }],
        ctl: vec![ControlRow {
            claim: ClaimId::new("c"),
            control: ClaimId::new("k"),
            outcome: Outcome::Pass,
        }],
        proc: vec![clause_row("w", Outcome::AssertFail)],
    };
    let t = table(rows.clone()).expect("no row given twice");
    assert_eq!(t.stand_in.len(), 2);
    assert_eq!(rows_of(t), rows);
    let twice = RunRows {
        stand_in: vec![
            clause_row("f", Outcome::Pass),
            clause_row("f", Outcome::AssertFail),
        ],
        ..RunRows::default()
    };
    assert_eq!(
        table(twice),
        Err(
            "nmax: run table: standIn row claim c, clause statement, world f given twice"
                .to_owned()
        )
    );
}

fn header_of(stated: Stated, version: DeclaredVersion, depends_on: Vec<Dependency>) -> Header {
    Header {
        stated,
        scope: "a toy geocoder in this process: no network".to_owned(),
        version,
        depends_on,
    }
}

#[test]
fn a_header_gives_what_the_claim_states_its_scope_version_and_dependencies() {
    let statement = header_of(
        Stated::Statement("geocoding a known address returns OK".to_owned()),
        DeclaredVersion::Any,
        vec![],
    );
    let clauses = header_of(
        Stated::Clauses(vec![
            ("K".to_owned(), "one".to_owned()),
            ("J".to_owned(), "two".to_owned()),
        ]),
        DeclaredVersion::Range(">=1.2, <2".to_owned()),
        vec![Dependency {
            id: "answers_are_stateless".to_owned(),
            statement: "the geocoder keeps no state".to_owned(),
        }],
    );
    assert_eq!(
        vec![
            header(&statement),
            header(&clauses),
            header_with_version(&statement, "=2.1.339 (geo is 2.1.340)"),
        ],
        vec![
            "geocoding a known address returns OK\n  scope: a toy geocoder in this process: no network\n  version: any".to_owned(),
            [
                "K: one",
                "J: two",
                "  scope: a toy geocoder in this process: no network",
                "  version: >=1.2, <2",
                "  depends on assumption answers_are_stateless: the geocoder keeps no state",
            ]
            .join("\n"),
            "geocoding a known address returns OK\n  scope: a toy geocoder in this process: no network\n  version: =2.1.339 (geo is 2.1.340)".to_owned(),
        ]
    );
}
