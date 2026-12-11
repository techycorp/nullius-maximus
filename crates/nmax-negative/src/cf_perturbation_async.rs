//! An async perturbation: factories are sync (writer's call 10).
// expect-at: 8:10
// expect-text: nmax::perturbation: a perturbation is a plain `fn` taking one argument, `&T`, the real value

use crate::toy::{GEO, Geo, Kind};

#[nmax::perturbation(GEO)]
async fn restarted(_: &Geo) -> Result<Geo, Box<dyn std::error::Error>> {
    Ok(Geo::new(Kind::AlwaysOk))
}
