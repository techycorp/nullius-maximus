//! The DTOs to and from `nmax_core::bind`'s plain types, field for field:
//! the mapping the Node binding shares (`bindings/shared/map.rs`) and
//! Python's own pieces here. The only rule here is the key's (`dto::Key`):
//! an `int` from 0 to `u32::MAX`, refused otherwise; everything else (the
//! checks, the conversion to the core's model, the calls) is the core's.

use nmax_core::bind;

use crate::dto;

#[path = "../../shared/map.rs"]
mod shared;
pub use shared::*;

fn key(k: dto::Key) -> Result<u32, String> {
    k.0
}

fn decl_kind(k: dto::DeclKind) -> bind::DeclKind {
    match k {
        dto::DeclKind::Subject => bind::DeclKind::Subject,
        dto::DeclKind::StandIn => bind::DeclKind::StandIn,
        dto::DeclKind::OwnCodeStandIn => bind::DeclKind::OwnCodeStandIn,
        dto::DeclKind::Perturbation => bind::DeclKind::Perturbation,
        dto::DeclKind::Claim => bind::DeclKind::Claim,
        dto::DeclKind::Assumption => bind::DeclKind::Assumption,
        dto::DeclKind::Source => bind::DeclKind::Source,
        dto::DeclKind::Other => bind::DeclKind::Other,
    }
}

// Python has no `timeout` (writer's call 7), so it is always absent.

fn claim_timeout(_: &dto::ClaimDeclaration) -> bind::Millis {
    bind::Millis::Absent
}

fn source_timeout(_: &dto::SourceDeclaration) -> bind::Millis {
    bind::Millis::Absent
}
