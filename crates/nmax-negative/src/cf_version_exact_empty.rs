//! `exact` with an empty value.
// expect-at: 11:40
// expect-text: nmax::claim: `version`: `exact` has an empty value

use crate::toy::{GEO, Geo, bad_stand_in, ok_stand_in, zero_results};
use nmax::claim;

#[claim(GEO,
    statement = "an impossible address returns ZERO_RESULTS",
    scope = "a toy subject in this test process: no real subject",
    version = exact("sha256:0a1b2c3d", ""),
    control = none,
    faithful = [ok_stand_in],
    fails_if = [bad_stand_in])]
fn exact_empty(g: &Geo) {
    zero_results(g);
}
