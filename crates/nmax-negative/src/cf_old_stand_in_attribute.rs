//! The stand-in attribute under its name before the stand-in rename (S2).
// expect-at: 8:9
// expect-code: E0433
// expect-text: could not find `fake` in `nmax`

use crate::toy::{GEO, Geo, Kind};

#[nmax::fake(GEO)]
fn old_attribute() -> Geo {
    Geo::new(Kind::Faithful)
}
