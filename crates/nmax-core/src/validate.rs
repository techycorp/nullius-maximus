//! The well-formedness rules: Lean's checker `validate`
//! (`spec/lean/Nullius/Model.lean`), function for function. The fixtures
//! in `spec/lean/fixtures/validate.json` check that both agree.

use std::fmt;

use crate::model::{About, Claim, ClaimId, ClauseId, Model, WorldId};

/// A broken rule, with the IDs at fault. One variant per Lean `Err`
/// constructor, the same IDs in the same roles.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ValidationError {
    /// 1a: two claims share this ID.
    DupClaim { claim: ClaimId },
    /// 1b: two stand-ins or perturbations share this ID (one ID space).
    DupWorld { world: WorldId },
    /// 1c: two unreachable stand-ins for this `about`.
    DupUnreachable { about: About },
    /// 2: the claim's control is not an existing tested claim other than it.
    BadControl { claim: ClaimId, control: ClaimId },
    /// 3: the claim's control has a control of its own.
    ControlHasControl { claim: ClaimId, control: ClaimId },
    /// 11: the claim's control is a claim with another `about`.
    ControlAbout { claim: ClaimId, control: ClaimId },
    /// 14: a clause of a tested claim has no wrong world: no `fails_if`
    /// stand-in and no perturbation is listed under it (replaces rule 4a).
    ClauseNoWrongWorld { claim: ClaimId, clause: ClauseId },
    /// 4b: the claim's `fails_if` names no existing stand-in.
    MissingStandIn { claim: ClaimId, stand_in: WorldId },
    /// 12: the claim, tested or source, has no clauses.
    NoClauses { claim: ClaimId },
    /// 13: the claim names a clause it doesn't declare, as a `fails_if`
    /// or `perturbs` key or on either side of a `needs` entry.
    UndeclaredClause { claim: ClaimId, clause: ClauseId },
    /// 15: the claim declares the clause twice.
    DupClause { claim: ClaimId, clause: ClauseId },
    /// 16: the clause needs itself, directly or through other clauses.
    NeedsCycle { claim: ClaimId, clause: ClauseId },
    /// 17: the claim lists the wrong world (a stand-in or a perturbation)
    /// under two clauses.
    SharedWrongWorld { claim: ClaimId, world: WorldId },
    /// 18: the claim's `perturbs` names no existing perturbation.
    MissingPerturbation {
        claim: ClaimId,
        perturbation: WorldId,
    },
    /// 19: a perturbation in the claim's `perturbs` has another `about`.
    AboutViaPerturb {
        claim: ClaimId,
        perturbation: WorldId,
    },
    /// 6: the claim's `faithful` names no existing stand-in.
    MissingFaithful { claim: ClaimId, stand_in: WorldId },
    /// 7a: a stand-in in the claim's `faithful` has another `about`.
    AboutViaFaithful { claim: ClaimId, stand_in: WorldId },
    /// 7b: a stand-in in the claim's `fails_if` has another `about`.
    AboutViaFailsIf { claim: ClaimId, stand_in: WorldId },
    /// 8: the stand-in is in both `faithful` and `fails_if` of the claim.
    BothRoles { stand_in: WorldId, claim: ClaimId },
    /// 9: the claim names the stand-in as faithful and its control doesn't.
    ControlNotFaithful {
        stand_in: WorldId,
        claim: ClaimId,
        control: ClaimId,
    },
    /// 10: a tested claim is about this `about`, which has no unreachable stand-in.
    NoUnreachable { about: About },
}

impl ValidationError {
    /// The rule's name, as the fixtures write it.
    pub fn rule(&self) -> &'static str {
        match self {
            Self::DupClaim { .. } => "dup_claim",
            Self::DupWorld { .. } => "dup_world",
            Self::DupUnreachable { .. } => "dup_unreachable",
            Self::BadControl { .. } => "bad_control",
            Self::ControlHasControl { .. } => "control_has_control",
            Self::ControlAbout { .. } => "control_about",
            Self::ClauseNoWrongWorld { .. } => "clause_no_wrong_world",
            Self::MissingStandIn { .. } => "missing_stand_in",
            Self::NoClauses { .. } => "no_clauses",
            Self::UndeclaredClause { .. } => "undeclared_clause",
            Self::DupClause { .. } => "dup_clause",
            Self::NeedsCycle { .. } => "needs_cycle",
            Self::SharedWrongWorld { .. } => "shared_wrong_world",
            Self::MissingPerturbation { .. } => "missing_perturbation",
            Self::AboutViaPerturb { .. } => "about_via_perturb",
            Self::MissingFaithful { .. } => "missing_faithful",
            Self::AboutViaFaithful { .. } => "about_via_faithful",
            Self::AboutViaFailsIf { .. } => "about_via_fails_if",
            Self::BothRoles { .. } => "both_roles",
            Self::ControlNotFaithful { .. } => "control_not_faithful",
            Self::NoUnreachable { .. } => "no_unreachable",
        }
    }
}

impl ValidationError {
    /// The claim the error is about; `None` for duplicates and a missing
    /// unreachable stand-in, which are about the model.
    pub fn claim(&self) -> Option<&ClaimId> {
        match self {
            Self::DupClaim { .. } | Self::DupWorld { .. } | Self::DupUnreachable { .. } => None,
            Self::NoUnreachable { .. } => None,
            Self::BadControl { claim, .. }
            | Self::ControlHasControl { claim, .. }
            | Self::ControlAbout { claim, .. }
            | Self::ClauseNoWrongWorld { claim, .. }
            | Self::MissingStandIn { claim, .. }
            | Self::NoClauses { claim }
            | Self::UndeclaredClause { claim, .. }
            | Self::DupClause { claim, .. }
            | Self::NeedsCycle { claim, .. }
            | Self::SharedWrongWorld { claim, .. }
            | Self::MissingPerturbation { claim, .. }
            | Self::AboutViaPerturb { claim, .. }
            | Self::MissingFaithful { claim, .. }
            | Self::AboutViaFaithful { claim, .. }
            | Self::AboutViaFailsIf { claim, .. }
            | Self::BothRoles { claim, .. }
            | Self::ControlNotFaithful { claim, .. } => Some(claim),
        }
    }
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: ", self.rule())?;
        match self {
            Self::DupClaim { claim } => write!(f, "two claims have the ID {claim}"),
            Self::DupWorld { world } => {
                write!(f, "two stand-ins or perturbations have the ID {world}")
            }
            Self::DupUnreachable { about } => write!(f, "two unreachable stand-ins for {about}"),
            Self::BadControl { claim, control } => write!(
                f,
                "claim {claim}'s control {control} is not another tested claim"
            ),
            Self::ControlHasControl { claim, control } => write!(
                f,
                "claim {claim}'s control {control} has a control of its own"
            ),
            Self::ControlAbout { claim, control } => write!(
                f,
                "claim {claim}'s control {control} is about something else"
            ),
            Self::ClauseNoWrongWorld { claim, clause } => write!(
                f,
                "clause {clause} of claim {claim} has no fails_if stand-in and no perturbation"
            ),
            Self::MissingStandIn { claim, stand_in } => {
                write!(
                    f,
                    "claim {claim}'s fails_if names {stand_in}, which is no stand-in"
                )
            }
            Self::NoClauses { claim } => write!(f, "claim {claim} has no clauses"),
            Self::UndeclaredClause { claim, clause } => write!(
                f,
                "claim {claim} names clause {clause} (in fails_if, perturbs or needs), which it doesn't declare"
            ),
            Self::DupClause { claim, clause } => {
                write!(f, "claim {claim} declares clause {clause} twice")
            }
            Self::NeedsCycle { claim, clause } => write!(
                f,
                "clause {clause} of claim {claim} needs itself, directly or through other clauses"
            ),
            Self::SharedWrongWorld { claim, world } => write!(
                f,
                "claim {claim} lists the wrong world {world} under two clauses"
            ),
            Self::MissingPerturbation {
                claim,
                perturbation,
            } => write!(
                f,
                "claim {claim}'s perturbs names {perturbation}, which is no perturbation"
            ),
            Self::AboutViaPerturb {
                claim,
                perturbation,
            } => write!(
                f,
                "perturbation {perturbation} in claim {claim}'s perturbs has another about"
            ),
            Self::MissingFaithful { claim, stand_in } => {
                write!(
                    f,
                    "claim {claim}'s faithful names {stand_in}, which is no stand-in"
                )
            }
            Self::AboutViaFaithful { claim, stand_in } => write!(
                f,
                "stand-in {stand_in} in claim {claim}'s faithful has another about"
            ),
            Self::AboutViaFailsIf { claim, stand_in } => write!(
                f,
                "stand-in {stand_in} in claim {claim}'s fails_if has another about"
            ),
            Self::BothRoles { stand_in, claim } => write!(
                f,
                "stand-in {stand_in} is in both faithful and fails_if of claim {claim}"
            ),
            Self::ControlNotFaithful {
                stand_in,
                claim,
                control,
            } => write!(
                f,
                "claim {claim} names stand-in {stand_in} as faithful and its control {control} doesn't"
            ),
            Self::NoUnreachable { about } => {
                write!(f, "{about} has a tested claim and no unreachable stand-in")
            }
        }
    }
}

/// The values that occur at least twice, each occurrence kept (Lean's
/// `repeated`).
fn repeated<T: PartialEq + Clone>(items: &[T]) -> Vec<T> {
    items
        .iter()
        .filter(|x| items.iter().filter(|y| y == x).count() >= 2)
        .cloned()
        .collect()
}

/// Rules 1a and 1b: duplicate claim IDs, and duplicate IDs over stand-ins and
/// perturbations.
fn id_dup_errs(m: &Model) -> Vec<ValidationError> {
    let claim_ids: Vec<ClaimId> = m.claims.iter().map(|c| c.id.clone()).collect();
    let world_ids: Vec<WorldId> = m
        .stand_ins
        .iter()
        .chain(&m.perturbations)
        .map(|f| f.id.clone())
        .collect();
    let claims = repeated(&claim_ids)
        .into_iter()
        .map(|claim| ValidationError::DupClaim { claim });
    let worlds = repeated(&world_ids)
        .into_iter()
        .map(|world| ValidationError::DupWorld { world });
    claims.chain(worlds).collect()
}

/// Rule 1.
fn dup_errs(m: &Model) -> Vec<ValidationError> {
    let mut errs = id_dup_errs(m);
    errs.extend(
        repeated(&m.unreachable)
            .into_iter()
            .map(|about| ValidationError::DupUnreachable { about }),
    );
    errs
}

fn is_tested_claim(m: &Model, id: &ClaimId) -> bool {
    m.claims.iter().any(|d| &d.id == id && d.is_test())
}

fn stand_in_exists(m: &Model, id: &WorldId) -> bool {
    m.stand_ins.iter().any(|f| &f.id == id)
}

fn stand_in_about_differs(m: &Model, id: &WorldId, about: &About) -> bool {
    m.stand_ins.iter().any(|f| &f.id == id && &f.about != about)
}

/// Rules 2, 3 and 11, per claim with a control.
fn control_errs(m: &Model) -> Vec<ValidationError> {
    let mut errs = Vec::new();
    for c in &m.claims {
        let Some(k) = c.control() else { continue };
        if k == &c.id || !is_tested_claim(m, k) {
            errs.push(ValidationError::BadControl {
                claim: c.id.clone(),
                control: k.clone(),
            });
        }
        if m.claims.iter().any(|d| &d.id == k && d.control().is_some()) {
            errs.push(ValidationError::ControlHasControl {
                claim: c.id.clone(),
                control: k.clone(),
            });
        }
        if m.claims.iter().any(|d| &d.id == k && d.about != c.about) {
            errs.push(ValidationError::ControlAbout {
                claim: c.id.clone(),
                control: k.clone(),
            });
        }
    }
    errs
}

/// `j` reaches `k` through `needs` in at least one and at most `steps`
/// steps (Lean's `reachB`).
fn reaches(needs: &[(ClauseId, ClauseId)], steps: usize, j: &ClauseId, k: &ClauseId) -> bool {
    steps > 0
        && needs
            .iter()
            .any(|(a, b)| a == j && (b == k || reaches(needs, steps - 1, b, k)))
}

/// Rules 12-17, per claim: no clauses, a repeated clause, a clause with no
/// wrong world, a clause key it doesn't declare, a cycle in `needs` (within
/// as many steps as it has clauses), a wrong world under two clauses.
fn clause_errs(c: &Claim) -> Vec<ValidationError> {
    let mut errs = Vec::new();
    let id = || c.id.clone();
    if c.clauses.is_empty() {
        errs.push(ValidationError::NoClauses { claim: id() });
    }
    for clause in repeated(&c.clauses) {
        errs.push(ValidationError::DupClause {
            claim: id(),
            clause,
        });
    }
    let worlds: Vec<&(ClauseId, WorldId)> = c.fails_if().iter().chain(c.perturbs()).collect();
    if c.is_test() {
        for k in &c.clauses {
            if !worlds.iter().any(|(j, _)| j == k) {
                errs.push(ValidationError::ClauseNoWrongWorld {
                    claim: id(),
                    clause: k.clone(),
                });
            }
        }
    }
    let keys = worlds
        .iter()
        .map(|(k, _)| k)
        .chain(c.needs.iter().map(|(j, _)| j))
        .chain(c.needs.iter().map(|(_, k)| k));
    for k in keys {
        if !c.clauses.contains(k) {
            errs.push(ValidationError::UndeclaredClause {
                claim: id(),
                clause: k.clone(),
            });
        }
    }
    for (k, _) in &c.needs {
        if reaches(&c.needs, c.clauses.len(), k, k) {
            errs.push(ValidationError::NeedsCycle {
                claim: id(),
                clause: k.clone(),
            });
        }
    }
    for (k, g) in &worlds {
        if worlds.iter().any(|(j, h)| h == g && j != k) {
            errs.push(ValidationError::SharedWrongWorld {
                claim: id(),
                world: g.clone(),
            });
        }
    }
    errs
}

/// Rules 12-17 per claim, and 4b, 7b and 8 per wrong-world stand-in.
fn claim_errs(m: &Model) -> Vec<ValidationError> {
    let mut errs = Vec::new();
    for c in &m.claims {
        errs.extend(clause_errs(c));
        for (_, g) in c.fails_if() {
            if !stand_in_exists(m, g) {
                errs.push(ValidationError::MissingStandIn {
                    claim: c.id.clone(),
                    stand_in: g.clone(),
                });
            }
            if stand_in_about_differs(m, g, &c.about) {
                errs.push(ValidationError::AboutViaFailsIf {
                    claim: c.id.clone(),
                    stand_in: g.clone(),
                });
            }
            if c.faithful().contains(g) {
                errs.push(ValidationError::BothRoles {
                    stand_in: g.clone(),
                    claim: c.id.clone(),
                });
            }
        }
    }
    errs
}

/// Rules 18 and 19, per claim and perturbation.
fn perturb_errs(m: &Model) -> Vec<ValidationError> {
    let mut errs = Vec::new();
    for c in &m.claims {
        for (_, g) in c.perturbs() {
            if !m.perturbations.iter().any(|p| &p.id == g) {
                errs.push(ValidationError::MissingPerturbation {
                    claim: c.id.clone(),
                    perturbation: g.clone(),
                });
            }
            if m.perturbations
                .iter()
                .any(|p| &p.id == g && p.about != c.about)
            {
                errs.push(ValidationError::AboutViaPerturb {
                    claim: c.id.clone(),
                    perturbation: g.clone(),
                });
            }
        }
    }
    errs
}

/// Rules 6, 7a and 9, per claim and faithful stand-in.
fn faithful_errs(m: &Model) -> Vec<ValidationError> {
    let mut errs = Vec::new();
    for c in &m.claims {
        for g in c.faithful() {
            if !stand_in_exists(m, g) {
                errs.push(ValidationError::MissingFaithful {
                    claim: c.id.clone(),
                    stand_in: g.clone(),
                });
            }
            if stand_in_about_differs(m, g, &c.about) {
                errs.push(ValidationError::AboutViaFaithful {
                    claim: c.id.clone(),
                    stand_in: g.clone(),
                });
            }
            if let Some(k) = c.control()
                && !m
                    .claims
                    .iter()
                    .any(|d| &d.id == k && d.faithful().contains(g))
            {
                errs.push(ValidationError::ControlNotFaithful {
                    stand_in: g.clone(),
                    claim: c.id.clone(),
                    control: k.clone(),
                });
            }
        }
    }
    errs
}

/// Rule 10, per tested claim's `about`.
fn unreachable_errs(m: &Model) -> Vec<ValidationError> {
    m.claims
        .iter()
        .filter(|c: &&Claim| c.is_test() && !m.unreachable.contains(&c.about))
        .map(|c| ValidationError::NoUnreachable {
            about: c.about.clone(),
        })
        .collect()
}

/// Every broken rule. With duplicate claim, stand-in or perturbation IDs, only those: the
/// other rules can't be judged per ID then. Order and repeats carry no
/// meaning.
pub fn validate(m: &Model) -> Vec<ValidationError> {
    let id_dups = id_dup_errs(m);
    if !id_dups.is_empty() {
        return id_dups;
    }
    let mut errs = dup_errs(m);
    errs.extend(control_errs(m));
    errs.extend(claim_errs(m));
    errs.extend(perturb_errs(m));
    errs.extend(faithful_errs(m));
    errs.extend(unreachable_errs(m));
    errs
}

/// The broken rules a claim's test reports: those about `claim`, and those
/// about no claim (duplicate IDs, unreachable stand-ins). A rule its control breaks is
/// the control's own test's to report.
pub fn validate_claim(m: &Model, claim: &ClaimId) -> Vec<ValidationError> {
    validate(m)
        .into_iter()
        .filter(|e| e.claim().is_none_or(|c| c == claim))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::model::{Evidence, WorldDecl};

    fn tested(
        id: &str,
        about: &str,
        control: Option<&str>,
        faithful: &[&str],
        fails_if: &[&str],
    ) -> Claim {
        Claim {
            id: id.into(),
            about: about.into(),
            clauses: vec!["statement".into()],
            needs: vec![],
            evidence: Evidence::VerifiedTest {
                perturbs: vec![],
                control: control.map(ClaimId::from),
                faithful: faithful.iter().map(|&g| g.into()).collect(),
                fails_if: fails_if
                    .iter()
                    .map(|&g| ("statement".into(), g.into()))
                    .collect(),
            },
        }
    }

    fn world_decl(id: &str, about: &str) -> WorldDecl {
        WorldDecl {
            id: id.into(),
            about: about.into(),
        }
    }

    /// A well-formed model: claim `c` with control `k`, faithful stand-in `ok`,
    /// wrong-world stand-in `bad`, an unreachable stand-in for `geo`.
    fn good() -> Model {
        Model {
            claims: vec![
                tested("c", "geo", Some("k"), &["ok"], &["bad"]),
                tested("k", "geo", None, &["ok"], &["bad"]),
            ],
            stand_ins: vec![world_decl("ok", "geo"), world_decl("bad", "geo")],
            perturbations: vec![],
            unreachable: vec!["geo".into()],
        }
    }

    fn errors(m: &Model) -> BTreeSet<ValidationError> {
        validate(m).into_iter().collect()
    }

    fn one(e: ValidationError) -> BTreeSet<ValidationError> {
        BTreeSet::from([e])
    }

    /// `c`'s own error and the model-wide one are `c`'s; its control `k`'s
    /// own error is only `k`'s.
    #[test]
    fn a_claims_errors_leave_out_its_controls_own() {
        let mut m = good();
        m.claims[1] = tested("k", "geo", None, &["ok"], &[]);
        m.claims[0] = tested("c", "geo", Some("k"), &["ok", "nope"], &["bad"]);
        m.unreachable.clear();
        let c_own = ValidationError::MissingFaithful {
            claim: "c".into(),
            stand_in: "nope".into(),
        };
        let k_own = ValidationError::ClauseNoWrongWorld {
            claim: "k".into(),
            clause: "statement".into(),
        };
        let unreachable = ValidationError::NoUnreachable {
            about: "geo".into(),
        };
        let all = errors(&m);
        assert!(
            all.contains(&c_own) && all.contains(&k_own) && all.contains(&unreachable),
            "{all:?}"
        );
        assert_eq!(
            validate_claim(&m, &"c".into()),
            validate(&m)
                .into_iter()
                .filter(|e| e != &k_own)
                .collect::<Vec<_>>()
        );
        assert!(validate_claim(&m, &"c".into()).contains(&c_own));
        assert!(validate_claim(&m, &"c".into()).contains(&unreachable));
        assert!(!validate_claim(&m, &"c".into()).contains(&k_own));
        assert!(validate_claim(&m, &"k".into()).contains(&k_own));
        assert!(!validate_claim(&m, &"k".into()).contains(&c_own));
    }

    #[test]
    fn a_well_formed_model_has_no_errors() {
        assert_eq!(validate(&good()), vec![]);
    }

    #[test]
    fn the_empty_model_has_no_errors() {
        assert_eq!(validate(&Model::default()), vec![]);
    }

    #[test]
    fn a_source_claim_needs_no_stand_in_or_unreachable_stand_in() {
        let mut m = good();
        m.claims.push(Claim {
            id: "s".into(),
            about: "docs".into(),
            clauses: vec!["statement".into()],
            needs: vec![],
            evidence: Evidence::UnverifiedSource,
        });
        assert_eq!(validate(&m), vec![]);
    }

    #[test]
    fn duplicate_claim_ids_alone_are_reported() {
        let mut m = good();
        m.claims.push(tested("c", "geo", None, &["ok"], &["bad"]));
        m.unreachable = vec!["geo".into(), "geo".into()];
        let claim = ClaimId::from("c");
        assert_eq!(
            validate(&m),
            vec![
                ValidationError::DupClaim {
                    claim: claim.clone()
                },
                ValidationError::DupClaim { claim }
            ]
        );
    }

    #[test]
    fn duplicate_world_ids_alone_are_reported() {
        let mut m = good();
        m.stand_ins.push(world_decl("bad", "other"));
        m.unreachable.clear();
        assert_eq!(
            errors(&m),
            one(ValidationError::DupWorld {
                world: "bad".into()
            })
        );
    }

    #[test]
    fn a_repeated_unreachable_stand_in_is_reported_with_the_other_errors() {
        let mut m = good();
        m.unreachable = vec!["other".into(), "other".into()];
        assert_eq!(
            errors(&m),
            BTreeSet::from([
                ValidationError::DupUnreachable {
                    about: "other".into()
                },
                ValidationError::NoUnreachable {
                    about: "geo".into()
                },
            ])
        );
    }

    #[test]
    fn rule_2_a_control_naming_no_claim() {
        let mut m = good();
        m.claims[0] = tested("c", "geo", Some("nobody"), &["ok"], &["bad"]);
        assert_eq!(
            errors(&m),
            BTreeSet::from([
                ValidationError::BadControl {
                    claim: "c".into(),
                    control: "nobody".into()
                },
                ValidationError::ControlNotFaithful {
                    stand_in: "ok".into(),
                    claim: "c".into(),
                    control: "nobody".into()
                },
            ])
        );
    }

    #[test]
    fn rule_3_a_control_with_a_control() {
        let mut m = good();
        m.claims[1] = tested("k", "geo", Some("j"), &["ok"], &["bad"]);
        m.claims.push(tested("j", "geo", None, &["ok"], &["bad"]));
        assert_eq!(
            errors(&m),
            one(ValidationError::ControlHasControl {
                claim: "c".into(),
                control: "k".into()
            })
        );
    }

    /// A tested claim with clauses `a` and `b`, about `geo`, no control,
    /// faithful stand-in `ok`, and the given `fails_if`, `perturbs` and
    /// `needs`, as (clause, ID) pairs.
    fn two(
        id: &str,
        fails_if: &[(&str, &str)],
        perturbs: &[(&str, &str)],
        needs: &[(&str, &str)],
    ) -> Claim {
        let pairs = |l: &[(&str, &str)]| -> Vec<(ClauseId, WorldId)> {
            l.iter().map(|&(k, g)| (k.into(), g.into())).collect()
        };
        Claim {
            id: id.into(),
            about: "geo".into(),
            clauses: vec!["a".into(), "b".into()],
            needs: needs.iter().map(|&(j, k)| (j.into(), k.into())).collect(),
            evidence: Evidence::VerifiedTest {
                control: None,
                faithful: vec!["ok".into()],
                fails_if: pairs(fails_if),
                perturbs: pairs(perturbs),
            },
        }
    }

    /// `good()` with perturbation `p` about `geo`.
    fn with_perturbation() -> Model {
        let mut m = good();
        m.perturbations.push(world_decl("p", "geo"));
        m
    }

    #[test]
    fn two_clauses_with_needs_a_perturbation_only_clause_and_both_kinds_are_well_formed() {
        let mut m = with_perturbation();
        m.stand_ins.push(world_decl("bad2", "geo"));
        m.perturbations.push(world_decl("p2", "geo"));
        m.claims
            .push(two("x", &[("a", "bad"), ("b", "bad2")], &[], &[("b", "a")]));
        m.claims.push(two("y", &[("a", "bad")], &[("b", "p")], &[]));
        m.claims.push(two(
            "z",
            &[("a", "bad"), ("b", "bad2")],
            &[("a", "p2")],
            &[],
        ));
        assert_eq!(validate(&m), vec![]);
    }

    #[test]
    fn rule_1b_a_perturbation_with_a_stand_ins_id() {
        let mut m = good();
        m.perturbations.push(world_decl("bad", "geo"));
        assert_eq!(
            errors(&m),
            one(ValidationError::DupWorld {
                world: "bad".into()
            })
        );
    }

    #[test]
    fn rule_14_a_claim_with_no_wrong_world() {
        let mut m = good();
        m.claims[1] = tested("k", "geo", None, &["ok"], &[]);
        assert_eq!(
            errors(&m),
            one(ValidationError::ClauseNoWrongWorld {
                claim: "k".into(),
                clause: "statement".into()
            })
        );
    }

    #[test]
    fn rule_14_a_clause_with_no_wrong_world() {
        let mut m = with_perturbation();
        m.claims.push(two("x", &[("a", "bad")], &[("a", "p")], &[]));
        assert_eq!(
            errors(&m),
            one(ValidationError::ClauseNoWrongWorld {
                claim: "x".into(),
                clause: "b".into()
            })
        );
    }

    #[test]
    fn rule_13_an_undeclared_clause_in_perturbs_or_needs() {
        let undeclared = || {
            one(ValidationError::UndeclaredClause {
                claim: "x".into(),
                clause: "c".into(),
            })
        };
        let mut m = with_perturbation();
        m.claims
            .push(two("x", &[("a", "bad")], &[("b", "p"), ("c", "p")], &[]));
        // p under b and c: also a shared wrong world; checked apart below.
        assert!(errors(&m).is_superset(&undeclared()));
        for needs in [[("c", "a")], [("b", "c")]] {
            let mut m = with_perturbation();
            m.claims
                .push(two("x", &[("a", "bad")], &[("b", "p")], &needs));
            assert_eq!(errors(&m), undeclared(), "{needs:?}");
        }
    }

    #[test]
    fn rule_15_a_repeated_clause() {
        let mut m = good();
        m.claims[1].clauses.push("statement".into());
        assert_eq!(
            errors(&m),
            one(ValidationError::DupClause {
                claim: "k".into(),
                clause: "statement".into()
            })
        );
    }

    #[test]
    fn rule_16_a_cycle_in_needs() {
        let mut m = with_perturbation();
        m.claims.push(two(
            "x",
            &[("a", "bad")],
            &[("b", "p")],
            &[("a", "b"), ("b", "a")],
        ));
        assert_eq!(
            errors(&m),
            BTreeSet::from([
                ValidationError::NeedsCycle {
                    claim: "x".into(),
                    clause: "a".into()
                },
                ValidationError::NeedsCycle {
                    claim: "x".into(),
                    clause: "b".into()
                },
            ])
        );
        let mut m = with_perturbation();
        m.claims
            .push(two("x", &[("a", "bad")], &[("b", "p")], &[("a", "a")]));
        assert_eq!(
            errors(&m),
            one(ValidationError::NeedsCycle {
                claim: "x".into(),
                clause: "a".into()
            })
        );
    }

    #[test]
    fn rule_17_a_wrong_world_under_two_clauses() {
        let mut m = good();
        m.claims
            .push(two("x", &[("a", "bad"), ("b", "bad")], &[], &[]));
        assert_eq!(
            errors(&m),
            one(ValidationError::SharedWrongWorld {
                claim: "x".into(),
                world: "bad".into()
            })
        );
    }

    #[test]
    fn rule_18_a_perturbs_naming_no_perturbation() {
        let mut m = good();
        m.claims
            .push(two("x", &[("a", "bad")], &[("b", "gone")], &[]));
        assert_eq!(
            errors(&m),
            one(ValidationError::MissingPerturbation {
                claim: "x".into(),
                perturbation: "gone".into()
            })
        );
    }

    #[test]
    fn rule_19_a_perturbation_about_something_else() {
        let mut m = good();
        m.perturbations.push(world_decl("p", "mail"));
        m.claims.push(two("x", &[("a", "bad")], &[("b", "p")], &[]));
        assert_eq!(
            errors(&m),
            one(ValidationError::AboutViaPerturb {
                claim: "x".into(),
                perturbation: "p".into()
            })
        );
    }

    #[test]
    fn rule_4b_a_fails_if_naming_no_stand_in() {
        let mut m = good();
        m.claims[1] = tested("k", "geo", None, &["ok"], &["bad", "gone"]);
        assert_eq!(
            errors(&m),
            one(ValidationError::MissingStandIn {
                claim: "k".into(),
                stand_in: "gone".into()
            })
        );
    }

    #[test]
    fn rule_12_a_claim_with_no_clauses() {
        let mut m = good();
        m.claims.push(Claim {
            id: "s".into(),
            about: "docs".into(),
            clauses: vec![],
            needs: vec![],
            evidence: Evidence::UnverifiedSource,
        });
        assert_eq!(
            errors(&m),
            one(ValidationError::NoClauses { claim: "s".into() })
        );
    }

    #[test]
    fn rule_13_a_fails_if_under_an_undeclared_clause() {
        let mut m = good();
        let Evidence::VerifiedTest { fails_if, .. } = &mut m.claims[1].evidence else {
            unreachable!()
        };
        fails_if.push(("other".into(), "bad2".into()));
        m.stand_ins.push(world_decl("bad2", "geo"));
        assert_eq!(
            errors(&m),
            one(ValidationError::UndeclaredClause {
                claim: "k".into(),
                clause: "other".into()
            })
        );
    }

    #[test]
    fn a_tested_claim_may_name_no_faithful_stand_in() {
        let mut m = good();
        m.claims.push(tested("x", "geo", None, &[], &["bad"]));
        assert_eq!(errors(&m), BTreeSet::new());
    }

    #[test]
    fn rule_11_a_control_about_something_else() {
        let mut m = good();
        m.stand_ins.push(world_decl("mailbad", "mail"));
        m.unreachable.push("mail".into());
        m.claims
            .push(tested("x", "mail", Some("k"), &[], &["mailbad"]));
        assert_eq!(
            errors(&m),
            one(ValidationError::ControlAbout {
                claim: "x".into(),
                control: "k".into()
            })
        );
    }

    #[test]
    fn rule_6_a_faithful_naming_no_stand_in() {
        let mut m = good();
        m.claims[1] = tested("k", "geo", None, &["ok", "gone"], &["bad"]);
        assert_eq!(
            errors(&m),
            one(ValidationError::MissingFaithful {
                claim: "k".into(),
                stand_in: "gone".into()
            })
        );
    }

    #[test]
    fn rule_7a_a_faithful_stand_in_about_something_else() {
        let mut m = good();
        m.stand_ins.push(world_decl("other", "mail"));
        m.claims[1] = tested("k", "geo", None, &["ok", "other"], &["bad"]);
        assert_eq!(
            errors(&m),
            one(ValidationError::AboutViaFaithful {
                claim: "k".into(),
                stand_in: "other".into()
            })
        );
    }

    #[test]
    fn rule_7b_a_wrong_world_stand_in_about_something_else() {
        let mut m = good();
        m.stand_ins.push(world_decl("other", "mail"));
        m.claims[1] = tested("k", "geo", None, &["ok"], &["bad", "other"]);
        assert_eq!(
            errors(&m),
            one(ValidationError::AboutViaFailsIf {
                claim: "k".into(),
                stand_in: "other".into()
            })
        );
    }

    #[test]
    fn rule_8_a_stand_in_in_both_roles() {
        let mut m = good();
        m.claims[1] = tested("k", "geo", None, &["ok", "bad"], &["bad"]);
        m.claims[0] = tested("c", "geo", Some("k"), &["ok"], &["bad"]);
        assert_eq!(
            errors(&m),
            one(ValidationError::BothRoles {
                stand_in: "bad".into(),
                claim: "k".into()
            })
        );
    }

    #[test]
    fn rule_9_a_faithful_stand_in_the_control_doesnt_name() {
        let mut m = good();
        m.stand_ins.push(world_decl("ok2", "geo"));
        m.claims[0] = tested("c", "geo", Some("k"), &["ok", "ok2"], &["bad"]);
        assert_eq!(
            errors(&m),
            one(ValidationError::ControlNotFaithful {
                stand_in: "ok2".into(),
                claim: "c".into(),
                control: "k".into()
            })
        );
    }

    #[test]
    fn rule_10_no_unreachable_stand_in() {
        let mut m = good();
        m.unreachable.clear();
        assert_eq!(
            errors(&m),
            one(ValidationError::NoUnreachable {
                about: "geo".into()
            })
        );
    }

    #[test]
    fn display_names_the_rule_for_every_variant() {
        let (c, f, a) = (ClaimId::from("c"), WorldId::from("f"), About::from("a"));
        let all = [
            ValidationError::DupClaim { claim: c.clone() },
            ValidationError::DupWorld { world: f.clone() },
            ValidationError::DupUnreachable { about: a.clone() },
            ValidationError::BadControl {
                claim: c.clone(),
                control: c.clone(),
            },
            ValidationError::ControlHasControl {
                claim: c.clone(),
                control: c.clone(),
            },
            ValidationError::ControlAbout {
                claim: c.clone(),
                control: c.clone(),
            },
            ValidationError::ClauseNoWrongWorld {
                claim: c.clone(),
                clause: "k".into(),
            },
            ValidationError::MissingStandIn {
                claim: c.clone(),
                stand_in: f.clone(),
            },
            ValidationError::NoClauses { claim: c.clone() },
            ValidationError::UndeclaredClause {
                claim: c.clone(),
                clause: "k".into(),
            },
            ValidationError::DupClause {
                claim: c.clone(),
                clause: "k".into(),
            },
            ValidationError::NeedsCycle {
                claim: c.clone(),
                clause: "k".into(),
            },
            ValidationError::SharedWrongWorld {
                claim: c.clone(),
                world: f.clone(),
            },
            ValidationError::MissingPerturbation {
                claim: c.clone(),
                perturbation: f.clone(),
            },
            ValidationError::AboutViaPerturb {
                claim: c.clone(),
                perturbation: f.clone(),
            },
            ValidationError::MissingFaithful {
                claim: c.clone(),
                stand_in: f.clone(),
            },
            ValidationError::AboutViaFaithful {
                claim: c.clone(),
                stand_in: f.clone(),
            },
            ValidationError::AboutViaFailsIf {
                claim: c.clone(),
                stand_in: f.clone(),
            },
            ValidationError::BothRoles {
                stand_in: f.clone(),
                claim: c.clone(),
            },
            ValidationError::ControlNotFaithful {
                stand_in: f,
                claim: c.clone(),
                control: c,
            },
            ValidationError::NoUnreachable { about: a },
        ];
        let rules: BTreeSet<&str> = all.iter().map(ValidationError::rule).collect();
        assert_eq!(rules.len(), 21, "every variant has its own rule name");
        for e in &all {
            assert!(e.to_string().starts_with(&format!("{}: ", e.rule())), "{e}");
        }
    }

    #[test]
    fn missing_stand_in_says_the_name_is_no_stand_in() {
        let e = ValidationError::MissingStandIn {
            claim: "c".into(),
            stand_in: "w".into(),
        };
        assert_eq!(
            e.to_string(),
            "missing_stand_in: claim c's fails_if names w, which is no stand-in"
        );
    }

    #[test]
    fn missing_faithful_says_the_name_is_no_stand_in() {
        let e = ValidationError::MissingFaithful {
            claim: "c".into(),
            stand_in: "w".into(),
        };
        assert_eq!(
            e.to_string(),
            "missing_faithful: claim c's faithful names w, which is no stand-in"
        );
    }

    #[test]
    fn both_roles_names_the_stand_in() {
        let e = ValidationError::BothRoles {
            stand_in: "w".into(),
            claim: "c".into(),
        };
        assert_eq!(
            e.to_string(),
            "both_roles: stand-in w is in both faithful and fails_if of claim c"
        );
    }

    #[test]
    fn no_unreachable_says_the_about_has_no_unreachable_stand_in() {
        let e = ValidationError::NoUnreachable {
            about: "geo".into(),
        };
        assert_eq!(
            e.to_string(),
            "no_unreachable: geo has a tested claim and no unreachable stand-in"
        );
    }
}
