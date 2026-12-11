//! nmax-core: the object model, `validate`, `plan` and the verdict,
//! matching the Lean model in `spec/lean`.

pub mod assumption;
pub mod bind;
pub mod declare;
pub mod events;
pub mod model;
pub mod neighbourhood;
pub mod quote;
pub mod ratchet;
pub mod real_tier;
pub mod record;
pub mod report;
pub mod run;
pub mod validate;
pub mod version;

pub use declare::Vocabulary;
pub use model::{About, Claim, ClaimId, ClauseId, Evidence, Model, WorldDecl, WorldId};
pub use record::{ClauseState, Clauses, project};
#[allow(deprecated)]
pub use run::verdict_vendor;
pub use run::{
    Outcome, Reason, RunId, RunTable, Tier, plan, verdict, verdict_fast, verdict_real_tier, whole,
};
pub use validate::{ValidationError, validate, validate_claim};
