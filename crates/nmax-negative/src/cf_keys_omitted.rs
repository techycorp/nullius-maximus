//! `scope`, `version` and `control` all left out: one error names them all.
// expect-at: 8:1
// expect-text: nmax::claim: `scope`, `version` and `control` are required: `scope = "…"`

use crate::toy::{GEO, Geo, bad_stand_in, ok_stand_in, zero_results};
use nmax::claim;

#[claim(GEO,
    statement = "an impossible address returns ZERO_RESULTS",
    faithful = [ok_stand_in],
    fails_if = [bad_stand_in])]
fn keys_omitted(g: &Geo) {
    zero_results(g);
}
