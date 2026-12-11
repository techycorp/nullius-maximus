//! A key a stand-in doesn't take.
// expect-at: 14:23
// expect-text: nmax::stand_in: unknown key; expected depends_on

use crate::toy::{GEO, Geo, Kind};

nmax::assumption!(
    quota,
    about = "toy:geocoder",
    statement = "quota exhaustion returns OVER_QUERY_LIMIT",
    context = "a toy belief"
);

#[nmax::stand_in(GEO, depend_on = [quota])]
fn misspelt() -> Geo {
    Geo::new(Kind::Faithful)
}
