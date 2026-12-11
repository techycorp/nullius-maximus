//! The neighbourhood from plain declaration data, as the Rust wrapper
//! built it from its statics before T1c.

use super::*;

fn iface(key: u8, about: &str) -> Interface<u8> {
    Interface {
        key,
        about: about.into(),
    }
}

fn world(key: u8, id: &str, interface: Interface<u8>) -> World<u8> {
    World {
        key,
        id: id.into(),
        interface,
        depends_on: vec![],
    }
}

fn geo() -> Interface<u8> {
    iface(100, "geo")
}

fn stand_in(key: u8, id: &str) -> WrongWorld<u8> {
    WrongWorld::StandIn(world(key, id, geo()))
}

fn perturbation(key: u8, id: &str) -> WrongWorld<u8> {
    WrongWorld::Perturbation(world(key, id, geo()))
}

fn statement(
    key: u8,
    id: &str,
    faithful: Vec<World<u8>>,
    fails_if: Vec<WrongWorld<u8>>,
) -> ClaimData<u8> {
    ClaimData {
        key,
        id: id.into(),
        interface: geo(),
        control: None,
        faithful,
        form: Form::Statement { fails_if },
    }
}

fn shape(id: &str, about: &str) -> WorldDecl {
    WorldDecl {
        id: id.into(),
        about: about.into(),
    }
}

#[test]
fn a_statement_claim_is_its_one_clause_with_its_wrong_worlds() {
    let c = ClaimData {
        control: Some("k".into()),
        ..statement(
            1,
            "geo::c",
            vec![world(10, "ok", geo())],
            vec![
                stand_in(11, "zero"),
                perturbation(12, "down"),
                stand_in(13, "denied"),
            ],
        )
    };
    assert_eq!(
        claim_of(&c),
        Claim {
            id: "geo::c".into(),
            about: "geo".into(),
            clauses: vec!["statement".into()],
            needs: vec![],
            evidence: Evidence::VerifiedTest {
                control: Some("k".into()),
                faithful: vec!["ok".into()],
                fails_if: vec![
                    ("statement".into(), "zero".into()),
                    ("statement".into(), "denied".into())
                ],
                perturbs: vec![("statement".into(), "down".into())],
            },
        }
    );
}

#[test]
fn a_claim_with_clauses_has_each_with_its_needs_and_wrong_worlds() {
    let c = ClaimData {
        form: Form::Named(vec![
            NamedClause {
                name: "A".into(),
                needs: vec![],
                fails_if: vec![stand_in(11, "zero"), perturbation(12, "p")],
            },
            NamedClause {
                name: "B".into(),
                needs: vec!["A".into(), "C".into()],
                fails_if: vec![perturbation(13, "q")],
            },
            NamedClause {
                name: "C".into(),
                needs: vec![],
                fails_if: vec![stand_in(14, "denied")],
            },
        ]),
        ..statement(1, "geo::c", vec![], vec![])
    };
    assert_eq!(
        claim_of(&c),
        Claim {
            id: "geo::c".into(),
            about: "geo".into(),
            clauses: vec!["A".into(), "B".into(), "C".into()],
            needs: vec![("B".into(), "A".into()), ("B".into(), "C".into())],
            evidence: Evidence::VerifiedTest {
                control: None,
                faithful: vec![],
                fails_if: vec![("A".into(), "zero".into()), ("C".into(), "denied".into())],
                perturbs: vec![("A".into(), "p".into()), ("B".into(), "q".into())],
            },
        }
    );
}

#[test]
fn the_neighbourhood_holds_each_declaration_once_first_named_first() {
    let other = iface(101, "other");
    let claim = ClaimData {
        control: Some("k".into()),
        ..statement(
            1,
            "c",
            vec![world(10, "ok", geo())],
            vec![
                stand_in(11, "zero"),
                stand_in(10, "ok"),
                perturbation(20, "p"),
            ],
        )
    };
    let control = ClaimData {
        interface: other.clone(),
        ..statement(
            2,
            "k",
            vec![world(12, "o", other.clone())],
            vec![
                stand_in(11, "zero"),
                perturbation(21, "q"),
                perturbation(20, "p"),
            ],
        )
    };
    let n = neighbourhood(&claim, Some(&control));
    assert_eq!(n.stand_ins, vec![10, 11, 12]);
    assert_eq!(n.perturbations, vec![20, 21]);
    assert_eq!(n.model.claims, vec![claim_of(&claim), claim_of(&control)]);
    assert_eq!(
        n.model.stand_ins,
        vec![
            shape("ok", "geo"),
            shape("zero", "geo"),
            shape("o", "other")
        ]
    );
    assert_eq!(
        n.model.perturbations,
        vec![shape("p", "geo"), shape("q", "geo")]
    );
    assert_eq!(
        n.model.unreachable,
        vec![About::from("geo"), About::from("other")]
    );
}

#[test]
fn a_claim_that_is_its_own_control_is_in_it_once() {
    let claim = ClaimData {
        control: Some("c".into()),
        ..statement(1, "c", vec![], vec![stand_in(11, "zero")])
    };
    let n = neighbourhood(&claim, Some(&claim));
    assert_eq!(n.model.claims, vec![claim_of(&claim)]);
    assert_eq!(n.stand_ins, vec![11]);
}

/// Two declarations with one ID are two, so `validate` sees the clash; two
/// interfaces with one `about` give two unreachable stand-ins, which it sees too.
#[test]
fn identity_is_the_key_not_the_id_or_the_about() {
    let same_id = statement(
        1,
        "c",
        vec![world(10, "same", geo())],
        vec![stand_in(11, "same")],
    );
    let n = neighbourhood(&same_id, None);
    assert_eq!(n.stand_ins, vec![10, 11]);
    assert_eq!(
        n.model.stand_ins,
        vec![shape("same", "geo"), shape("same", "geo")]
    );
    let errs = crate::validate(&n.model);
    assert!(errs.iter().any(|e| e.rule() == "dup_world"), "{errs:?}");

    let twin = iface(102, "geo");
    let same_about = statement(
        1,
        "c",
        vec![world(10, "ok", geo())],
        vec![WrongWorld::StandIn(world(11, "zero", twin))],
    );
    let n = neighbourhood(&same_about, None);
    assert_eq!(
        n.model.unreachable,
        vec![About::from("geo"), About::from("geo")]
    );
    let errs = crate::validate(&n.model);
    assert!(
        errs.iter().any(|e| e.rule() == "dup_unreachable"),
        "{errs:?}"
    );
}

/// Every claim and control naming any sequence of up to two stand-ins as
/// faithful and up to two as wrong worlds, from three stand-ins of which
/// two share an ID: each named stand-in is in the neighbourhood exactly
/// once, first named first, with its own ID.
#[test]
fn every_named_stand_in_is_in_it_once_in_first_named_order() {
    let pool = [(10u8, "a"), (11, "b"), (12, "b")];
    let mut lists: Vec<Vec<usize>> = vec![vec![]];
    for i in 0..3 {
        lists.push(vec![i]);
        for j in 0..3 {
            lists.push(vec![i, j]);
        }
    }
    let worlds = |l: &[usize]| -> Vec<World<u8>> {
        l.iter()
            .map(|&i| world(pool[i].0, pool[i].1, geo()))
            .collect()
    };
    let wrong = |l: &[usize]| -> Vec<WrongWorld<u8>> {
        worlds(l).into_iter().map(WrongWorld::StandIn).collect()
    };
    let mut cases = 0;
    for cf in &lists {
        for cw in &lists {
            for kf in &lists {
                for kw in &lists {
                    for with_control in [false, true] {
                        let claim = statement(1, "c", worlds(cf), wrong(cw));
                        let control = statement(2, "k", worlds(kf), wrong(kw));
                        let n = neighbourhood(&claim, with_control.then_some(&control));
                        let mut named: Vec<usize> = cf.iter().chain(cw).copied().collect();
                        if with_control {
                            named.extend(kf.iter().chain(kw));
                        }
                        let mut want: Vec<usize> = Vec::new();
                        for (at, i) in named.iter().enumerate() {
                            if named[..at].iter().all(|j| j != i) {
                                want.push(*i);
                            }
                        }
                        let keys: Vec<u8> = want.iter().map(|&i| pool[i].0).collect();
                        assert_eq!(
                            n.stand_ins, keys,
                            "{cf:?} {cw:?} {kf:?} {kw:?} {with_control}"
                        );
                        let ids: Vec<WorldId> =
                            want.iter().map(|&i| WorldId::from(pool[i].1)).collect();
                        assert_eq!(
                            n.model
                                .stand_ins
                                .iter()
                                .map(|f| f.id.clone())
                                .collect::<Vec<_>>(),
                            ids
                        );
                        cases += 1;
                    }
                }
            }
        }
    }
    assert_eq!(cases, 13usize.pow(4) * 2);
}

fn dep(id: &str) -> Dependency {
    Dependency {
        id: id.to_owned(),
        statement: format!("{id} holds"),
    }
}

#[test]
fn each_stand_in_brings_its_dependencies_in_the_models_order() {
    let with = |key: u8, id: &str, deps: &[&str]| World {
        depends_on: deps.iter().map(|d| dep(d)).collect(),
        ..world(key, id, geo())
    };
    let claim = statement(
        1,
        "c",
        vec![with(10, "ok", &["cache"])],
        vec![
            WrongWorld::StandIn(with(11, "zero", &[])),
            WrongWorld::StandIn(with(12, "denied", &["retry", "cache"])),
            perturbation(20, "p"),
        ],
    );
    assert_eq!(
        neighbourhood(&claim, None).depends_on,
        vec![
            (WorldId::from("ok"), vec![dep("cache")]),
            (WorldId::from("zero"), vec![]),
            (WorldId::from("denied"), vec![dep("retry"), dep("cache")]),
        ]
    );
}

/// Perturbations and unreachable stand-ins over several interfaces: each once, first
/// named first; unreachable stand-ins in the order claims, stand-ins, perturbations.
#[test]
fn perturbations_and_unreachable_stand_ins_over_several_interfaces_are_each_once_in_order() {
    let a = iface(100, "a");
    let b = iface(101, "b");
    let c = iface(102, "c");
    let d = iface(103, "d");
    let e = iface(104, "e");
    let p =
        |key: u8, id: &str, i: &Interface<u8>| WrongWorld::Perturbation(world(key, id, i.clone()));
    let claim = ClaimData {
        interface: b.clone(),
        form: Form::Named(vec![
            NamedClause {
                name: "A".into(),
                needs: vec![],
                fails_if: vec![p(21, "q", &d), p(20, "p", &c)],
            },
            NamedClause {
                name: "B".into(),
                needs: vec![],
                fails_if: vec![
                    WrongWorld::StandIn(world(10, "f", c.clone())),
                    p(21, "q", &d),
                ],
            },
        ]),
        ..statement(1, "c", vec![], vec![])
    };
    let control = ClaimData {
        interface: a.clone(),
        ..statement(
            2,
            "k",
            vec![world(11, "g", b.clone())],
            vec![p(20, "p", &c), p(22, "r", &a), p(23, "s", &e)],
        )
    };
    let n = neighbourhood(&claim, Some(&control));
    assert_eq!(n.perturbations, vec![21, 20, 22, 23]);
    assert_eq!(
        n.model.perturbations,
        vec![
            shape("q", "d"),
            shape("p", "c"),
            shape("r", "a"),
            shape("s", "e")
        ]
    );
    assert_eq!(n.stand_ins, vec![10, 11]);
    assert_eq!(
        n.model.unreachable,
        vec![
            About::from("b"),
            About::from("a"),
            About::from("c"),
            About::from("d"),
            About::from("e")
        ]
    );
}
