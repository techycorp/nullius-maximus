//! The assumption ratchet's cargo side (Decision 41): `nmax ratchet` runs
//! `cargo test --list` and reads the count file; this module turns cargo's
//! listing into test names, which `nmax_core::ratchet` counts and judges.

/// Why the ratchet refuses when cargo can't list the tests.
pub const CARGO_FAILED: &str = "cargo test --list failed (does the workspace build?)";

/// The test names in `cargo test -- --list --format terse`: each
/// `<name>: test` line's name; benches and summary lines are left out.
pub fn test_names(listing: &str) -> Vec<&str> {
    listing
        .lines()
        .filter_map(|l| l.strip_suffix(": test"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTING: &str = "\
assumptions::quota_error::nmax_assumption: test
assumptions::retry_after::nmax_assumption: test
red::green::nmax_fast: test
decoy::nmax_assumption_not: test
decoy::nmax_assumption: bench
";

    #[test]
    fn names_are_the_test_lines_without_their_kind() {
        assert_eq!(
            test_names(LISTING),
            [
                "assumptions::quota_error::nmax_assumption",
                "assumptions::retry_after::nmax_assumption",
                "red::green::nmax_fast",
                "decoy::nmax_assumption_not",
            ]
        );
    }

    #[test]
    fn a_listing_with_no_test_line_has_no_name() {
        assert!(test_names("").is_empty());
        assert!(test_names("0 tests, 0 benchmarks\n").is_empty());
        assert!(test_names("a::nmax_assumption: bench\n").is_empty());
    }
}
