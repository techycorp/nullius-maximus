//! A stand-in that doesn't exist.
// expect-at: 14:30
// expect-code: E0433
// expect-text: `no_such_stand_in`

use crate::toy::{GEO, Geo, bad_stand_in, ok_stand_in, zero_results};
use nmax::claim;

#[claim(GEO,
    statement = "an impossible address returns ZERO_RESULTS",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [ok_stand_in, no_such_stand_in],
    fails_if = [bad_stand_in])]
fn unknown_path(g: &Geo) {
    zero_results(g);
}
