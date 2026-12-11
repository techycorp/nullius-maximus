//! An assumption and a claim with one name in one module: rustc refuses
//! the second module, which keeps IDs unique.
// expect-at: 21:1
// expect-code: E0428
// expect-text: the name `impossible` is defined multiple times

use crate::toy::{GEO, Geo, bad_stand_in, ok_stand_in, zero_results};
use nmax::claim;

#[claim(GEO,
    statement = "an impossible address returns ZERO_RESULTS",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [ok_stand_in],
    fails_if = [bad_stand_in])]
fn impossible(g: &Geo) {
    zero_results(g);
}

nmax::assumption!(
    impossible,
    about = "toy:geocoder",
    statement = "quota exhaustion returns OVER_QUERY_LIMIT",
    context = "seen in a log"
);
