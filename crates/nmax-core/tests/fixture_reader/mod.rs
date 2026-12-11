//! A strict reader for the Lean fixtures (`spec/lean/fixtures`), written by
//! `spec/lean/Nullius/Fixture.lean`. Every object must have exactly its
//! known keys, with the expected types; IDs carry their role's prefix
//! (`c`, `w` for stand-ins and perturbations, `a`, `k` for clauses) and digits.
//! Format v5 only. Any slip names the place it happened.

#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use nmax_core::{
    About, Claim, ClaimId, ClauseId, Evidence, Model, Outcome, RunTable, ValidationError,
    WorldDecl, WorldId,
};
use serde_json::{Map, Value};

pub type Read<T> = Result<T, String>;

/// `spec/lean/fixtures/<name>`.
pub fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../spec/lean/fixtures")
        .join(name)
}

pub fn load(name: &str) -> Read<Value> {
    let path = fixture_path(name);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// The object at `at`, which must have exactly `keys`.
pub fn object<'a>(v: &'a Value, keys: &[&str], at: &str) -> Read<&'a Map<String, Value>> {
    let obj = v
        .as_object()
        .ok_or_else(|| format!("{at}: not an object"))?;
    let have: BTreeSet<&str> = obj.keys().map(String::as_str).collect();
    let want: BTreeSet<&str> = keys.iter().copied().collect();
    if let Some(extra) = have.difference(&want).next() {
        return Err(format!("{at}: unknown key {extra:?}"));
    }
    if let Some(missing) = want.difference(&have).next() {
        return Err(format!("{at}: missing key {missing:?}"));
    }
    Ok(obj)
}

pub fn string<'a>(v: &'a Value, at: &str) -> Read<&'a str> {
    v.as_str().ok_or_else(|| format!("{at}: not a string"))
}

pub fn boolean(v: &Value, at: &str) -> Read<bool> {
    v.as_bool().ok_or_else(|| format!("{at}: not a bool"))
}

pub fn array<'a>(v: &'a Value, at: &str) -> Read<&'a Vec<Value>> {
    v.as_array().ok_or_else(|| format!("{at}: not an array"))
}

/// An ID of the role with this prefix: the prefix, then one or more digits.
fn id<'a>(v: &'a Value, prefix: char, at: &str) -> Read<&'a str> {
    let s = string(v, at)?;
    let digits = s.strip_prefix(prefix).unwrap_or("");
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("{at}: {s:?} is not a {prefix}-ID"));
    }
    Ok(s)
}

pub fn claim_id(v: &Value, at: &str) -> Read<ClaimId> {
    id(v, 'c', at).map(ClaimId::from)
}

pub fn world_id(v: &Value, at: &str) -> Read<WorldId> {
    id(v, 'w', at).map(WorldId::from)
}

pub fn about(v: &Value, at: &str) -> Read<About> {
    id(v, 'a', at).map(About::from)
}

pub fn clause_id(v: &Value, at: &str) -> Read<ClauseId> {
    id(v, 'k', at).map(ClauseId::from)
}

/// A `fails_if` entry: `{clause, stand_in}`.
fn listed_stand_in(v: &Value, at: &str) -> Read<(ClauseId, WorldId)> {
    let o = object(v, &["clause", "stand_in"], at)?;
    Ok((
        clause_id(&o["clause"], &format!("{at}.clause"))?,
        world_id(&o["stand_in"], &format!("{at}.stand_in"))?,
    ))
}

/// A `perturbs` entry: `{clause, perturbation}`.
fn listed_perturbation(v: &Value, at: &str) -> Read<(ClauseId, WorldId)> {
    let o = object(v, &["clause", "perturbation"], at)?;
    Ok((
        clause_id(&o["clause"], &format!("{at}.clause"))?,
        world_id(&o["perturbation"], &format!("{at}.perturbation"))?,
    ))
}

/// A `needs` entry: `{clause, needs}`.
fn need(v: &Value, at: &str) -> Read<(ClauseId, ClauseId)> {
    let o = object(v, &["clause", "needs"], at)?;
    Ok((
        clause_id(&o["clause"], &format!("{at}.clause"))?,
        clause_id(&o["needs"], &format!("{at}.needs"))?,
    ))
}

fn list<T>(v: &Value, at: &str, item: impl Fn(&Value, &str) -> Read<T>) -> Read<Vec<T>> {
    array(v, at)?
        .iter()
        .enumerate()
        .map(|(i, x)| item(x, &format!("{at}[{i}]")))
        .collect()
}

fn evidence(v: &Value, at: &str) -> Read<Evidence> {
    let kind = v
        .get("kind")
        .ok_or_else(|| format!("{at}: missing key \"kind\""))?;
    match string(kind, &format!("{at}.kind"))? {
        "verified.test" => {
            let o = object(
                v,
                &["kind", "control", "faithful", "fails_if", "perturbs"],
                at,
            )?;
            let control = match &o["control"] {
                Value::Null => None,
                c => Some(claim_id(c, &format!("{at}.control"))?),
            };
            Ok(Evidence::VerifiedTest {
                control,
                faithful: list(&o["faithful"], &format!("{at}.faithful"), world_id)?,
                fails_if: list(&o["fails_if"], &format!("{at}.fails_if"), listed_stand_in)?,
                perturbs: list(
                    &o["perturbs"],
                    &format!("{at}.perturbs"),
                    listed_perturbation,
                )?,
            })
        }
        "unverified.source" => {
            object(v, &["kind"], at)?;
            Ok(Evidence::UnverifiedSource)
        }
        other => Err(format!("{at}.kind: unknown kind {other:?}")),
    }
}

fn claim(v: &Value, at: &str) -> Read<Claim> {
    let o = object(v, &["id", "about", "clauses", "needs", "evidence"], at)?;
    Ok(Claim {
        id: claim_id(&o["id"], &format!("{at}.id"))?,
        about: about(&o["about"], &format!("{at}.about"))?,
        clauses: list(&o["clauses"], &format!("{at}.clauses"), clause_id)?,
        needs: list(&o["needs"], &format!("{at}.needs"), need)?,
        evidence: evidence(&o["evidence"], &format!("{at}.evidence"))?,
    })
}

fn world_decl(v: &Value, at: &str) -> Read<WorldDecl> {
    let o = object(v, &["id", "about"], at)?;
    Ok(WorldDecl {
        id: world_id(&o["id"], &format!("{at}.id"))?,
        about: about(&o["about"], &format!("{at}.about"))?,
    })
}

pub fn model(v: &Value, at: &str) -> Read<Model> {
    let o = object(
        v,
        &["claims", "stand_ins", "perturbations", "unreachable"],
        at,
    )?;
    Ok(Model {
        claims: list(&o["claims"], &format!("{at}.claims"), claim)?,
        stand_ins: list(&o["stand_ins"], &format!("{at}.stand_ins"), world_decl)?,
        perturbations: list(
            &o["perturbations"],
            &format!("{at}.perturbations"),
            world_decl,
        )?,
        unreachable: list(&o["unreachable"], &format!("{at}.unreachable"), about)?,
    })
}

/// One error object: exactly the keys of its rule.
pub fn validation_error(v: &Value, at: &str) -> Read<ValidationError> {
    use ValidationError as E;
    let rule = v
        .get("rule")
        .ok_or_else(|| format!("{at}: missing key \"rule\""))?;
    let rule = string(rule, &format!("{at}.rule"))?;
    let keys: &[&str] = match rule {
        "dup_claim" | "no_clauses" => &["rule", "claim"],
        "undeclared_clause" | "clause_no_wrong_world" | "dup_clause" | "needs_cycle" => {
            &["rule", "claim", "clause"]
        }
        "shared_wrong_world" => &["rule", "claim", "world"],
        "missing_perturbation" | "about_via_perturb" => &["rule", "claim", "perturbation"],
        "dup_world" => &["rule", "world"],
        "dup_unreachable" | "no_unreachable" => &["rule", "about"],
        "bad_control" | "control_has_control" | "control_about" => &["rule", "claim", "control"],
        "missing_stand_in" | "missing_faithful" | "about_via_faithful" | "about_via_fails_if"
        | "both_roles" => &["rule", "claim", "stand_in"],
        "control_not_faithful" => &["rule", "stand_in", "claim", "control"],
        other => return Err(format!("{at}.rule: unknown rule {other:?}")),
    };
    let o = object(v, keys, at)?;
    let c = |k: &str| claim_id(&o[k], &format!("{at}.{k}"));
    let f = || world_id(&o["stand_in"], &format!("{at}.stand_in"));
    let a = || about(&o["about"], &format!("{at}.about"));
    let k = || clause_id(&o["clause"], &format!("{at}.clause"));
    let p = || world_id(&o["perturbation"], &format!("{at}.perturbation"));
    Ok(match rule {
        "dup_claim" => E::DupClaim { claim: c("claim")? },
        "dup_world" => E::DupWorld {
            world: world_id(&o["world"], &format!("{at}.world"))?,
        },
        "dup_unreachable" => E::DupUnreachable { about: a()? },
        "bad_control" => E::BadControl {
            claim: c("claim")?,
            control: c("control")?,
        },
        "control_has_control" => E::ControlHasControl {
            claim: c("claim")?,
            control: c("control")?,
        },
        "control_about" => E::ControlAbout {
            claim: c("claim")?,
            control: c("control")?,
        },
        "clause_no_wrong_world" => E::ClauseNoWrongWorld {
            claim: c("claim")?,
            clause: k()?,
        },
        "dup_clause" => E::DupClause {
            claim: c("claim")?,
            clause: k()?,
        },
        "needs_cycle" => E::NeedsCycle {
            claim: c("claim")?,
            clause: k()?,
        },
        "shared_wrong_world" => E::SharedWrongWorld {
            claim: c("claim")?,
            world: world_id(&o["world"], &format!("{at}.world"))?,
        },
        "missing_perturbation" => E::MissingPerturbation {
            claim: c("claim")?,
            perturbation: p()?,
        },
        "about_via_perturb" => E::AboutViaPerturb {
            claim: c("claim")?,
            perturbation: p()?,
        },
        "no_clauses" => E::NoClauses { claim: c("claim")? },
        "undeclared_clause" => E::UndeclaredClause {
            claim: c("claim")?,
            clause: k()?,
        },
        "missing_stand_in" => E::MissingStandIn {
            claim: c("claim")?,
            stand_in: f()?,
        },
        "missing_faithful" => E::MissingFaithful {
            claim: c("claim")?,
            stand_in: f()?,
        },
        "about_via_faithful" => E::AboutViaFaithful {
            claim: c("claim")?,
            stand_in: f()?,
        },
        "about_via_fails_if" => E::AboutViaFailsIf {
            claim: c("claim")?,
            stand_in: f()?,
        },
        "both_roles" => E::BothRoles {
            stand_in: f()?,
            claim: c("claim")?,
        },
        "control_not_faithful" => E::ControlNotFaithful {
            stand_in: f()?,
            claim: c("claim")?,
            control: c("control")?,
        },
        "no_unreachable" => E::NoUnreachable { about: a()? },
        _ => unreachable!("rule names checked above"),
    })
}

/// A file's top level: exactly `{format: "v5", <body>}`.
pub fn top<'a>(v: &'a Value, body: &[&str], at: &str) -> Read<&'a Map<String, Value>> {
    let mut keys = vec!["format"];
    keys.extend_from_slice(body);
    let o = object(v, &keys, at)?;
    let format = string(&o["format"], &format!("{at}.format"))?;
    if format != "v5" {
        return Err(format!("{at}.format: {format:?}, expected \"v5\""));
    }
    Ok(o)
}

/// A validate case: its name, model and errors.
pub struct ValidateCase {
    pub name: String,
    pub model: Model,
    pub errors: BTreeSet<ValidationError>,
}

pub fn validate_cases(v: &Value) -> Read<Vec<ValidateCase>> {
    let o = top(v, &["cases"], "validate.json")?;
    let mut names = BTreeSet::new();
    array(&o["cases"], "cases")?
        .iter()
        .enumerate()
        .map(|(i, case)| {
            let at = format!("cases[{i}]");
            let c = object(case, &["name", "has_duplicate_ids", "model", "errors"], &at)?;
            let name = string(&c["name"], &format!("{at}.name"))?;
            if name.is_empty() || !names.insert(name.to_owned()) {
                return Err(format!("{at}.name: empty or repeated {name:?}"));
            }
            let at = format!("case {name:?}");
            boolean(&c["has_duplicate_ids"], &format!("{at}.has_duplicate_ids"))?;
            let model = model(&c["model"], &format!("{at}.model"))?;
            let listed = list(&c["errors"], &format!("{at}.errors"), validation_error)?;
            let errors: BTreeSet<_> = listed.iter().cloned().collect();
            if errors.len() != listed.len() {
                return Err(format!("{at}.errors: an error is listed twice"));
            }
            Ok(ValidateCase {
                name: name.to_owned(),
                model,
                errors,
            })
        })
        .collect()
}

fn outcome(v: &Value, at: &str) -> Read<Outcome> {
    match string(v, at)? {
        "pass" => Ok(Outcome::Pass),
        "assert_fail" => Ok(Outcome::AssertFail),
        "error" => Ok(Outcome::Error),
        other => Err(format!("{at}: unknown outcome {other:?}")),
    }
}

/// One table of a run: rows with exactly `keys` plus `outcome`, each row
/// key at most once.
fn table<K: Ord>(
    v: &Value,
    at: &str,
    keys: &[&str],
    key: impl Fn(&Map<String, Value>, &str) -> Read<K>,
) -> Read<BTreeMap<K, Outcome>> {
    let mut all = keys.to_vec();
    all.push("outcome");
    let mut out = BTreeMap::new();
    for (i, row) in array(v, at)?.iter().enumerate() {
        let at = format!("{at}[{i}]");
        let o = object(row, &all, &at)?;
        let k = key(o, &at)?;
        if out
            .insert(k, outcome(&o["outcome"], &format!("{at}.outcome"))?)
            .is_some()
        {
            return Err(format!("{at}: row key repeated"));
        }
    }
    Ok(out)
}

pub fn run_table(v: &Value, at: &str) -> Read<RunTable> {
    let o = object(v, &["stand_in", "unreachable", "real", "ctl", "proc"], at)?;
    let c = |o: &Map<String, Value>, at: &str, k: &str| claim_id(&o[k], &format!("{at}.{k}"));
    let k = |o: &Map<String, Value>, at: &str| clause_id(&o["clause"], &format!("{at}.clause"));
    let f = |o: &Map<String, Value>, at: &str| world_id(&o["world"], &format!("{at}.world"));
    Ok(RunTable {
        stand_in: table(
            &o["stand_in"],
            &format!("{at}.stand_in"),
            &["claim", "clause", "world"],
            |o, at| Ok((c(o, at, "claim")?, k(o, at)?, f(o, at)?)),
        )?,
        unreachable: table(
            &o["unreachable"],
            &format!("{at}.unreachable"),
            &["claim", "about"],
            |o, at| {
                Ok((
                    c(o, at, "claim")?,
                    about(&o["about"], &format!("{at}.about"))?,
                ))
            },
        )?,
        real: table(
            &o["real"],
            &format!("{at}.real"),
            &["claim", "clause"],
            |o, at| Ok((c(o, at, "claim")?, k(o, at)?)),
        )?,
        ctl: table(
            &o["ctl"],
            &format!("{at}.ctl"),
            &["claim", "control"],
            |o, at| Ok((c(o, at, "claim")?, c(o, at, "control")?)),
        )?,
        proc: table(
            &o["proc"],
            &format!("{at}.proc"),
            &["claim", "clause", "world"],
            |o, at| Ok((c(o, at, "claim")?, k(o, at)?, f(o, at)?)),
        )?,
    })
}

/// Lean's verdicts for one claim in one case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Verdicts {
    pub fast: bool,
    pub real_tier: bool,
}

/// A verdict case: its name, run table, and Lean's verdict per claim.
pub struct VerdictCase {
    pub name: String,
    pub table: RunTable,
    pub verdicts: BTreeMap<ClaimId, Verdicts>,
}

/// `verdict.json`: the model, and the cases, each with one verdict per
/// claim of the model.
pub fn verdict_file(v: &Value) -> Read<(Model, Vec<VerdictCase>)> {
    let o = top(v, &["model", "cases"], "verdict.json")?;
    let m = model(&o["model"], "model")?;
    let ids: BTreeSet<&ClaimId> = m.claims.iter().map(|c| &c.id).collect();
    if ids.len() != m.claims.len() {
        return Err("model: a claim ID repeats".to_owned());
    }
    let mut names = BTreeSet::new();
    let cases = array(&o["cases"], "cases")?
        .iter()
        .enumerate()
        .map(|(i, case)| {
            let at = format!("cases[{i}]");
            let c = object(case, &["name", "run", "verdicts"], &at)?;
            let name = string(&c["name"], &format!("{at}.name"))?;
            if name.is_empty() || !names.insert(name.to_owned()) {
                return Err(format!("{at}.name: empty or repeated {name:?}"));
            }
            let at = format!("case {name:?}");
            let table = run_table(&c["run"], &format!("{at}.run"))?;
            let mut verdicts = BTreeMap::new();
            for (j, v) in array(&c["verdicts"], &format!("{at}.verdicts"))?
                .iter()
                .enumerate()
            {
                let at = format!("{at}.verdicts[{j}]");
                let o = object(v, &["claim", "fast", "real_tier"], &at)?;
                let claim = claim_id(&o["claim"], &format!("{at}.claim"))?;
                let vs = Verdicts {
                    fast: boolean(&o["fast"], &format!("{at}.fast"))?,
                    real_tier: boolean(&o["real_tier"], &format!("{at}.real_tier"))?,
                };
                if verdicts.insert(claim, vs).is_some() {
                    return Err(format!("{at}: claim repeated"));
                }
            }
            if !verdicts.keys().eq(ids.iter().copied()) {
                return Err(format!(
                    "{at}.verdicts: not exactly one per claim of the model"
                ));
            }
            Ok(VerdictCase {
                name: name.to_owned(),
                table,
                verdicts,
            })
        })
        .collect::<Read<Vec<_>>>()?;
    Ok((m, cases))
}
