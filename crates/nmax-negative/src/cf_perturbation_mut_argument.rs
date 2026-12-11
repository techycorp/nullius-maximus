//! A perturbation taking `&mut T`: it reads the real value, never mutates it.
// expect-at: 8:17
// expect-text: nmax::perturbation: a perturbation is a plain `fn` taking one argument, `&T`, the real value

use crate::toy::{GEO, Geo, Kind};

#[nmax::perturbation(GEO)]
fn restarted(_: &mut Geo) -> Result<Geo, Box<dyn std::error::Error>> {
    Ok(Geo::new(Kind::AlwaysOk))
}
