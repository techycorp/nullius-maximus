//! M4b, second half: Rust's verdict agrees with the Lean model on every case
//! of `spec/lean/fixtures/verdict.json`, and `plan` names exactly the rows
//! Lean's verdict reads.
//!
//! The oracle: in the `green` case every claim is green in both tiers, and
//! each other case but two changes one row of it. A row is read by (claim,
//! tier) exactly when some change of it turns Lean's verdict red. The rows
//! `plan` names must be those rows: a missing run and an extra run both
//! fail. Lean's verdicts decide, not Rust's, so this can't hold by
//! construction. A planned run is read per clause (Decision 37): a faithful
//! or real run on each of the claim's clauses; a wrong-world, in-process or
//! perturbation run on the clause its wrong world is listed under, and, for
//! isolation (writer's call 3), on every other clause that doesn't need
//! that one; an unreachable or control run whole. The cases named `world: `
//! (two-clause stories, some changing several rows) are compared on their
//! verdicts only.

mod fixture_reader;

use std::collections::{BTreeMap, BTreeSet};

use fixture_reader::{VerdictCase, load, verdict_file};
use nmax_core::{
    About, Claim, ClaimId, ClauseId, Model, Outcome, Reason, RunId, RunTable, Tier, WorldId, plan,
};
use serde_json::json;

/// The cases Lean writes today; a truncated or regenerated file changes it.
const CASES: usize = 918;
/// The cases that change more than one row of `green`.
const WHOLE_TABLE: [&str; 2] = ["every row error", "every row missing"];
/// The worlds told as stories (two-clause claims): each changes one or
/// more rows of `green`, and only the verdicts are compared.
const WORLD: &str = "world: ";

fn is_one_row(name: &str) -> bool {
    name != "green" && !WHOLE_TABLE.contains(&name) && !name.starts_with(WORLD)
}

const TIERS: [Tier; 2] = [Tier::Fast, Tier::Real];

fn verdict(tier: Tier, t: &RunTable, c: &Claim) -> Result<(), Vec<Reason>> {
    nmax_core::verdict(t, c, tier)
}

fn lean(case: &VerdictCase, tier: Tier, c: &ClaimId) -> bool {
    let v = case.verdicts[c];
    match tier {
        Tier::Fast => v.fast,
        Tier::Real => v.real_tier,
    }
}

/// A row of a run table, by table and key.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Row {
    StandIn(ClaimId, ClauseId, WorldId),
    Unreachable(ClaimId, About),
    Real(ClaimId, ClauseId),
    Ctl(ClaimId, ClaimId),
    Proc(ClaimId, ClauseId, WorldId),
}

/// How a verdict reads a row: the run's own demand on a clause (`None`: the
/// whole run), or isolation, for a wrong world filed under the first clause,
/// on the second.
#[derive(Clone, Debug)]
enum Read {
    Own(Option<ClauseId>),
    Isolation(ClauseId, ClauseId),
}

/// The reason a read row that fails gives, as the oracle expects it.
fn reason(c: &Claim, run: RunId, read: Read, got: Option<Outcome>) -> Reason {
    match read {
        Read::Own(clause) => Reason::Run {
            run,
            clause: named(c, clause),
            got,
        },
        Read::Isolation(filed, clause) => Reason::Isolation {
            run,
            filed,
            clause,
            got,
        },
    }
}

/// The rows of claim `c`'s planned run `run`, each with how it is read.
fn run_rows(c: &Claim, run: &RunId) -> Vec<(Row, Read)> {
    let mut clauses: Vec<ClauseId> = Vec::new();
    for k in &c.clauses {
        if !clauses.contains(k) {
            clauses.push(k.clone());
        }
    }
    let isolation = |row: &dyn Fn(&ClauseId) -> Row, k: ClauseId| -> Vec<(Row, Read)> {
        let mut out = vec![(row(&k), Read::Own(Some(k.clone())))];
        for j in &clauses {
            if j != &k && !c.needs.contains(&(j.clone(), k.clone())) {
                out.push((row(j), Read::Isolation(k.clone(), j.clone())));
            }
        }
        out
    };
    let id = &c.id;
    let listed = |g: &WorldId| -> Vec<ClauseId> {
        let mut ks = Vec::new();
        for (k, f) in c.fails_if().iter().chain(c.perturbs()) {
            if f == g && !ks.contains(k) {
                ks.push(k.clone());
            }
        }
        ks
    };
    match run {
        RunId::Faithful(g) => c
            .clauses
            .iter()
            .map(|k| {
                (
                    Row::StandIn(id.clone(), k.clone(), g.clone()),
                    Read::Own(Some(k.clone())),
                )
            })
            .collect(),
        RunId::WrongWorld(g) => listed(g)
            .into_iter()
            .flat_map(|k| isolation(&|j| Row::StandIn(id.clone(), j.clone(), g.clone()), k))
            .collect(),
        RunId::Real => c
            .clauses
            .iter()
            .map(|k| (Row::Real(id.clone(), k.clone()), Read::Own(Some(k.clone()))))
            .collect(),
        RunId::InProcess(g) | RunId::Perturbation(g) => listed(g)
            .into_iter()
            .flat_map(|k| isolation(&|j| Row::Proc(id.clone(), j.clone(), g.clone()), k))
            .collect(),
        RunId::Unreachable(a) => vec![(Row::Unreachable(id.clone(), a.clone()), Read::Own(None))],
        RunId::Control(k) => vec![(Row::Ctl(id.clone(), k.clone()), Read::Own(None))],
    }
}

/// The clause a reason names: none for a one-clause claim.
fn named(c: &Claim, clause: Option<ClauseId>) -> Option<ClauseId> {
    let mut distinct = c.clauses.clone();
    distinct.sort();
    distinct.dedup();
    if distinct.len() == 1 { None } else { clause }
}

fn rows(t: &RunTable) -> BTreeMap<Row, Outcome> {
    let stand_in = t
        .stand_in
        .iter()
        .map(|((c, k, g), o)| (Row::StandIn(c.clone(), k.clone(), g.clone()), *o));
    let unreachable = t
        .unreachable
        .iter()
        .map(|((c, a), o)| (Row::Unreachable(c.clone(), a.clone()), *o));
    let real = t
        .real
        .iter()
        .map(|((c, k), o)| (Row::Real(c.clone(), k.clone()), *o));
    let ctl = t
        .ctl
        .iter()
        .map(|((c, k), o)| (Row::Ctl(c.clone(), k.clone()), *o));
    let proc = t
        .proc
        .iter()
        .map(|((c, k, g), o)| (Row::Proc(c.clone(), k.clone(), g.clone()), *o));
    stand_in
        .chain(unreachable)
        .chain(real)
        .chain(ctl)
        .chain(proc)
        .collect()
}

/// The rows where `a` and `b` differ, with `b`'s value.
fn changed(a: &BTreeMap<Row, Outcome>, b: &BTreeMap<Row, Outcome>) -> Vec<(Row, Option<Outcome>)> {
    let keys: BTreeSet<&Row> = a.keys().chain(b.keys()).collect();
    keys.into_iter()
        .filter(|k| a.get(k) != b.get(k))
        .map(|k| (k.clone(), b.get(k).copied()))
        .collect()
}

fn fixtures() -> (Model, Vec<VerdictCase>) {
    let (m, cases) = verdict_file(&load("verdict.json").unwrap()).unwrap();
    assert_eq!(cases.len(), CASES, "number of fixture cases");
    (m, cases)
}

#[test]
fn verdicts_agree_with_lean_on_every_fixture_case() {
    let (m, cases) = fixtures();
    let mut disagree = Vec::new();
    for case in &cases {
        for c in &m.claims {
            for tier in TIERS {
                let rust = verdict(tier, &case.table, c);
                assert_ne!(
                    rust,
                    Err(vec![]),
                    "{}: {} {tier:?}: empty Err",
                    case.name,
                    c.id
                );
                if rust.is_ok() != lean(case, tier, &c.id) {
                    disagree.push(format!("{}: {} {tier:?}: rust {rust:?}", case.name, c.id));
                }
            }
        }
    }
    assert!(
        disagree.is_empty(),
        "{} disagree:\n{}",
        disagree.len(),
        disagree.join("\n")
    );
}

#[test]
fn plan_names_exactly_the_rows_lean_reads() {
    let (m, cases) = fixtures();
    let green = cases
        .iter()
        .find(|c| c.name == "green")
        .expect("a green case");
    for c in &m.claims {
        for tier in TIERS {
            assert!(lean(green, tier, &c.id), "green: {} {tier:?} is red", c.id);
        }
    }
    let base = rows(&green.table);
    let mut read_tier: BTreeMap<(ClaimId, &str), BTreeSet<Row>> = BTreeMap::new();
    let mut one_row = 0;
    let mut changed_rows: BTreeSet<Row> = BTreeSet::new();
    for case in &cases {
        if !is_one_row(&case.name) {
            continue;
        }
        let diff = changed(&base, &rows(&case.table));
        assert_eq!(
            diff.len(),
            1,
            "{}: changes {} rows of green",
            case.name,
            diff.len()
        );
        one_row += 1;
        let (r, _) = &diff[0];
        changed_rows.insert(r.clone());
        for c in &m.claims {
            for tier in TIERS {
                if !lean(case, tier, &c.id) {
                    read_tier
                        .entry((c.id.clone(), tier_name(tier)))
                        .or_default()
                        .insert(r.clone());
                }
            }
        }
    }
    let worlds = cases.iter().filter(|c| c.name.starts_with(WORLD)).count();
    assert_eq!(worlds, 6, "world cases");
    assert_eq!(one_row, CASES - 1 - WHOLE_TABLE.len() - worlds);
    assert!(!read_tier.is_empty());
    // Every row of green is changed by some case, so no row escapes the
    // oracle; and each table holds rows no plan names, so the oracle also
    // sees the verdict ignore them.
    let missed: Vec<&Row> = base.keys().filter(|r| !changed_rows.contains(r)).collect();
    assert!(
        missed.is_empty(),
        "rows of green no case changes: {missed:?}"
    );
    let planned: BTreeSet<Row> = m
        .claims
        .iter()
        .flat_map(|c| {
            TIERS.iter().flat_map(move |&t| {
                plan(c, t)
                    .into_iter()
                    .flat_map(move |r| run_rows(c, &r).into_iter().map(|(row, _)| row))
            })
        })
        .collect();
    let unread: Vec<&Row> = base.keys().filter(|r| !planned.contains(r)).collect();
    for table in ["stand_in", "unreachable", "ctl", "proc"] {
        assert!(
            unread.iter().any(|r| table_name(r) == table),
            "no unread {table} row in green"
        );
    }
    for c in &m.claims {
        for tier in TIERS {
            let planned = plan(c, tier);
            let runs: BTreeSet<String> = planned.iter().map(|r| format!("{r:?}")).collect();
            assert_eq!(
                runs.len(),
                planned.len(),
                "{} {tier:?}: plan repeats a run",
                c.id
            );
            let listed: Vec<Row> = planned
                .iter()
                .flat_map(|r| run_rows(c, r).into_iter().map(|(row, _)| row))
                .collect();
            let set: BTreeSet<Row> = listed.iter().cloned().collect();
            assert_eq!(
                set.len(),
                listed.len(),
                "{} {tier:?}: two planned runs share a row",
                c.id
            );
            let lean_reads = read_tier
                .get(&(c.id.clone(), tier_name(tier)))
                .cloned()
                .unwrap_or_default();
            assert_eq!(
                set, lean_reads,
                "{} {tier:?}: planned rows vs rows Lean reads",
                c.id
            );
        }
    }
}

fn table_name(r: &Row) -> &'static str {
    match r {
        Row::StandIn(..) => "stand_in",
        Row::Unreachable(..) => "unreachable",
        Row::Real(..) => "real",
        Row::Ctl(..) => "ctl",
        Row::Proc(..) => "proc",
    }
}

fn tier_name(t: Tier) -> &'static str {
    match t {
        Tier::Fast => "fast",
        Tier::Real => "real_tier",
    }
}

#[test]
fn a_one_row_change_gives_exactly_that_reason() {
    let (m, cases) = fixtures();
    let green = cases.iter().find(|c| c.name == "green").unwrap();
    let base = rows(&green.table);
    let mut checked = 0;
    for case in &cases {
        if !is_one_row(&case.name) {
            continue;
        }
        let diff = changed(&base, &rows(&case.table));
        assert_eq!(diff.len(), 1, "{}: not a one-row case", case.name);
        let (r, got) = diff[0].clone();
        for c in &m.claims {
            for tier in TIERS {
                let Err(reasons) = verdict(tier, &case.table, c) else {
                    continue;
                };
                let (run, read) = plan(c, tier)
                    .into_iter()
                    .find_map(|p| {
                        run_rows(c, &p)
                            .into_iter()
                            .find(|(row, _)| row == &r)
                            .map(|(_, k)| (p, k))
                    })
                    .unwrap_or_else(|| {
                        panic!("{}: {} {tier:?} red on an unplanned row", case.name, c.id)
                    });
                assert_eq!(
                    reasons,
                    vec![reason(c, run, read, got)],
                    "{}: {} {tier:?}",
                    case.name,
                    c.id
                );
                checked += 1;
            }
        }
    }
    assert!(checked > 0);
}

#[test]
fn with_every_row_missing_each_planned_run_is_a_reason() {
    let (m, cases) = fixtures();
    let missing = cases
        .iter()
        .find(|c| c.name == "every row missing")
        .unwrap();
    assert!(rows(&missing.table).is_empty());
    for c in &m.claims {
        for tier in TIERS {
            let want: Vec<Reason> = plan(c, tier)
                .into_iter()
                .flat_map(|run| {
                    run_rows(c, &run)
                        .into_iter()
                        .map(move |(_, read)| reason(c, run.clone(), read, None))
                })
                .collect();
            let want = if want.is_empty() { Ok(()) } else { Err(want) };
            assert_eq!(verdict(tier, &missing.table, c), want, "{} {tier:?}", c.id);
        }
    }
}

/// A well-formed one-case file, for the reader's own tests.
fn one_case() -> serde_json::Value {
    json!({
        "format": "v5",
        "model": {
            "claims": [{"id": "c0", "about": "a0", "clauses": ["k0"], "needs": [],
                "evidence": {"kind": "unverified.source"}}],
            "stand_ins": [], "perturbations": [], "unreachable": []
        },
        "cases": [{
            "name": "x",
            "run": {
                "stand_in": [{"claim": "c0", "clause": "k0", "world": "w0", "outcome": "pass"}],
                "unreachable": [], "real": [{"claim": "c0", "clause": "k0", "outcome": "error"}],
                "ctl": [], "proc": []
            },
            "verdicts": [{"claim": "c0", "fast": true, "real_tier": false}]
        }]
    })
}

fn rejected(v: serde_json::Value, expect: &str) {
    match verdict_file(&v) {
        Ok(_) => panic!("accepted, expected an error containing {expect:?}"),
        Err(e) => assert!(e.contains(expect), "error {e:?} lacks {expect:?}"),
    }
}

#[test]
fn reader_accepts_a_well_formed_file() {
    let (m, cases) = verdict_file(&one_case()).unwrap();
    assert_eq!(m.claims.len(), 1);
    assert_eq!(cases[0].table.stand_in.len(), 1);
    assert_eq!(
        cases[0].table.real[&(ClaimId::from("c0"), ClauseId::from("k0"))],
        Outcome::Error
    );
}

#[test]
fn reader_rejects_a_repeated_row_key() {
    let mut v = one_case();
    v["cases"][0]["run"]["real"]
        .as_array_mut()
        .unwrap()
        .push(json!({"claim": "c0", "clause": "k0", "outcome": "pass"}));
    rejected(v, "row key repeated");
}

#[test]
fn reader_rejects_an_unknown_outcome() {
    let mut v = one_case();
    v["cases"][0]["run"]["stand_in"][0]["outcome"] = json!("skipped");
    rejected(v, "unknown outcome");
}

#[test]
fn reader_rejects_a_row_with_another_tables_keys() {
    let mut v = one_case();
    v["cases"][0]["run"]["real"][0]["world"] = json!("w0");
    rejected(v, "unknown key \"world\"");
}

#[test]
fn reader_rejects_a_missing_verdict() {
    let mut v = one_case();
    v["cases"][0]["verdicts"] = json!([]);
    rejected(v, "not exactly one per claim");
}

#[test]
fn reader_rejects_a_verdict_for_no_claim() {
    let mut v = one_case();
    v["cases"][0]["verdicts"]
        .as_array_mut()
        .unwrap()
        .push(json!({"claim": "c9", "fast": true, "real_tier": true}));
    rejected(v, "not exactly one per claim");
}
