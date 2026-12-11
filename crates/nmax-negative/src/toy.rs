//! A toy geocoder, a valid interface, and stand-ins for the cases to name.
#![allow(dead_code)]

#[derive(Clone, Copy)]
pub enum Kind {
    Faithful,
    AlwaysOk,
    /// Answers every address with ZERO_RESULTS.
    AlwaysZero,
    Denied,
    Down,
}

pub struct Geo {
    kind: Kind,
}

impl Geo {
    pub fn new(kind: Kind) -> Self {
        Self { kind }
    }

    pub fn geocode(&self, address: &str) -> &'static str {
        match self.kind {
            Kind::Faithful if address == "nowhere" => "ZERO_RESULTS",
            Kind::Faithful | Kind::AlwaysOk => "OK",
            Kind::AlwaysZero => "ZERO_RESULTS",
            Kind::Denied => "REQUEST_DENIED",
            Kind::Down => panic!("connection refused"),
        }
    }
}

nmax::interface! {
    pub GEO: Geo,
    about = "toy:geocoder",
    real = || Ok(Geo::new(Kind::Faithful)),
    unreachable = || Geo::new(Kind::Down),
}

/// A faithful stand-in and a wrong-world one, for the compile-error cases.
#[nmax::stand_in(GEO)]
pub fn ok_stand_in() -> Geo {
    Geo::new(Kind::Faithful)
}

#[nmax::stand_in(GEO)]
pub fn bad_stand_in() -> Geo {
    Geo::new(Kind::AlwaysOk)
}

pub fn zero_results(g: &Geo) {
    let status = g.geocode("nowhere");
    nmax::asserting(|| assert_eq!(status, "ZERO_RESULTS"));
}

/// A second wrong-world stand-in, for claims with two clauses.
#[nmax::stand_in(GEO)]
pub fn denied_stand_in() -> Geo {
    Geo::new(Kind::Denied)
}
