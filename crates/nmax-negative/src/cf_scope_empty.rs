//! A blank `scope`.
// expect-at: 10:13
// expect-text: nmax::claim: `scope` is empty

use crate::toy::{GEO, Geo, bad_stand_in, ok_stand_in, zero_results};
use nmax::claim;

#[claim(GEO,
    statement = "an impossible address returns ZERO_RESULTS",
    scope = " ",
    version = any,
    control = none,
    faithful = [ok_stand_in],
    fails_if = [bad_stand_in])]
fn scope_empty(g: &Geo) {
    zero_results(g);
}
