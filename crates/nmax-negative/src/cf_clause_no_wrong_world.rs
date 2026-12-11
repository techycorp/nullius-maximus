//! A clause with no wrong world.
// expect-at: 9:69
// expect-text: nmax::claim: clause `NOT_DENIED` has no wrong world: list a stand-in or a perturbation under it in `fails_if = [NOT_DENIED: [wrong worlds], …]`

use crate::toy::{GEO, Geo, bad_stand_in, denied_stand_in, ok_stand_in};
use nmax::{claim, clause};

#[claim(GEO,
    clauses = [ZERO = "an impossible address returns ZERO_RESULTS", NOT_DENIED = "it isn't denied"],
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [ok_stand_in],
    fails_if = [ZERO: [bad_stand_in]])]
fn clause_no_wrong_world(g: &Geo) {
    let status = g.geocode("nowhere");
    clause(ZERO, || assert_eq!(status, "ZERO_RESULTS"));
    clause(NOT_DENIED, || assert_ne!(status, "REQUEST_DENIED"));
}
