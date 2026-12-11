//! M4b, first half: Rust's `validate` agrees with the Lean model on every
//! case of `spec/lean/fixtures/validate.json`, compared as sets.

mod fixture_reader;

use std::collections::BTreeSet;

use fixture_reader::{load, validate_cases};
use nmax_core::validate;
use serde_json::json;

/// The cases Lean writes today; a truncated or regenerated file changes it.
const CASES: usize = 898;

#[test]
fn validate_agrees_with_lean_on_every_fixture_case() {
    let cases = validate_cases(&load("validate.json").unwrap()).unwrap();
    assert_eq!(cases.len(), CASES, "number of fixture cases");
    let mut disagree = Vec::new();
    for case in &cases {
        let rust: BTreeSet<_> = validate(&case.model).into_iter().collect();
        if rust != case.errors {
            disagree.push(format!(
                "{}:\n  lean: {:?}\n  rust: {:?}",
                case.name, case.errors, rust
            ));
        }
    }
    assert!(
        disagree.is_empty(),
        "{} of {} cases disagree:\n{}",
        disagree.len(),
        cases.len(),
        disagree.join("\n")
    );
}

/// A well-formed one-case file, for the reader's own tests.
fn one_case() -> serde_json::Value {
    json!({
        "format": "v5",
        "cases": [{
            "name": "x", "has_duplicate_ids": false,
            "model": {
                "claims": [{"id": "c0", "about": "a0", "clauses": ["k0", "k1"],
                    "needs": [{"clause": "k1", "needs": "k0"}],
                    "evidence": {"kind": "verified.test", "control": null,
                        "faithful": ["w0"], "fails_if": [{"clause": "k0", "stand_in": "w1"}],
                        "perturbs": [{"clause": "k1", "perturbation": "w2"}]}}],
                "stand_ins": [{"id": "w0", "about": "a0"}, {"id": "w1", "about": "a0"}],
                "perturbations": [{"id": "w2", "about": "a0"}],
                "unreachable": ["a0"]
            },
            "errors": [{"rule": "both_roles", "stand_in": "w1", "claim": "c0"}]
        }]
    })
}

fn rejected(v: serde_json::Value, expect: &str) {
    match validate_cases(&v) {
        Ok(_) => panic!("accepted, expected an error containing {expect:?}"),
        Err(e) => assert!(e.contains(expect), "error {e:?} lacks {expect:?}"),
    }
}

#[test]
fn reader_accepts_a_well_formed_file() {
    let cases = validate_cases(&one_case()).unwrap();
    assert_eq!(cases.len(), 1);
    assert_eq!(cases[0].errors.len(), 1);
}

#[test]
fn reader_rejects_an_unknown_key() {
    let mut v = one_case();
    v["cases"][0]["model"]["stand_ins"][0]["encodes"] = json!([]);
    rejected(v, "unknown key \"encodes\"");
}

#[test]
fn reader_rejects_a_missing_key() {
    let mut v = one_case();
    v["cases"][0]["model"]["claims"][0]["evidence"]
        .as_object_mut()
        .unwrap()
        .remove("faithful");
    rejected(v, "missing key \"faithful\"");
}

#[test]
fn reader_rejects_a_wrong_type() {
    let mut v = one_case();
    v["cases"][0]["has_duplicate_ids"] = json!("no");
    rejected(v, "not a bool");
}

#[test]
fn reader_rejects_an_id_of_the_wrong_role() {
    let mut v = one_case();
    v["cases"][0]["errors"][0]["stand_in"] = json!("c1");
    rejected(v, "is not a w-ID");
}

#[test]
fn reader_rejects_an_error_with_another_rules_keys() {
    let mut v = one_case();
    v["cases"][0]["errors"][0]["control"] = json!("c0");
    rejected(v, "unknown key \"control\"");
}

#[test]
fn reader_rejects_an_unknown_rule() {
    let mut v = one_case();
    v["cases"][0]["errors"][0]["rule"] = json!("not_encoded");
    rejected(v, "unknown rule");
}

#[test]
fn reader_rejects_the_unfrozen_note() {
    let mut v = one_case();
    v["note"] = json!("unstable");
    rejected(v, "unknown key \"note\"");
}

#[test]
fn reader_rejects_another_format() {
    let mut v = one_case();
    v["format"] = json!("v3");
    rejected(v, "expected \"v5\"");
}

#[test]
fn reader_accepts_needs_perturbs_and_perturbations() {
    let cases = validate_cases(&one_case()).unwrap();
    let m = &cases[0].model;
    assert_eq!(m.claims[0].needs, vec![("k1".into(), "k0".into())]);
    assert_eq!(m.claims[0].perturbs(), [("k1".into(), "w2".into())]);
    assert_eq!(m.perturbations.len(), 1);
}

#[test]
fn reader_rejects_a_claim_without_needs_key() {
    let mut v = one_case();
    v["cases"][0]["model"]["claims"][0]
        .as_object_mut()
        .unwrap()
        .remove("needs");
    rejected(v, "missing key \"needs\"");
}

#[test]
fn reader_rejects_the_retired_rule_4a() {
    let mut v = one_case();
    v["cases"][0]["errors"][0] = json!({"rule": "no_fails_if", "claim": "c0"});
    rejected(v, "unknown rule \"no_fails_if\"");
}

#[test]
fn reader_rejects_a_clause_id_of_the_wrong_role() {
    let mut v = one_case();
    v["cases"][0]["model"]["claims"][0]["evidence"]["fails_if"][0]["clause"] = json!("w1");
    rejected(v, "is not a k-ID");
}

#[test]
fn reader_rejects_a_claim_without_clauses_key() {
    let mut v = one_case();
    v["cases"][0]["model"]["claims"][0]
        .as_object_mut()
        .unwrap()
        .remove("clauses");
    rejected(v, "missing key \"clauses\"");
}

#[test]
fn reader_rejects_a_repeated_case_name() {
    let mut v = one_case();
    let case = v["cases"][0].clone();
    v["cases"].as_array_mut().unwrap().push(case);
    rejected(v, "empty or repeated");
}
