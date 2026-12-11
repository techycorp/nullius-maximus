//! Assumptions (Decision 32), as `nmax::assumption!` declares them.

/// A belief nothing checks: no evidence, no links, never green.
pub struct AssumptionDecl {
    /// `crate::module::name`, as for [`crate::StandInDecl::id`].
    pub id: &'static str,
    pub about: &'static str,
    pub statement: &'static str,
    /// How the belief was formed: where it was seen, the date and version.
    pub context: &'static str,
}

impl AssumptionDecl {
    /// The report the generated test shows as its ignore reason.
    pub fn report(&self) -> String {
        nmax_core::assumption::report(self.about, self.statement, self.context)
    }

    /// The line `cargo test -- --list --format terse` prints for the
    /// generated test: what a custom harness (`harness = false`) prints for
    /// each of its assumptions under `--list`, so the ratchet counts it.
    pub fn list_line(&self) -> String {
        format!("{}::nmax_assumption: test", self.id_in_crate())
    }

    /// The ID without its crate name, as libtest names tests.
    fn id_in_crate(&self) -> &'static str {
        self.id.split_once("::").map_or(self.id, |(_, rest)| rest)
    }
}

#[cfg(test)]
mod tests {
    use super::AssumptionDecl;

    #[test]
    fn the_list_line_names_the_test_as_libtest_does() {
        let a = AssumptionDecl {
            id: "my_crate::geo::quota",
            about: "a",
            statement: "s",
            context: "c",
        };
        assert_eq!(a.list_line(), "geo::quota::nmax_assumption: test");
        assert!(a.report().contains("\n  context:   c"));
    }
}
