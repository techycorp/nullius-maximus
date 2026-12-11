//! `needs` alongside `statement`.
// expect-at: 12:5
// expect-text: nmax::claim: `needs` names clauses

use crate::toy::{GEO, Geo, bad_stand_in, ok_stand_in, zero_results};
use nmax::claim;

#[claim(GEO,
    statement = "an impossible address returns ZERO_RESULTS",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    needs = [ZERO: [OTHER]],
    control = none,
    faithful = [ok_stand_in],
    fails_if = [bad_stand_in])]
fn needs_with_statement(g: &Geo) {
    zero_results(g);
}
