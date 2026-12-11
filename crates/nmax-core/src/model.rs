//! The object model (Decision 27), field for field as the Lean model's
//! `Nullius.Model`. Lists, not maps: duplicate IDs are representable, and
//! `validate` reports them.

use std::fmt;

macro_rules! id_type {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
        pub struct $name(String);

        impl $name {
            pub fn new(id: impl Into<String>) -> Self {
                Self(id.into())
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl From<&str> for $name {
            fn from(id: &str) -> Self {
                Self(id.to_owned())
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

id_type!(
    /// A claim's ID: its runner-qualified test name.
    ClaimId
);
id_type!(
    /// A stand-in's or perturbation's ID.
    WorldId
);
id_type!(
    /// The subject interface a claim, stand-in or unreachable stand-in is about.
    About
);
id_type!(
    /// A clause's ID, unique within its claim (Decision 37). The wrapper
    /// gives each claim one implicit clause, `statement`.
    ClauseId
);

/// A claim's evidence. `control: None` is the explicit none (Decision 23).
/// Each `fails_if` stand-in, and each `perturbs` perturbation, is listed under
/// the clause whose assertion it must fail (Decision 37).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Evidence {
    VerifiedTest {
        control: Option<ClaimId>,
        faithful: Vec<WorldId>,
        fails_if: Vec<(ClauseId, WorldId)>,
        perturbs: Vec<(ClauseId, WorldId)>,
    },
    UnverifiedSource,
}

/// A claim. Its statement, its clauses' texts, and a source claim's
/// sources (its (url, quote) pairs, Decision 29), belong to the wrapper's
/// declaration: no rule reads them. `clauses` are the clauses' IDs.
/// `needs` holds `(j, k)` when clause `j` needs clause `k`: `j` is exempt
/// from isolation in `k`'s wrong worlds, and only there (writer's call 3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claim {
    pub id: ClaimId,
    pub about: About,
    pub clauses: Vec<ClauseId>,
    pub needs: Vec<(ClauseId, ClauseId)>,
    pub evidence: Evidence,
}

/// A stand-in or perturbation. Its links are on the claims that name it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldDecl {
    pub id: WorldId,
    pub about: About,
}

/// Claims, stand-ins, perturbations, and the `about`s that have an unreachable stand-in. A
/// perturbation (Decision 37) is a wrong world made from the real value in
/// the claim's process; it has a stand-in's shape and shares the stand-ins' IDs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Model {
    pub claims: Vec<Claim>,
    pub stand_ins: Vec<WorldDecl>,
    pub perturbations: Vec<WorldDecl>,
    pub unreachable: Vec<About>,
}

impl Claim {
    /// A `verified.test` claim.
    pub fn is_test(&self) -> bool {
        matches!(self.evidence, Evidence::VerifiedTest { .. })
    }

    /// A tested claim's control; none for a source claim.
    pub fn control(&self) -> Option<&ClaimId> {
        match &self.evidence {
            Evidence::VerifiedTest { control, .. } => control.as_ref(),
            Evidence::UnverifiedSource => None,
        }
    }

    /// A tested claim's faithful stand-ins; empty for a source claim.
    pub fn faithful(&self) -> &[WorldId] {
        match &self.evidence {
            Evidence::VerifiedTest { faithful, .. } => faithful,
            Evidence::UnverifiedSource => &[],
        }
    }

    /// A tested claim's wrong-world stand-ins, each with its clause; empty for
    /// a source claim.
    pub fn fails_if(&self) -> &[(ClauseId, WorldId)] {
        match &self.evidence {
            Evidence::VerifiedTest { fails_if, .. } => fails_if,
            Evidence::UnverifiedSource => &[],
        }
    }

    /// A tested claim's perturbations, each with its clause; empty for a
    /// source claim.
    pub fn perturbs(&self) -> &[(ClauseId, WorldId)] {
        match &self.evidence {
            Evidence::VerifiedTest { perturbs, .. } => perturbs,
            Evidence::UnverifiedSource => &[],
        }
    }
}
