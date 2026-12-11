//! A claim function taking `&mut T`.
// expect-at: 15:20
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
fn mut_argument(g: &mut Geo) {
    zero_results(g);
}
