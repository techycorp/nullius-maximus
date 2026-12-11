//! A stand-in taking an argument.
// expect-at: 8:27
// expect-text: nmax::stand_in: a stand-in is a plain `fn` with no arguments

use crate::toy::{GEO, Geo, Kind};

#[nmax::stand_in(GEO)]
fn stand_in_with_argument(kind: Kind) -> Geo {
    Geo::new(kind)
}
