//! `nmax._core`, the Python binding: the core's calls over plain data,
//! worded with Python's vocabulary (`Vocabulary::PYTHON`). Rust never holds
//! a Python function (the plan's "The shape"). The DTOs (`dto`) are mapped
//! field for field to `nmax_core::bind`, the layer every binding shares
//! (`map`). Source claims' tiers run in `source`, the GIL released.

mod dto;
mod map;
mod source;

use nmax_core::Vocabulary;
use pyo3::prelude::*;

const PY: &Vocabulary = &Vocabulary::PYTHON;

/// The Cargo features this build was compiled with.
fn features() -> Vec<&'static str> {
    let mut on = Vec::new();
    if cfg!(feature = "local-network") {
        on.push("local-network");
    }
    on
}

pyo3::create_exception!(
    nmax._core,
    BindingError,
    pyo3::exceptions::PyException,
    "A refusal of the binding's input, raised with exactly the core's message."
);

/// A refusal of the binding's input, raised in Python as a `BindingError`
/// with exactly this message.
fn refused(message: String) -> PyErr {
    BindingError::new_err(message)
}

#[pymodule]
mod _core {
    use nmax_core::bind;
    use pyo3::prelude::*;
    use pyo3::types::PyDict;

    use super::{PY, refused};
    use crate::dto::*;
    use crate::map;

    #[pymodule_export]
    use super::BindingError;

    /// The crate's version, the commit it was built from (`build.rs`) and its features.
    #[pyfunction]
    fn version(py: Python<'_>) -> PyResult<Bound<'_, PyDict>> {
        let built = PyDict::new(py);
        built.set_item("version", env!("CARGO_PKG_VERSION"))?;
        built.set_item("commit", env!("NMAX_BUILD_COMMIT"))?;
        built.set_item("features", super::features())?;
        Ok(built)
    }

    /// The violations about the neighbourhood's claim (the control's own are
    /// judged by the control's test), with their failure text.
    #[pyfunction]
    fn validate(neighbourhood: Neighbourhood) -> PyResult<Validated> {
        let n = map::neighbourhood(neighbourhood).map_err(refused)?;
        let v = bind::validate(n).map_err(refused)?;
        Ok(Validated {
            violations: v.violations.into_iter().map(map::violation).collect(),
            failure: v.failure,
        })
    }

    /// The claim's runs in `tier`, in running order, with their names.
    #[pyfunction]
    fn plan(claim: Claim, tier: Tier) -> PyResult<Vec<PlannedRun>> {
        let claim = map::claim(claim).map_err(refused)?;
        Ok(bind::plan(claim, map::tier(tier))
            .into_iter()
            .map(|p| PlannedRun {
                run: map::run_id_dto(&p.run),
                name: p.name,
            })
            .collect())
    }

    /// Judges the neighbourhood's claim on its runs in `tier`.
    #[pyfunction]
    fn judge(neighbourhood: Neighbourhood, tier: Tier, runs: Vec<Run>) -> PyResult<Judged> {
        let n = map::neighbourhood(neighbourhood).map_err(refused)?;
        bind::judge(n, map::tier(tier), map::runs(runs), PY)
            .map(map::judged)
            .map_err(refused)
    }

    /// Whether the real tier runs `run`, given the runs `done` before it.
    #[pyfunction]
    fn real_skip(neighbourhood: Neighbourhood, run: RunId, done: Vec<Run>) -> PyResult<Scheduled> {
        let n = map::neighbourhood(neighbourhood).map_err(refused)?;
        Ok(
            match bind::real_skip(n, &map::run_id(run), map::runs(done), PY).map_err(refused)? {
                bind::Scheduled::Run => Scheduled::Run,
                bind::Scheduled::Skip { reason } => Scheduled::Skip {
                    reason: map::no_row_dto(reason),
                },
            },
        )
    }

    /// Judges the neighbourhood's claim on its real-tier runs, after what
    /// came of the real value, then the version check (Decision 43) on what
    /// the probe came to, joined with the verdict.
    #[pyfunction]
    fn judge_real(
        neighbourhood: Neighbourhood,
        real: RealValue,
        runs: Vec<Run>,
        version: VersionInput,
    ) -> PyResult<Judged> {
        let n = map::neighbourhood(neighbourhood).map_err(refused)?;
        bind::judge_real(
            n,
            map::real_value(real),
            map::runs(runs),
            map::version_input(version),
            PY,
        )
        .map(map::judged)
        .map_err(refused)
    }

    /// Fixture-only: the unfiltered `validate` of a whole model.
    #[pyfunction]
    fn validate_model(model: Model) -> PyResult<Vec<Violation>> {
        let model = map::model(model).map_err(refused)?;
        Ok(bind::validate_model(model)
            .into_iter()
            .map(map::violation)
            .collect())
    }

    /// Fixture-only: the verdict on a run table for one claim of a model.
    #[pyfunction]
    fn verdict_table(table: RunTable, claim: ModelClaim, tier: Tier) -> PyResult<Verdict> {
        let claim = map::model_claim(claim).map_err(refused)?;
        let v = bind::verdict_table(map::rows(table), claim, map::tier(tier)).map_err(refused)?;
        Ok(Verdict {
            green: v.green,
            reasons: v.reasons,
        })
    }

    /// Fixture-only: the run table `judge` records from these runs.
    #[pyfunction]
    fn table_of_runs(neighbourhood: Neighbourhood, runs: Vec<Run>) -> PyResult<RunTable> {
        let n = map::neighbourhood(neighbourhood).map_err(refused)?;
        bind::table_of_runs(n, map::runs(runs), PY)
            .map(map::rows_dto)
            .map_err(refused)
    }

    // The declaration checks: every rule a declaration must meet, checked
    // when it runs. Each returns the refusals in order, worded for Python
    // (`nmax.claim`); none means accepted.

    #[pyfunction]
    fn check_subject(declaration: SubjectDeclaration) -> Vec<String> {
        bind::check_subject(&map::subject(declaration), PY)
    }

    #[pyfunction]
    fn check_stand_in(declaration: StandInDeclaration) -> Vec<String> {
        bind::check_stand_in(&map::stand_in(declaration), PY)
    }

    #[pyfunction]
    fn check_perturbation(declaration: PerturbationDeclaration) -> Vec<String> {
        bind::check_perturbation(&map::perturbation(declaration), PY)
    }

    #[pyfunction]
    fn check_claim(declaration: ClaimDeclaration) -> Vec<String> {
        bind::check_claim(&map::claim_declaration(declaration), PY)
    }

    #[pyfunction]
    fn check_assumption(declaration: AssumptionDeclaration) -> Vec<String> {
        bind::check_assumption(&map::assumption(declaration), PY)
    }

    #[pyfunction]
    fn check_source(declaration: SourceDeclaration) -> Vec<String> {
        bind::check_source(&map::source_declaration(declaration), PY)
    }

    /// A source claim's fast tier, network-free: the URL rules, then no
    /// source into the own repo of the git repository holding `dir`.
    #[pyfunction]
    fn source_fast(py: Python<'_>, claim: SourceClaim, dir: String) -> SourceJudged {
        crate::source::fast(py, claim, &dir)
    }

    /// A source claim's real tier: every page fetched once per process
    /// (https only, the proxy its variables name), each quote matched, the
    /// block and the verdict. A pending signal whose handler raises ends it
    /// before the next fetch, raising that exception.
    #[pyfunction]
    fn source_real(py: Python<'_>, claim: SourceClaim, dir: String) -> PyResult<SourceJudged> {
        crate::source::real(py, claim, &dir, nmax_fetch::shared(), Ok)
    }

    /// [`source_real`] against a local server, for nmax's own tests only:
    /// in the gate's `local-network` build, never in a consumer's install,
    /// since `raw_base` could stand any host in for GitHub.
    #[cfg(feature = "local-network")]
    #[pyfunction]
    fn source_real_local(
        py: Python<'_>,
        claim: SourceClaim,
        dir: String,
        raw_base: String,
    ) -> PyResult<SourceJudged> {
        use crate::source::local;
        crate::source::real(py, claim, &dir, local::fetcher(), |u| {
            local::relocated(u, &raw_base)
        })
    }

    /// The line naming a run before it starts.
    #[pyfunction]
    fn announce(claim: String, run: RunId) -> String {
        nmax_core::report::announce(&claim, &map::run_id(run))
    }

    /// A red claim's text, the generated test's failure message: the header
    /// (its version field as the failure gives it), the failure, then the
    /// block of runs when the runs happened.
    #[pyfunction]
    #[pyo3(signature = (header, failure, block))]
    fn red_text(header: Header, failure: FailureText, block: Option<String>) -> String {
        bind::red_text(
            &map::header(header),
            &bind::FailureText {
                text: failure.text,
                version_field: map::version_field(failure.version_field),
            },
            block.as_deref(),
        )
    }

    /// An assumption's report, which its generated test shows.
    #[pyfunction]
    fn assumption_report(about: String, statement: String, context: String) -> String {
        nmax_core::assumption::report(&about, &statement, &context)
    }

    /// Strict mode's refusal of a stub registered through `library` at
    /// `site`, outside a stand-in's factory, in Python's words.
    #[pyfunction]
    fn strict_refusal(library: String, site: String) -> String {
        nmax_core::report::strict_refusal(&library, &site, PY)
    }

    /// The assumptions among a listing's test names (those ending
    /// `::nmax_assumption`), every name counted: the caller removes repeats.
    #[pyfunction]
    fn ratchet_count(names: Vec<String>) -> Counted {
        match bind::ratchet_count(&names, PY) {
            bind::Counted::Counted { count } => Counted::Counted { count },
            bind::Counted::Refused { message } => Counted::Refused { message },
        }
    }

    /// The ratchet's verdict on `declared` assumptions against the count file
    /// named `file` holding `text` (None: no file).
    #[pyfunction]
    #[pyo3(signature = (declared, file, text))]
    fn ratchet_judge(declared: Count, file: String, text: Option<String>) -> Ratcheted {
        match bind::ratchet_judge(declared.0, &file, text.as_deref(), PY) {
            bind::Ratcheted::Ok { line } => Ratcheted::Ok { line },
            bind::Ratcheted::Refused { message } => Ratcheted::Refused { message },
        }
    }
}
