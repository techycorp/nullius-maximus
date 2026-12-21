//! napi's DTOs to and from `nmax_core::bind`'s plain types, field for
//! field: the mapping the Python binding shares (`bindings/shared/map.rs`)
//! and JS's own pieces here. The only rule here is JS's: a key arrives as a
//! JS number and is refused unless it is an integer from 0 to `u32::MAX`;
//! everything else (the checks, the conversion to the core's model, the
//! calls) is the core's.

use nmax_core::bind;

use crate::dto;

#[path = "../../shared/map.rs"]
mod shared;
pub use shared::*;

/// A declaration's key: a JS number that is an integer from 0 to
/// `u32::MAX`, never coerced.
fn key(x: f64) -> Result<u32, String> {
    if x.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&x) {
        Ok(x as u32)
    } else {
        Err(format!(
            "nmax: a key must be an integer from 0 to {}, not {x}",
            u32::MAX
        ))
    }
}

fn decl_kind(k: dto::DeclKind) -> bind::DeclKind {
    match k {
        dto::DeclKind::Subject => bind::DeclKind::Subject,
        dto::DeclKind::StandIn => bind::DeclKind::StandIn,
        dto::DeclKind::Perturbation => bind::DeclKind::Perturbation,
        dto::DeclKind::Claim => bind::DeclKind::Claim,
        dto::DeclKind::Assumption => bind::DeclKind::Assumption,
        dto::DeclKind::Source => bind::DeclKind::Source,
        dto::DeclKind::Other => bind::DeclKind::Other,
    }
}

fn millis(m: &dto::Millis) -> bind::Millis {
    match m {
        dto::Millis::Absent => bind::Millis::Absent,
        dto::Millis::Given { ms, text } => bind::Millis::Given {
            ms: *ms,
            text: text.clone(),
        },
        dto::Millis::Other { found } => bind::Millis::Other {
            found: found.clone(),
        },
    }
}

fn claim_timeout(d: &dto::ClaimDeclaration) -> bind::Millis {
    millis(&d.timeout)
}

fn source_timeout(d: &dto::SourceDeclaration) -> bind::Millis {
    millis(&d.timeout)
}
