//! A reserved clause name.
// expect-at: 9:16
// expect-text: nmax::claim: `CLAIM` is reserved; name the clause otherwise

use crate::toy::{GEO, Geo, bad_stand_in, denied_stand_in, ok_stand_in};
use nmax::{claim, clause};

#[claim(GEO,
    clauses = [CLAIM = "an impossible address returns ZERO_RESULTS"],
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [ok_stand_in],
    fails_if = [CLAIM: [bad_stand_in]])]
fn clause_reserved_name(g: &Geo) {
    let _ = g;
}
