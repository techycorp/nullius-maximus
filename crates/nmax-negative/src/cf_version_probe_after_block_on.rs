//! `version_probe` after `block_on`: the keys go in order, `block_on` last.
// expect-at: 13:5
// expect-text: no rules expected

use crate::toy::{Geo, Kind};

nmax::interface! {
    PROBED: Geo,
    about = "toy:geocoder",
    real = || Ok(Geo::new(Kind::Faithful)),
    unreachable = || Geo::new(Kind::Down),
    block_on = |_| (),
    version_probe = |_: &Geo| Ok("1.2.3".to_owned()),
}
