//! A version probe returning `&str`, not `Result<String, Box<dyn Error>>`.
// expect-at: 13:31
// expect-code: E0308
// expect-text: expected `Result<String, Box<dyn Error>>`, found `&str`

use crate::toy::{Geo, Kind};

nmax::interface! {
    PROBED: Geo,
    about = "toy:geocoder",
    real = || Ok(Geo::new(Kind::Faithful)),
    unreachable = || Geo::new(Kind::Down),
    version_probe = |_: &Geo| "1.2.3",
}
