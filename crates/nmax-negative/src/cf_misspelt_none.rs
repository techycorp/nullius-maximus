//! A misspelt `none` is a path to nothing, not "no control".
// expect-at: 13:15
// expect-code: E0433
// expect-text: `nnoe`

use crate::toy::{GEO, Geo, bad_stand_in, ok_stand_in, zero_results};
use nmax::claim;

#[claim(GEO,
    statement = "an impossible address returns ZERO_RESULTS",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = nnoe,
    faithful = [ok_stand_in],
    fails_if = [bad_stand_in])]
fn misspelt_none(g: &Geo) {
    zero_results(g);
}
