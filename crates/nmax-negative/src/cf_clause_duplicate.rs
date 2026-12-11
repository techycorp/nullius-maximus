//! A clause declared twice.
// expect-at: 12:9
// expect-text: nmax::claim: clause `ZERO` declared twice

use crate::toy::{GEO, Geo, bad_stand_in, denied_stand_in, ok_stand_in};
use nmax::{claim, clause};

#[claim(GEO,
    clauses = [
        ZERO = "an impossible address returns ZERO_RESULTS",
        NOT_DENIED = "it isn't denied",
        ZERO = "again",
    ],
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [ok_stand_in],
    fails_if = [ZERO: [bad_stand_in], NOT_DENIED: [denied_stand_in]])]
fn clause_duplicate(g: &Geo) {
    let status = g.geocode("nowhere");
    clause(ZERO, || assert_eq!(status, "ZERO_RESULTS"));
    clause(NOT_DENIED, || assert_ne!(status, "REQUEST_DENIED"));
}
