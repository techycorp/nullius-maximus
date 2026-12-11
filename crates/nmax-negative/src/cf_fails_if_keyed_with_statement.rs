//! A keyed `fails_if` with `statement`.
// expect-at: 14:17
// expect-text: nmax::claim: `fails_if` keyed by clause needs `clauses`; with `statement`, `fails_if = [wrong worlds]` (stand-ins or perturbations)

use crate::toy::{GEO, Geo, bad_stand_in, ok_stand_in, zero_results};
use nmax::claim;

#[claim(GEO,
    statement = "an impossible address returns ZERO_RESULTS",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [ok_stand_in],
    fails_if = [ZERO: [bad_stand_in]])]
fn fails_if_keyed_with_statement(g: &Geo) {
    zero_results(g);
}
