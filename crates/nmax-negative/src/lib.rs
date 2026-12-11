//! Negative cases for nmax's macros, each behind its own feature and run by
//! `scripts/negative-check`: claims whose evidence fails (`red`), and
//! declarations that must not compile (`cf_*`, each with the error it
//! expects). With no feature, the crate is the shared toy only.

mod toy;

#[cfg(feature = "red")]
mod red;

#[cfg(feature = "assumptions")]
mod assumptions;

#[cfg(feature = "cf_assumption_as_control")]
mod cf_assumption_as_control;
#[cfg(feature = "cf_assumption_as_fails_if")]
mod cf_assumption_as_fails_if;
#[cfg(feature = "cf_assumption_as_faithful")]
mod cf_assumption_as_faithful;
#[cfg(feature = "cf_assumption_duplicate_key")]
mod cf_assumption_duplicate_key;
#[cfg(feature = "cf_assumption_empty_about")]
mod cf_assumption_empty_about;
#[cfg(feature = "cf_assumption_empty_context")]
mod cf_assumption_empty_context;
#[cfg(feature = "cf_assumption_non_literal")]
mod cf_assumption_non_literal;
#[cfg(feature = "cf_assumption_omitted_context")]
mod cf_assumption_omitted_context;
#[cfg(feature = "cf_assumption_same_name_as_claim")]
mod cf_assumption_same_name_as_claim;
#[cfg(feature = "cf_assumption_unknown_key")]
mod cf_assumption_unknown_key;
#[cfg(feature = "cf_async_no_block_on")]
mod cf_async_no_block_on;
#[cfg(feature = "cf_async_two_arguments")]
mod cf_async_two_arguments;
#[cfg(feature = "cf_clause_duplicate")]
mod cf_clause_duplicate;
#[cfg(feature = "cf_clause_empty_text")]
mod cf_clause_empty_text;
#[cfg(feature = "cf_clause_lowercase_name")]
mod cf_clause_lowercase_name;
#[cfg(feature = "cf_clause_no_wrong_world")]
mod cf_clause_no_wrong_world;
#[cfg(feature = "cf_clause_reserved_name")]
mod cf_clause_reserved_name;
#[cfg(feature = "cf_clause_unknown_constant")]
mod cf_clause_unknown_constant;
#[cfg(feature = "cf_clauses_empty")]
mod cf_clauses_empty;
#[cfg(feature = "cf_control_is_stand_in")]
mod cf_control_is_stand_in;
#[cfg(feature = "cf_depends_on_claim")]
mod cf_depends_on_claim;
#[cfg(feature = "cf_depends_on_perturbation")]
mod cf_depends_on_perturbation;
#[cfg(feature = "cf_depends_on_stand_in")]
mod cf_depends_on_stand_in;
#[cfg(feature = "cf_duplicate_key")]
mod cf_duplicate_key;
#[cfg(feature = "cf_empty_statement")]
mod cf_empty_statement;
#[cfg(feature = "cf_fails_if_flat_with_clauses")]
mod cf_fails_if_flat_with_clauses;
#[cfg(feature = "cf_fails_if_keyed_with_statement")]
mod cf_fails_if_keyed_with_statement;
#[cfg(feature = "cf_fails_if_unknown_clause")]
mod cf_fails_if_unknown_clause;
#[cfg(feature = "cf_faithful_is_claim")]
mod cf_faithful_is_claim;
#[cfg(feature = "cf_generic")]
mod cf_generic;
#[cfg(feature = "cf_keys_omitted")]
mod cf_keys_omitted;
#[cfg(feature = "cf_misspelt_none")]
mod cf_misspelt_none;
#[cfg(feature = "cf_mut_argument")]
mod cf_mut_argument;
#[cfg(feature = "cf_needs_cycle")]
mod cf_needs_cycle;
#[cfg(feature = "cf_needs_self")]
mod cf_needs_self;
#[cfg(feature = "cf_needs_unknown_clause")]
mod cf_needs_unknown_clause;
#[cfg(feature = "cf_needs_with_statement")]
mod cf_needs_with_statement;
#[cfg(feature = "cf_no_argument")]
mod cf_no_argument;
#[cfg(feature = "cf_old_stand_in_attribute")]
mod cf_old_stand_in_attribute;
#[cfg(feature = "cf_omitted_control")]
mod cf_omitted_control;
#[cfg(feature = "cf_omitted_fails_if")]
mod cf_omitted_fails_if;
#[cfg(feature = "cf_omitted_statement")]
mod cf_omitted_statement;
#[cfg(feature = "cf_path_under_two_clauses")]
mod cf_path_under_two_clauses;
#[cfg(feature = "cf_perturbation_async")]
mod cf_perturbation_async;
#[cfg(feature = "cf_perturbation_depends_on")]
mod cf_perturbation_depends_on;
#[cfg(feature = "cf_perturbation_in_control")]
mod cf_perturbation_in_control;
#[cfg(feature = "cf_perturbation_in_faithful")]
mod cf_perturbation_in_faithful;
#[cfg(feature = "cf_perturbation_mut_argument")]
mod cf_perturbation_mut_argument;
#[cfg(feature = "cf_returns")]
mod cf_returns;
#[cfg(feature = "cf_scope_empty")]
mod cf_scope_empty;
#[cfg(feature = "cf_scope_omitted")]
mod cf_scope_omitted;
#[cfg(feature = "cf_source_branch_url")]
mod cf_source_branch_url;
#[cfg(feature = "cf_source_clauses")]
mod cf_source_clauses;
#[cfg(feature = "cf_source_duplicate")]
mod cf_source_duplicate;
#[cfg(feature = "cf_source_duplicate_key")]
mod cf_source_duplicate_key;
#[cfg(feature = "cf_source_empty_quote")]
mod cf_source_empty_quote;
#[cfg(feature = "cf_source_empty_statement")]
mod cf_source_empty_statement;
#[cfg(feature = "cf_source_http")]
mod cf_source_http;
#[cfg(feature = "cf_source_keys_omitted")]
mod cf_source_keys_omitted;
#[cfg(feature = "cf_source_no_sources")]
mod cf_source_no_sources;
#[cfg(feature = "cf_source_omitted_about")]
mod cf_source_omitted_about;
#[cfg(feature = "cf_source_omitted_sources")]
mod cf_source_omitted_sources;
#[cfg(feature = "cf_source_omitted_statement")]
mod cf_source_omitted_statement;
#[cfg(feature = "cf_source_pair_duplicate_key")]
mod cf_source_pair_duplicate_key;
#[cfg(feature = "cf_source_pair_missing_quote")]
mod cf_source_pair_missing_quote;
#[cfg(feature = "cf_source_pair_missing_url")]
mod cf_source_pair_missing_url;
#[cfg(feature = "cf_source_pair_unknown_key")]
mod cf_source_pair_unknown_key;
#[cfg(feature = "cf_source_scope_empty")]
mod cf_source_scope_empty;
#[cfg(feature = "cf_source_scope_omitted")]
mod cf_source_scope_omitted;
#[cfg(feature = "cf_source_short_sha")]
mod cf_source_short_sha;
#[cfg(feature = "cf_source_unknown_key")]
mod cf_source_unknown_key;
#[cfg(feature = "cf_source_version_omitted")]
mod cf_source_version_omitted;
#[cfg(feature = "cf_stale_vendor_feature")]
mod cf_stale_vendor_feature;
#[cfg(feature = "cf_stale_vendor_feature_source")]
mod cf_stale_vendor_feature_source;
#[cfg(feature = "cf_stand_in_duplicate_key")]
mod cf_stand_in_duplicate_key;
#[cfg(feature = "cf_stand_in_unknown_key")]
mod cf_stand_in_unknown_key;
#[cfg(feature = "cf_stand_in_with_argument")]
mod cf_stand_in_with_argument;
#[cfg(feature = "cf_statement_and_clauses")]
mod cf_statement_and_clauses;
#[cfg(feature = "cf_two_keys_omitted")]
mod cf_two_keys_omitted;
#[cfg(feature = "cf_unknown_key")]
mod cf_unknown_key;
#[cfg(feature = "cf_unknown_path")]
mod cf_unknown_path;
#[cfg(feature = "cf_version_blank_comparison")]
mod cf_version_blank_comparison;
#[cfg(feature = "cf_version_empty")]
mod cf_version_empty;
#[cfg(feature = "cf_version_empty_part")]
mod cf_version_empty_part;
#[cfg(feature = "cf_version_exact_empty")]
mod cf_version_exact_empty;
#[cfg(feature = "cf_version_exact_is_version")]
mod cf_version_exact_is_version;
#[cfg(feature = "cf_version_exact_none")]
mod cf_version_exact_none;
#[cfg(feature = "cf_version_form")]
mod cf_version_form;
#[cfg(feature = "cf_version_missing")]
mod cf_version_missing;
#[cfg(feature = "cf_version_no_operator")]
mod cf_version_no_operator;
#[cfg(feature = "cf_version_not_digits")]
mod cf_version_not_digits;
#[cfg(feature = "cf_version_omitted")]
mod cf_version_omitted;
#[cfg(feature = "cf_version_or")]
mod cf_version_or;
#[cfg(feature = "cf_version_prefix")]
mod cf_version_prefix;
#[cfg(feature = "cf_version_probe_after_block_on")]
mod cf_version_probe_after_block_on;
#[cfg(feature = "cf_version_probe_returns_str")]
mod cf_version_probe_returns_str;
#[cfg(feature = "cf_version_shorthand")]
mod cf_version_shorthand;
#[cfg(feature = "cf_version_space")]
mod cf_version_space;
#[cfg(feature = "cf_version_star")]
mod cf_version_star;
#[cfg(feature = "cf_version_suffix")]
mod cf_version_suffix;
#[cfg(feature = "cf_version_trailing_dot")]
mod cf_version_trailing_dot;
#[cfg(feature = "cf_version_unknown_operator")]
mod cf_version_unknown_operator;
#[cfg(feature = "cf_version_unsatisfiable")]
mod cf_version_unsatisfiable;
