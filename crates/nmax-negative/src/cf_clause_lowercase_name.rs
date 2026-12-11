//! A clause name that isn't uppercase.
// expect-at: 9:16
// expect-text: nmax::claim: clause name `zero` isn't an uppercase identifier

use crate::toy::{GEO, Geo, bad_stand_in, denied_stand_in, ok_stand_in};
use nmax::{claim, clause};

#[claim(GEO,
    clauses = [zero = "an impossible address returns ZERO_RESULTS"],
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [ok_stand_in],
    fails_if = [zero: [bad_stand_in]])]
fn clause_lowercase_name(g: &Geo) {
    let _ = g;
}
