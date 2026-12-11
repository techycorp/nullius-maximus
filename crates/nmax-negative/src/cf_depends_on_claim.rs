//! `depends_on` naming a claim: a claim has no `ASSUMPTION`.
// expect-at: 24:19
// expect-code: E0425
// expect-text: `ASSUMPTION` in module `a_claim`

use crate::toy::{GEO, Geo, bad_stand_in, ok_stand_in, zero_results};
use nmax::claim;

#[claim(GEO,
    statement = "a valid claim",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [ok_stand_in],
    fails_if = [bad_stand_in])]
fn a_claim(g: &Geo) {
    zero_results(g);
}

#[claim(GEO,
    statement = "an impossible address returns ZERO_RESULTS",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    depends_on = [a_claim],
    control = none,
    faithful = [ok_stand_in],
    fails_if = [bad_stand_in])]
fn depends_on_claim(g: &Geo) {
    zero_results(g);
}
