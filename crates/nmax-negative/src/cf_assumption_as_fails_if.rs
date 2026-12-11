//! `fails_if` naming an assumption: an assumption has no `WRONG_WORLD`.
// expect-at: 22:17
// expect-code: E0425
// expect-text: `WRONG_WORLD` in module `quota_belief`

use crate::toy::{GEO, Geo, bad_stand_in, ok_stand_in, zero_results};
use nmax::claim;

nmax::assumption!(
    quota_belief,
    about = "toy:geocoder",
    statement = "quota exhaustion returns OVER_QUERY_LIMIT",
    context = "seen in a log"
);

#[claim(GEO,
    statement = "an impossible address returns ZERO_RESULTS",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [ok_stand_in],
    fails_if = [quota_belief])]
fn names_an_assumption(g: &Geo) {
    zero_results(g);
}
