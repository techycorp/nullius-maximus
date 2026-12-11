//! An empty `clauses`.
// expect-at: 9:15
// expect-text: nmax::claim: `clauses` is empty

use crate::toy::{GEO, Geo, bad_stand_in, denied_stand_in, ok_stand_in};
use nmax::{claim, clause};

#[claim(GEO,
    clauses = [],
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [ok_stand_in],
    fails_if = [])]
fn clauses_empty(g: &Geo) {
    let _ = g;
}
