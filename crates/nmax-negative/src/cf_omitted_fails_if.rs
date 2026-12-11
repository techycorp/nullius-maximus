//! A `fails_if` left out.
// expect-at: 8:1
// expect-text: nmax::claim: `fails_if` is required (`fails_if = [wrong worlds]`, each a stand-in or a perturbation)

use crate::toy::{GEO, Geo, bad_stand_in, ok_stand_in, zero_results};
use nmax::claim;

#[claim(GEO,
    statement = "an impossible address returns ZERO_RESULTS",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [ok_stand_in])]
fn omitted_fails_if(g: &Geo) {
    zero_results(g);
}
