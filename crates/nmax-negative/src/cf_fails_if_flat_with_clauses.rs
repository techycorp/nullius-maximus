//! A flat `fails_if` with `clauses`.
// expect-at: 14:17
// expect-text: nmax::claim: with `clauses`, `fails_if` lists each clause's wrong worlds: `fails_if = [K: [wrong worlds], …]` (stand-ins or perturbations)

use crate::toy::{GEO, Geo, bad_stand_in, denied_stand_in, ok_stand_in};
use nmax::{claim, clause};

#[claim(GEO,
    clauses = [ZERO = "an impossible address returns ZERO_RESULTS", NOT_DENIED = "it isn't denied"],
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [ok_stand_in],
    fails_if = [bad_stand_in, denied_stand_in])]
fn fails_if_flat_with_clauses(g: &Geo) {
    let status = g.geocode("nowhere");
    clause(ZERO, || assert_eq!(status, "ZERO_RESULTS"));
    clause(NOT_DENIED, || assert_ne!(status, "REQUEST_DENIED"));
}
