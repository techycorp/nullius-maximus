//! A claim's neighbourhood from plain declaration data (Decision 27, no
//! registry): the claim, its control, the stand-ins and perturbations
//! either names, and an unreachable stand-in per interface any of them uses, as the
//! model `validate` and `plan` read.
//!
//! Each declaration and interface carries a key, the wrapper's handle on
//! it, compared only: two declarations are one when their keys are equal,
//! whatever their IDs (Rust's are its statics' addresses), so two
//! declarations sharing an ID both reach the model, where `validate`
//! reports them (rules 1a, 1b), and two interfaces sharing an `about` give
//! two unreachable stand-ins (rule 1c).

use crate::model::{About, Claim, ClaimId, ClauseId, Evidence, Model, WorldDecl, WorldId};
use crate::report::{Dependency, implicit_clause};

/// An interface: its key and its `about`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Interface<K> {
    pub key: K,
    pub about: About,
}

/// A stand-in or a perturbation: its key, its ID, its interface, and the
/// assumptions it depends on (a stand-in's; a perturbation has none).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct World<K> {
    pub key: K,
    pub id: WorldId,
    pub interface: Interface<K>,
    pub depends_on: Vec<Dependency>,
}

/// A wrong world a claim lists: a stand-in or a perturbation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WrongWorld<K> {
    StandIn(World<K>),
    Perturbation(World<K>),
}

/// One named clause: its name, the clauses it needs, its wrong worlds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedClause<K> {
    pub name: ClauseId,
    pub needs: Vec<ClauseId>,
    pub fails_if: Vec<WrongWorld<K>>,
}

/// A claim's clauses and the wrong worlds listed under each.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Form<K> {
    /// `statement`: the implicit clause and its wrong worlds.
    Statement { fails_if: Vec<WrongWorld<K>> },
    /// Named clauses.
    Named(Vec<NamedClause<K>>),
}

/// A claim's declaration as plain data. `control` is the control's ID; its
/// declaration is [`neighbourhood`]'s second argument.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClaimData<K> {
    pub key: K,
    pub id: ClaimId,
    pub interface: Interface<K>,
    pub control: Option<ClaimId>,
    pub faithful: Vec<World<K>>,
    pub form: Form<K>,
}

impl<K> ClaimData<K> {
    /// Every wrong world with its clause, clause by clause, in declaration
    /// order.
    fn wrong_worlds(&self) -> Vec<(ClauseId, &WrongWorld<K>)> {
        match &self.form {
            Form::Statement { fails_if } => {
                fails_if.iter().map(|w| (implicit_clause(), w)).collect()
            }
            Form::Named(cs) => cs
                .iter()
                .flat_map(|c| c.fails_if.iter().map(|w| (c.name.clone(), w)))
                .collect(),
        }
    }

    /// The stand-ins it names, faithful first, then its wrong worlds' in
    /// clause order.
    fn stand_ins(&self) -> impl Iterator<Item = &World<K>> {
        self.faithful.iter().chain(
            self.wrong_worlds()
                .into_iter()
                .filter_map(|(_, w)| match w {
                    WrongWorld::StandIn(f) => Some(f),
                    WrongWorld::Perturbation(_) => None,
                }),
        )
    }

    /// The perturbations it names, in clause order.
    fn perturbations(&self) -> impl Iterator<Item = &World<K>> {
        self.wrong_worlds()
            .into_iter()
            .filter_map(|(_, w)| match w {
                WrongWorld::Perturbation(p) => Some(p),
                WrongWorld::StandIn(_) => None,
            })
    }
}

/// The claim as the model has it.
pub fn claim_of<K>(c: &ClaimData<K>) -> Claim {
    let (clauses, needs) = match &c.form {
        Form::Statement { .. } => (vec![implicit_clause()], vec![]),
        Form::Named(cs) => (
            cs.iter().map(|k| k.name.clone()).collect(),
            cs.iter()
                .flat_map(|k| k.needs.iter().map(|j| (k.name.clone(), j.clone())))
                .collect(),
        ),
    };
    let (mut fails_if, mut perturbs) = (Vec::new(), Vec::new());
    for (k, w) in c.wrong_worlds() {
        match w {
            WrongWorld::StandIn(f) => fails_if.push((k, f.id.clone())),
            WrongWorld::Perturbation(p) => perturbs.push((k, p.id.clone())),
        }
    }
    Claim {
        id: c.id.clone(),
        about: c.interface.about.clone(),
        clauses,
        needs,
        evidence: Evidence::VerifiedTest {
            control: c.control.clone(),
            faithful: c.faithful.iter().map(|f| f.id.clone()).collect(),
            fails_if,
            perturbs,
        },
    }
}

/// A claim's neighbourhood: the model, the keys of its stand-ins and
/// perturbations in the model's order, to run them by, and each stand-in's
/// dependencies, which the block of runs prints under its runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Neighbourhood<K> {
    pub model: Model,
    pub stand_ins: Vec<K>,
    pub perturbations: Vec<K>,
    pub depends_on: Vec<(WorldId, Vec<Dependency>)>,
}

/// `x`, unless an item with its key is already in `items`.
fn push_unique<'a, X, K: PartialEq>(items: &mut Vec<&'a X>, x: &'a X, key: impl Fn(&X) -> &K) {
    if !items.iter().any(|y| key(y) == key(x)) {
        items.push(x);
    }
}

/// The claim, its control, the stand-ins and perturbations either names,
/// each once, first named first; and an unreachable stand-in per interface any of them
/// uses, in that order.
pub fn neighbourhood<K: PartialEq + Clone>(
    claim: &ClaimData<K>,
    control: Option<&ClaimData<K>>,
) -> Neighbourhood<K> {
    let mut claims = vec![claim];
    if let Some(k) = control {
        push_unique(&mut claims, k, |c| &c.key);
    }
    let mut stand_ins: Vec<&World<K>> = Vec::new();
    let mut perturbations: Vec<&World<K>> = Vec::new();
    for c in &claims {
        for f in c.stand_ins() {
            push_unique(&mut stand_ins, f, |w| &w.key);
        }
        for p in c.perturbations() {
            push_unique(&mut perturbations, p, |w| &w.key);
        }
    }
    let mut interfaces: Vec<&Interface<K>> = Vec::new();
    for i in claims
        .iter()
        .map(|c| &c.interface)
        .chain(stand_ins.iter().map(|f| &f.interface))
        .chain(perturbations.iter().map(|p| &p.interface))
    {
        push_unique(&mut interfaces, i, |i| &i.key);
    }
    let shape = |w: &&World<K>| WorldDecl {
        id: w.id.clone(),
        about: w.interface.about.clone(),
    };
    Neighbourhood {
        model: Model {
            claims: claims.iter().map(|c| claim_of(c)).collect(),
            stand_ins: stand_ins.iter().map(shape).collect(),
            perturbations: perturbations.iter().map(shape).collect(),
            unreachable: interfaces.iter().map(|i| i.about.clone()).collect(),
        },
        stand_ins: stand_ins.iter().map(|f| f.key.clone()).collect(),
        perturbations: perturbations.iter().map(|p| p.key.clone()).collect(),
        depends_on: stand_ins
            .iter()
            .map(|f| (f.id.clone(), f.depends_on.clone()))
            .collect(),
    }
}

#[cfg(test)]
mod tests;
