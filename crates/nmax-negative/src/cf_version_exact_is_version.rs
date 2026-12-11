//! `exact` on a value that parses as a version: that is what `=` is for.
// expect-at: 11:40
// expect-text: nmax::claim: `version`: `1.2.0` is a version: write `=1.2.0`

use crate::toy::{GEO, Geo, bad_stand_in, ok_stand_in, zero_results};
use nmax::claim;

#[claim(GEO,
    statement = "an impossible address returns ZERO_RESULTS",
    scope = "a toy subject in this test process: no real subject",
    version = exact("sha256:0a1b2c3d", "1.2.0"),
    control = none,
    faithful = [ok_stand_in],
    fails_if = [bad_stand_in])]
fn exact_is_version(g: &Geo) {
    zero_results(g);
}
