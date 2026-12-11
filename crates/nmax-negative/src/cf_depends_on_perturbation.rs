//! `depends_on` naming a perturbation: a perturbation has no `ASSUMPTION`.
// expect-at: 18:19
// expect-code: E0425
// expect-text: `ASSUMPTION` in module `restarted`

use crate::toy::{GEO, Geo, Kind, bad_stand_in, ok_stand_in, zero_results};
use nmax::claim;

#[nmax::perturbation(GEO)]
fn restarted(_: &Geo) -> Result<Geo, Box<dyn std::error::Error>> {
    Ok(Geo::new(Kind::AlwaysOk))
}

#[claim(GEO,
    statement = "an impossible address returns ZERO_RESULTS",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    depends_on = [restarted],
    control = none,
    faithful = [ok_stand_in],
    fails_if = [bad_stand_in])]
fn depends_on_perturbation(g: &Geo) {
    zero_results(g);
}
