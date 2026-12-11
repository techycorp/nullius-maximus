//! An async claim on an interface declared without `block_on`.
// expect-at: 9:9
// expect-code: E0080
// expect-text: nmax::claim: an async claim needs its interface's `block_on`

use crate::toy::{GEO, Geo, bad_stand_in, ok_stand_in, zero_results};
use nmax::claim;

#[claim(GEO,
    statement = "an impossible address returns ZERO_RESULTS",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [ok_stand_in],
    fails_if = [bad_stand_in])]
async fn async_no_block_on(g: &Geo) {
    zero_results(g);
}
