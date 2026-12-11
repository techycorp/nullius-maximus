//! `depends_on` on a perturbation: it is the real subject.
// expect-at: 14:27
// expect-text: nmax::perturbation: a perturbation has no `depends_on`

use crate::toy::{GEO, Geo, Kind};

nmax::assumption!(
    restarts_cleanly,
    about = "toy:geocoder",
    statement = "a restarted geocoder keeps no state",
    context = "a toy belief"
);

#[nmax::perturbation(GEO, depends_on = [restarts_cleanly])]
fn restarted(_: &Geo) -> Result<Geo, Box<dyn std::error::Error>> {
    Ok(Geo::new(Kind::AlwaysOk))
}
