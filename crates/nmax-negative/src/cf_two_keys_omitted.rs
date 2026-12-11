//! `scope` and `version` both left out: one error names both.
// expect-at: 8:1
// expect-text: nmax::claim: `scope` and `version` are required: `scope = "…"`

use crate::toy::{GEO, Geo, bad_stand_in, ok_stand_in, zero_results};
use nmax::claim;

#[claim(GEO,
    statement = "an impossible address returns ZERO_RESULTS",
    control = none,
    faithful = [ok_stand_in],
    fails_if = [bad_stand_in])]
fn two_keys_omitted(g: &Geo) {
    zero_results(g);
}
