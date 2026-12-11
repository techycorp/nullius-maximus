//! A blank `statement`.
// expect-at: 9:17
// expect-text: nmax::claim: `statement` is empty

use crate::toy::{GEO, Geo, bad_stand_in, ok_stand_in, zero_results};
use nmax::claim;

#[claim(GEO,
    statement = "  ",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [ok_stand_in],
    fails_if = [bad_stand_in])]
fn empty_statement(g: &Geo) {
    zero_results(g);
}
