//! A `statement` left out.
// expect-at: 8:1
// expect-text: nmax::claim: `statement` is required

use crate::toy::{GEO, Geo, bad_stand_in, ok_stand_in, zero_results};
use nmax::claim;

#[claim(GEO,
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [ok_stand_in],
    fails_if = [bad_stand_in])]
fn omitted_statement(g: &Geo) {
    zero_results(g);
}
