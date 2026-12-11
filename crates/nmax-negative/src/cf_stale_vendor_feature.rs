//! A consumer still enabling the `vendor` feature (renamed `real`,
//! Decision 35): a hard error, not a run with no real-tier tests.
// expect-at: 9:1
// expect-text: nmax: the `vendor` feature is now `real` (Decision 35)

use crate::toy::{GEO, Geo, bad_stand_in, ok_stand_in, zero_results};
use nmax::claim;

#[claim(GEO,
    statement = "an impossible address returns ZERO_RESULTS",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [ok_stand_in],
    fails_if = [bad_stand_in])]
fn stale(g: &Geo) {
    zero_results(g);
}
