//! `faithful` naming a perturbation: a perturbation has no `STAND_IN`.
// expect-at: 19:17
// expect-code: E0425
// expect-text: `STAND_IN` in module `restarted`

use crate::toy::{GEO, Geo, Kind, bad_stand_in, zero_results};
use nmax::claim;

#[nmax::perturbation(GEO)]
fn restarted(_: &Geo) -> Result<Geo, Box<dyn std::error::Error>> {
    Ok(Geo::new(Kind::Faithful))
}

#[claim(GEO,
    statement = "an impossible address returns ZERO_RESULTS",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [restarted],
    fails_if = [bad_stand_in])]
fn perturbation_in_faithful(g: &Geo) {
    zero_results(g);
}
