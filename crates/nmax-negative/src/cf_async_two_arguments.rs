//! An async claim function taking two arguments.
// expect-at: 15:1
// expect-text: nmax::claim: a claim function is a plain `fn` taking one argument

use crate::toy::{GEO, Geo, bad_stand_in, ok_stand_in, zero_results};
use nmax::claim;

#[claim(GEO,
    statement = "an impossible address returns ZERO_RESULTS",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [ok_stand_in],
    fails_if = [bad_stand_in])]
async fn async_two_arguments(g: &Geo, _: &Geo) {
    zero_results(g);
}
