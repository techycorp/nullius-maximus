//! A key given twice.
// expect-at: 13:5
// expect-text: nmax::claim: `control` given twice

use crate::toy::{GEO, Geo, bad_stand_in, ok_stand_in, zero_results};
use nmax::claim;

#[claim(GEO,
    statement = "an impossible address returns ZERO_RESULTS",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    control = none,
    faithful = [ok_stand_in],
    fails_if = [bad_stand_in])]
fn duplicate_key(g: &Geo) {
    zero_results(g);
}
