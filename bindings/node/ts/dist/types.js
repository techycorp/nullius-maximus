// The declarations' public types (the archive's ts-wrapper plan, "The
// API"). Each kind is branded, so a position takes only what Rust's paths
// allow there; clause names are typed by the claim's `clauses`. Types are
// erased: every rule is checked again when a declaration runs (declare.ts).
/** The brand every declaration carries, set at run time too. */
export const KIND = Symbol("nmax.kind");
