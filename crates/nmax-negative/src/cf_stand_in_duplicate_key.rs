//! `depends_on` given twice on a stand-in.
// expect-at: 14:45
// expect-text: nmax::stand_in: `depends_on` given twice

use crate::toy::{GEO, Geo, Kind};

nmax::assumption!(
    quota,
    about = "toy:geocoder",
    statement = "quota exhaustion returns OVER_QUERY_LIMIT",
    context = "a toy belief"
);

#[nmax::stand_in(GEO, depends_on = [quota], depends_on = [quota])]
fn twice() -> Geo {
    Geo::new(Kind::Faithful)
}
