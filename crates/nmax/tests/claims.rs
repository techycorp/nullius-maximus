//! Claims declared with the macros, over a toy geocoder. Their generated
//! `nmax_fast` tests run here; their `nmax_real` tests with `--features real`.
//! The last tests check the generated declarations field by field.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;

use nmax::{Clause, Clauses, StandInDecl, WrongWorld, WrongWorldKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Faithful,
    FaithfulCached,
    AlwaysOk,
    AlwaysZero,
    Denied,
    Down,
}

/// A geocoder that answers like the real one, or in some wrong way.
pub struct Geo {
    kind: Kind,
}

impl Geo {
    fn geocode(&self, address: &str) -> &'static str {
        match self.kind {
            Kind::Faithful | Kind::FaithfulCached if address == "nowhere" => "ZERO_RESULTS",
            Kind::Faithful | Kind::FaithfulCached => "OK",
            Kind::AlwaysOk => "OK",
            Kind::AlwaysZero => "ZERO_RESULTS",
            Kind::Denied => "REQUEST_DENIED",
            Kind::Down => panic!("connection refused"),
        }
    }
}

nmax::interface! {
    GEO: Geo,
    about = "toy:geocoder",
    real = || Ok(Geo { kind: Kind::Faithful }),
    unreachable = || Geo { kind: Kind::Down },
}

/// Declared in a submodule, naming the interface through `super::`.
mod geo {
    use super::{Geo, Kind};
    use nmax::{asserting, claim, clause, stand_in};

    #[stand_in(super::GEO)]
    fn faithful_geo() -> Geo {
        Geo {
            kind: Kind::Faithful,
        }
    }

    #[stand_in(super::GEO)]
    fn cached_geo() -> Geo {
        Geo {
            kind: Kind::FaithfulCached,
        }
    }

    #[stand_in(super::GEO)]
    fn always_ok_geo() -> Geo {
        Geo {
            kind: Kind::AlwaysOk,
        }
    }

    #[stand_in(super::GEO)]
    fn always_zero_geo() -> Geo {
        Geo {
            kind: Kind::AlwaysZero,
        }
    }

    #[stand_in(super::GEO)]
    fn denied_geo() -> Geo {
        Geo { kind: Kind::Denied }
    }

    #[claim(super::GEO,
        statement = "a known address returns OK",
        scope = "a toy subject in this test process: no real subject",
        version = any,
        control = none,
        faithful = [faithful_geo, cached_geo],
        fails_if = [always_zero_geo, denied_geo])]
    fn known_address(g: &Geo) {
        let status = g.geocode("1600 Amphitheatre Parkway");
        asserting(|| assert_eq!(status, "OK"));
    }

    #[claim(super::GEO,
        statement = "an impossible address returns ZERO_RESULTS",
        scope = "a toy subject in this test process: no real subject",
        version = any,
        control = known_address,
        faithful = [faithful_geo, cached_geo],
        fails_if = [always_ok_geo, denied_geo])]
    fn impossible_address(g: &Geo) {
        let status = g.geocode("nowhere");
        asserting(|| assert_eq!(status, "ZERO_RESULTS"));
    }

    /// `faithful = []`, the same as leaving it out.
    #[claim(super::GEO,
        statement = "a known address is not denied",
        scope = "a toy subject in this test process: no real subject",
        version = any,
        control = none,
        faithful = [],
        fails_if = [denied_geo])]
    fn not_denied(g: &Geo) {
        let status = g.geocode("1600 Amphitheatre Parkway");
        asserting(|| assert_ne!(status, "REQUEST_DENIED"));
    }

    /// No `faithful` key: the claim names no faithful stand-in (Q52 b).
    #[claim(super::GEO,
        statement = "a known address is not refused",
        scope = "a toy subject in this test process: no real subject",
        version = any,
        control = none,
        fails_if = [denied_geo])]
    fn not_refused(g: &Geo) {
        let status = g.geocode("1600 Amphitheatre Parkway");
        asserting(|| assert_ne!(status, "REQUEST_DENIED"));
    }

    /// A stand-in in a submodule: `fails_if` names it by a path with `::`.
    pub mod more {
        use super::super::{Geo, Kind};

        #[nmax::stand_in(super::super::GEO)]
        fn denied_too() -> Geo {
            Geo { kind: Kind::Denied }
        }
    }

    #[claim(super::GEO,
        statement = "a known address is not denied, a stand-in named by path",
        scope = "a toy subject in this test process: no real subject",
        version = any,
        control = none,
        fails_if = [more::denied_too])]
    fn not_denied_by_path(g: &Geo) {
        let status = g.geocode("1600 Amphitheatre Parkway");
        asserting(|| assert_ne!(status, "REQUEST_DENIED"));
    }

    /// Two clauses; the second needs the first, and a helper asserts it
    /// through the claim's module.
    #[claim(super::GEO,
        clauses = [
            KNOWN = "a known address returns OK",
            IMPOSSIBLE = "an impossible address returns ZERO_RESULTS",
        ],
        scope = "a toy subject in this test process: no real subject",
        version = any,
        needs = [IMPOSSIBLE: [KNOWN]],
        control = none,
        faithful = [faithful_geo, cached_geo],
        fails_if = [KNOWN: [always_zero_geo], IMPOSSIBLE: [always_ok_geo]])]
    fn both_addresses(g: &Geo) {
        let status = g.geocode("1600 Amphitheatre Parkway");
        let Some(()) = clause(KNOWN, || assert_eq!(status, "OK")) else {
            return;
        };
        impossible_clause(g);
    }

    fn impossible_clause(g: &Geo) {
        let status = g.geocode("nowhere");
        clause(both_addresses::IMPOSSIBLE, || {
            assert_eq!(status, "ZERO_RESULTS")
        });
    }

    /// The real geocoder set up to answer every address OK; it reads the
    /// real value and builds another.
    #[nmax::perturbation(super::GEO)]
    fn answers_ok(real: &Geo) -> Result<Geo, Box<dyn std::error::Error>> {
        assert_eq!(real.kind, Kind::Faithful);
        Ok(Geo {
            kind: Kind::AlwaysOk,
        })
    }

    /// IMPOSSIBLE's only wrong world is a perturbation: the real tier runs
    /// it; KNOWN's is a stand-in; a one-clause claim lists a perturbation and a
    /// stand-in.
    #[claim(super::GEO,
        clauses = [
            KNOWN = "a known address returns OK",
            IMPOSSIBLE = "an impossible address returns ZERO_RESULTS",
        ],
        scope = "a toy subject in this test process: no real subject",
        version = any,
        control = none,
        faithful = [faithful_geo],
        fails_if = [KNOWN: [always_zero_geo], IMPOSSIBLE: [answers_ok]])]
    fn perturbed(g: &Geo) {
        let (known, nowhere) = (g.geocode("1600 Amphitheatre Parkway"), g.geocode("nowhere"));
        clause(KNOWN, || assert_eq!(known, "OK"));
        clause(IMPOSSIBLE, || assert_eq!(nowhere, "ZERO_RESULTS"));
    }

    nmax::assumption!(
        answers_are_stateless,
        about = "toy:geocoder",
        statement = "the toy geocoder answers each address the same way every time",
        context = "a toy belief for the macros' field-by-field test (2026-12-07); nothing real relies on it"
    );

    /// A stand-in that depends on an assumption.
    #[stand_in(super::GEO, depends_on = [answers_are_stateless])]
    fn stateless_geo() -> Geo {
        Geo {
            kind: Kind::Faithful,
        }
    }

    /// A range, a dependency, and a stand-in with one.
    #[claim(super::GEO,
        statement = "a known address returns OK, with a range and a dependency",
        scope = "the toy geocoder in this process: no network, no quota",
        version = ">= 1.2, <2",
        depends_on = [answers_are_stateless],
        control = none,
        faithful = [stateless_geo],
        fails_if = [always_zero_geo])]
    fn ranged(g: &Geo) {
        let status = g.geocode("1600 Amphitheatre Parkway");
        asserting(|| assert_eq!(status, "OK"));
    }

    /// Opaque values.
    #[claim(super::GEO,
        clauses = [KNOWN = "a known address returns OK"],
        scope = "the toy geocoder in this process",
        version = exact("sha256:0a1b2c3d", "2001-02-03"),
        control = none,
        fails_if = [KNOWN: [always_zero_geo]])]
    fn exact_version(g: &Geo) {
        let status = g.geocode("1600 Amphitheatre Parkway");
        clause(KNOWN, || assert_eq!(status, "OK"));
    }

    #[claim(super::GEO,
        statement = "an impossible address returns ZERO_RESULTS, perturbed",
        scope = "a toy subject in this test process: no real subject",
        version = any,
        control = none,
        faithful = [faithful_geo],
        fails_if = [answers_ok, always_ok_geo])]
    fn perturbed_statement(g: &Geo) {
        let status = g.geocode("nowhere");
        asserting(|| assert_eq!(status, "ZERO_RESULTS"));
    }
}

#[test]
fn the_macros_build_perturbations_and_wrong_worlds() {
    use geo::*;
    let p = &answers_ok::PERTURBATION;
    assert_eq!(p.id, "claims::geo::answers_ok");
    assert!(ptr::eq(p.interface, &GEO));
    let made = (p.make)(&Geo {
        kind: Kind::Faithful,
    })
    .expect("a perturbed value");
    assert_eq!(made.kind, Kind::AlwaysOk);
    assert!(ptr::eq(&answers_ok::WRONG_WORLD, p));
    assert!(ptr::eq(
        &always_ok_geo::WRONG_WORLD,
        &always_ok_geo::STAND_IN
    ));

    let Clauses::Named(cs) = &perturbed::CLAIM.clauses else {
        panic!("named clauses")
    };
    assert_eq!(world_ids(cs[0].fails_if), ["claims::geo::always_zero_geo"]);
    assert_eq!(world_ids(cs[1].fails_if), ["claims::geo::answers_ok"]);
    assert!(ptr::addr_eq(cs[1].fails_if[0], p));

    let s = &perturbed_statement::CLAIM;
    let Clauses::Statement { fails_if } = &s.clauses else {
        panic!("the implicit clause")
    };
    assert_eq!(
        world_ids(fails_if),
        ["claims::geo::answers_ok", "claims::geo::always_ok_geo"]
    );
    assert_eq!(
        ids(&s.wrong_world_stand_ins()),
        ["claims::geo::always_ok_geo"]
    );
    let perts: Vec<&str> = s.perturbations().iter().map(|p| p.id).collect();
    assert_eq!(perts, ["claims::geo::answers_ok"]);
}

fn passes(body: fn(&Geo), kind: Kind) -> bool {
    catch_unwind(AssertUnwindSafe(|| body(&Geo { kind }))).is_ok()
}

fn ids(stand_ins: &[&StandInDecl<Geo>]) -> Vec<&'static str> {
    stand_ins.iter().map(|f| f.id).collect()
}

fn world_ids(worlds: &[&dyn WrongWorld<Geo>]) -> Vec<&'static str> {
    worlds
        .iter()
        .map(|w| match w.kind() {
            WrongWorldKind::StandIn(f) => f.id,
            WrongWorldKind::Perturbation(p) => p.id,
            _ => panic!("a wrong world of a kind this test doesn't know"),
        })
        .collect()
}

#[test]
fn the_macros_build_the_declarations_the_attributes_say() {
    use geo::*;
    let c = &impossible_address::CLAIM;
    let k = &known_address::CLAIM;

    assert_eq!(c.id, "claims::geo::impossible_address");
    assert_eq!(k.id, "claims::geo::known_address");
    assert!(ptr::eq(c.interface, &GEO) && ptr::eq(k.interface, &GEO));
    assert!(ptr::eq(c.control.expect("a control"), k));
    assert!(k.control.is_none());

    assert_eq!(
        ids(c.faithful),
        ["claims::geo::faithful_geo", "claims::geo::cached_geo"]
    );
    assert_eq!(
        ids(&c.wrong_world_stand_ins()),
        ["claims::geo::always_ok_geo", "claims::geo::denied_geo"]
    );
    assert_eq!(
        ids(&k.wrong_world_stand_ins()),
        ["claims::geo::always_zero_geo", "claims::geo::denied_geo"]
    );
    assert!(ptr::eq(c.faithful[0], &faithful_geo::STAND_IN));
    assert!(ptr::eq(c.faithful[1], &cached_geo::STAND_IN));
    assert!(ptr::eq(
        c.wrong_world_stand_ins()[0],
        &always_ok_geo::STAND_IN
    ));
    assert!(ptr::eq(c.wrong_world_stand_ins()[1], &denied_geo::STAND_IN));
    assert!(ptr::eq(k.faithful[0], &faithful_geo::STAND_IN));
    assert!(ptr::eq(
        k.wrong_world_stand_ins()[0],
        &always_zero_geo::STAND_IN
    ));
    let n = &not_refused::CLAIM;
    assert!(n.faithful.is_empty() && n.control.is_none());
    assert!(not_denied::CLAIM.faithful.is_empty());
    assert_eq!(ids(&n.wrong_world_stand_ins()), ["claims::geo::denied_geo"]);

    for (stand_in, kind) in [
        (&faithful_geo::STAND_IN, Kind::Faithful),
        (&cached_geo::STAND_IN, Kind::FaithfulCached),
        (&always_ok_geo::STAND_IN, Kind::AlwaysOk),
        (&always_zero_geo::STAND_IN, Kind::AlwaysZero),
        (&denied_geo::STAND_IN, Kind::Denied),
    ] {
        assert!(ptr::eq(stand_in.interface, &GEO), "{}", stand_in.id);
        assert_eq!((stand_in.make)().kind, kind, "{}", stand_in.id);
    }

    // Each body is its own function: they disagree on these two geocoders.
    assert!(!passes(c.body, Kind::AlwaysOk) && passes(k.body, Kind::AlwaysOk));
    assert!(passes(c.body, Kind::AlwaysZero) && !passes(k.body, Kind::AlwaysZero));
}

#[test]
fn the_macro_builds_named_clauses_and_their_constants() {
    use geo::*;
    let c = &both_addresses::CLAIM;
    assert_eq!(c.id, "claims::geo::both_addresses");
    let Clauses::Named(cs) = &c.clauses else {
        panic!("named clauses")
    };
    assert_eq!(cs.len(), 2);
    assert_eq!(
        (cs[0].name, cs[0].text, cs[0].needs),
        ("KNOWN", "a known address returns OK", &[] as &[&str])
    );
    assert_eq!(
        (cs[1].name, cs[1].text, cs[1].needs),
        (
            "IMPOSSIBLE",
            "an impossible address returns ZERO_RESULTS",
            &["KNOWN"] as &[&str]
        )
    );
    assert_eq!(world_ids(cs[0].fails_if), ["claims::geo::always_zero_geo"]);
    assert_eq!(world_ids(cs[1].fails_if), ["claims::geo::always_ok_geo"]);
    assert!(ptr::addr_eq(cs[1].fails_if[0], &always_ok_geo::STAND_IN));
    assert_eq!(
        both_addresses::KNOWN,
        Clause {
            claim: "claims::geo::both_addresses",
            name: "KNOWN"
        }
    );
    assert_eq!(both_addresses::IMPOSSIBLE.claim, c.id);
    assert!(matches!(
        known_address::CLAIM.clauses,
        Clauses::Statement { .. }
    ));
    assert_eq!(
        ids(&not_denied_by_path::CLAIM.wrong_world_stand_ins()),
        ["claims::geo::more::denied_too"]
    );
}

#[test]
fn the_macros_carry_scope_version_and_dependencies() {
    use geo::*;
    let r = &ranged::CLAIM;
    assert_eq!(
        r.scope,
        "the toy geocoder in this process: no network, no quota"
    );
    assert_eq!(r.version, nmax::DeclaredVersion::Range(">= 1.2, <2"));
    assert_eq!(r.version.to_core().to_string(), ">= 1.2, <2");
    assert_eq!(r.depends_on.len(), 1);
    assert!(ptr::eq(r.depends_on[0], &answers_are_stateless::ASSUMPTION));
    assert_eq!(
        r.depends_on[0].statement,
        "the toy geocoder answers each address the same way every time"
    );
    let s = &stateless_geo::STAND_IN;
    assert_eq!(s.depends_on.len(), 1);
    assert!(ptr::eq(s.depends_on[0], &answers_are_stateless::ASSUMPTION));
    assert!(always_zero_geo::STAND_IN.depends_on.is_empty());

    let e = &exact_version::CLAIM;
    assert_eq!(
        e.version,
        nmax::DeclaredVersion::Exact(&["sha256:0a1b2c3d", "2001-02-03"])
    );
    assert_eq!(
        e.version.to_core().to_string(),
        r#"exact("sha256:0a1b2c3d", "2001-02-03")"#
    );
    assert_eq!(e.scope, "the toy geocoder in this process");
    assert!(e.depends_on.is_empty());

    let k = &known_address::CLAIM;
    assert_eq!(k.version, nmax::DeclaredVersion::Any);
    assert_eq!(k.version.to_core().to_string(), "any");
    assert_eq!(
        k.scope,
        "a toy subject in this test process: no real subject"
    );
}
