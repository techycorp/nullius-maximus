//! A body naming a clause its claim doesn't declare.
// expect-at: 19:12
// expect-code: E0425
// expect-text: cannot find value `NOT_DENYED` in this scope

use crate::toy::{GEO, Geo, bad_stand_in, denied_stand_in, ok_stand_in};
use nmax::{claim, clause};

#[claim(GEO,
    clauses = [ZERO = "an impossible address returns ZERO_RESULTS", NOT_DENIED = "it isn't denied"],
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [ok_stand_in],
    fails_if = [ZERO: [bad_stand_in], NOT_DENIED: [denied_stand_in]])]
fn clause_unknown_constant(g: &Geo) {
    let status = g.geocode("nowhere");
    clause(ZERO, || assert_eq!(status, "ZERO_RESULTS"));
    clause(NOT_DENYED, || assert_ne!(status, "REQUEST_DENIED"));
}
