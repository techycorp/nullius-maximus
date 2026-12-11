//! A trailing dot.
// expect-at: 11:15
// expect-text: nmax::claim: `version`: `1.2.` ends with `.`

use crate::toy::{GEO, Geo, bad_stand_in, ok_stand_in, zero_results};
use nmax::claim;

#[claim(GEO,
    statement = "an impossible address returns ZERO_RESULTS",
    scope = "a toy subject in this test process: no real subject",
    version = "=1.2.",
    control = none,
    faithful = [ok_stand_in],
    fails_if = [bad_stand_in])]
fn version_trailing_dot(g: &Geo) {
    zero_results(g);
}
