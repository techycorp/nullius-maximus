//! The layer every binding shares (Q92; the archive's python-wrapper plan,
//! PY2): a binding reads its language's values into these plain types, calls
//! these functions, and gives back what they return. The declaration checks'
//! classification and wording, the conversion to the core's model and the
//! calls' logic are here once, worded through the binding's
//! [`Vocabulary`](crate::Vocabulary); a binding keeps only its language's
//! value reading and its exports.
//!
//! - `check`: declarations as a binding found them, and their checks.
//! - `data`: declarations, runs, run tables and headers as plain data, and
//!   their conversion to the core's types.
//! - `calls`: the binding's calls over that data.

mod calls;
mod check;
mod data;
mod words;

pub use calls::*;
pub use check::*;
pub use data::*;
