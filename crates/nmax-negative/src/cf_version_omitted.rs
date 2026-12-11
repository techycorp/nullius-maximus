//! A `version` left out.
// expect-at: 8:1
// expect-text: nmax::claim: `version` is required

use crate::toy::{GEO, Geo, bad_stand_in, ok_stand_in, zero_results};
use nmax::claim;

#[claim(GEO,
    statement = "an impossible address returns ZERO_RESULTS",
    scope = "a toy subject in this test process: no real subject",
    control = none,
    faithful = [ok_stand_in],
    fails_if = [bad_stand_in])]
fn version_omitted(g: &Geo) {
    zero_results(g);
}
