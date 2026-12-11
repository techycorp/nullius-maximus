//! A control naming a stand-in: a stand-in has no `CLAIM`.
// expect-at: 13:15
// expect-code: E0425
// expect-text: `CLAIM` in module `ok_stand_in`

use crate::toy::{GEO, Geo, bad_stand_in, ok_stand_in, zero_results};
use nmax::claim;

#[claim(GEO,
    statement = "an impossible address returns ZERO_RESULTS",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = ok_stand_in,
    faithful = [ok_stand_in],
    fails_if = [bad_stand_in])]
fn control_is_stand_in(g: &Geo) {
    zero_results(g);
}
