//! The Node binding (`@techycorp/nmax`'s native addon): the core's calls
//! over plain data, worded with TypeScript's vocabulary. Rust never holds a
//! JS function (writer's call 6). napi's DTOs are mapped field for field to
//! `nmax_core::bind`, the layer every binding shares (`map`).

mod dto;
mod map;

use napi::Result;
use napi_derive::napi;
use nmax_core::Vocabulary;
use nmax_core::bind;

pub use dto::*;

const TS: &Vocabulary = &Vocabulary::TS;

/// A refusal of the binding's input, thrown in JS as an `Error` with
/// exactly this message.
fn refused(message: String) -> napi::Error {
    napi::Error::from_reason(message)
}

/// The npm package's version and the source commit this addon was built
/// from (writer's call 15).
#[napi(object)]
pub struct Version {
    pub version: String,
    pub commit: String,
}

#[napi]
pub fn version() -> Version {
    Version {
        version: env!("NMAX_BUILD_VERSION").to_owned(),
        commit: env!("NMAX_BUILD_COMMIT").to_owned(),
    }
}

/// The violations about the neighbourhood's claim (the control's own are
/// judged by the control's test), with their failure text.
#[napi]
pub fn validate(neighbourhood: Neighbourhood) -> Result<Validated> {
    let n = map::neighbourhood(neighbourhood).map_err(refused)?;
    let v = bind::validate(n).map_err(refused)?;
    Ok(Validated {
        violations: v.violations.into_iter().map(map::violation).collect(),
        failure: v.failure,
    })
}

/// The claim's runs in `tier`, in running order, with their names.
#[napi]
pub fn plan(claim: Claim, tier: Tier) -> Result<Vec<PlannedRun>> {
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
#[napi]
pub fn judge(neighbourhood: Neighbourhood, tier: Tier, runs: Vec<Run>) -> Result<Judged> {
    let n = map::neighbourhood(neighbourhood).map_err(refused)?;
    bind::judge(n, map::tier(tier), map::runs(runs), TS)
        .map(map::judged)
        .map_err(refused)
}

/// Whether the real tier runs `run`, given the runs `done` before it.
/// The core's only skip is the real run after a control that didn't pass;
/// a cause the binding can't name as a no-row kind is refused, never
/// passed on as another.
#[napi]
pub fn real_skip(neighbourhood: Neighbourhood, run: RunId, done: Vec<Run>) -> Result<Scheduled> {
    let n = map::neighbourhood(neighbourhood).map_err(refused)?;
    Ok(
        match bind::real_skip(n, &map::run_id(run), map::runs(done), TS).map_err(refused)? {
            bind::Scheduled::Run => Scheduled::Run,
            bind::Scheduled::Skip { reason } => Scheduled::Skip {
                reason: map::no_row_dto(reason),
            },
        },
    )
}

/// Judges the neighbourhood's claim on its real-tier runs, after what
/// came of the real value (the core's `real_tier`, as Rust's runner): a
/// failed `real()` gives every planned run its cause or a skip, and no run
/// may be given; a dispose that threw spoils only the runs that used the
/// real value. Then the version check (Decision 43) on what `version`'s
/// probe came to, joined with the verdict: a probe that ran when `real()`
/// failed, or one that didn't run when it made a value, is refused.
#[napi]
pub fn judge_real(
    neighbourhood: Neighbourhood,
    real: RealValue,
    runs: Vec<Run>,
    version: VersionInput,
) -> Result<Judged> {
    let n = map::neighbourhood(neighbourhood).map_err(refused)?;
    bind::judge_real(
        n,
        map::real_value(real),
        map::runs(runs),
        map::version_input(version),
        TS,
    )
    .map(map::judged)
    .map_err(refused)
}

/// Fixture-only: the unfiltered `validate` of a whole model.
#[napi]
pub fn validate_model(model: Model) -> Result<Vec<Violation>> {
    let model = map::model(model).map_err(refused)?;
    Ok(bind::validate_model(model)
        .into_iter()
        .map(map::violation)
        .collect())
}

/// Fixture-only: the verdict on a run table for one claim of a model.
#[napi]
pub fn verdict_table(table: RunTable, claim: ModelClaim, tier: Tier) -> Result<Verdict> {
    let claim = map::model_claim(claim).map_err(refused)?;
    let v = bind::verdict_table(map::rows(table), claim, map::tier(tier)).map_err(refused)?;
    Ok(Verdict {
        green: v.green,
        reasons: v.reasons,
    })
}

/// Fixture-only: the run table `judge` records from these runs.
#[napi]
pub fn table_of_runs(neighbourhood: Neighbourhood, runs: Vec<Run>) -> Result<RunTable> {
    let n = map::neighbourhood(neighbourhood).map_err(refused)?;
    bind::table_of_runs(n, map::runs(runs), TS)
        .map(map::rows_dto)
        .map_err(refused)
}

// The declaration checks (writer's call 5): every rule a declaration must
// meet, checked when it runs, since types are erased. Each returns the
// refusals in order, each with the Rust macro's message worded for
// TypeScript (`nmax.claim` for `nmax::claim`); none means accepted.

#[napi]
pub fn check_subject(declaration: SubjectDeclaration) -> Vec<String> {
    bind::check_subject(&map::subject(declaration), TS)
}

#[napi]
pub fn check_stand_in(declaration: StandInDeclaration) -> Vec<String> {
    bind::check_stand_in(&map::stand_in(declaration), TS)
}

#[napi]
pub fn check_perturbation(declaration: PerturbationDeclaration) -> Vec<String> {
    bind::check_perturbation(&map::perturbation(declaration), TS)
}

#[napi]
pub fn check_claim(declaration: ClaimDeclaration) -> Vec<String> {
    bind::check_claim(&map::claim_declaration(declaration), TS)
}

#[napi]
pub fn check_assumption(declaration: AssumptionDeclaration) -> Vec<String> {
    bind::check_assumption(&map::assumption(declaration), TS)
}

// The report's texts the runner needs around `validate` and `judge`
// (writer's call 10).

/// The line naming a run before it starts.
#[napi]
pub fn announce(claim: String, run: RunId) -> String {
    nmax_core::report::announce(&claim, &map::run_id(run))
}

/// A red claim's text, the generated test's failure message: the header
/// (its version field as the failure gives it), the failure (`validate`'s
/// or `judge`'s), then the block of runs when the runs happened.
#[napi]
pub fn red_text(header: Header, failure: FailureText, block: Option<String>) -> String {
    bind::red_text(
        &map::header(header),
        &bind::FailureText {
            text: failure.text,
            version_field: map::version_field(failure.version_field),
        },
        block.as_deref(),
    )
}

// Assumptions and the ratchet (T6).

/// An assumption's report, which its generated test shows.
#[napi]
pub fn assumption_report(about: String, statement: String, context: String) -> String {
    nmax_core::assumption::report(&about, &statement, &context)
}

/// The assumptions among a listing's test names (those ending ` >
/// nmax_assumption`), every name counted: the caller removes repeats.
#[napi]
pub fn ratchet_count(names: Vec<String>) -> Counted {
    match bind::ratchet_count(&names, TS) {
        bind::Counted::Counted { count } => Counted::Counted {
            count: saturate(count),
        },
        bind::Counted::Refused { message } => Counted::Refused { message },
    }
}

/// The ratchet's verdict on `declared` assumptions against the count file
/// named `file` holding `text` (absent: no file).
#[napi]
pub fn ratchet_judge(declared: u32, file: String, text: Option<String>) -> Ratcheted {
    match bind::ratchet_judge(declared as usize, &file, text.as_deref(), TS) {
        bind::Ratcheted::Ok { line } => Ratcheted::Ok { line },
        bind::Ratcheted::Refused { message } => Ratcheted::Refused { message },
    }
}

/// A count as a JS number: no listing holds more than `u32::MAX` tests.
fn saturate(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

// Source claims (T7): the declaration's check, then each tier through
// `nmax-source`, as the Rust wrapper runs them; only the real tier's fetch
// is async, on libuv's pool (writer's call 6).

#[napi]
pub fn check_source(declaration: SourceDeclaration) -> Vec<String> {
    bind::check_source(&map::source_declaration(declaration), TS)
}

/// A source claim's (url, quote) pairs.
fn pairs(sources: &[Source]) -> Vec<(&str, &str)> {
    sources
        .iter()
        .map(|s| (s.url.as_str(), s.quote.as_str()))
        .collect()
}

/// A tier's result: green, or the header followed by the failure.
fn source_judged(
    header: &str,
    block: Option<String>,
    verdict: std::result::Result<(), nmax_core::report::Failure>,
) -> SourceJudged {
    SourceJudged {
        green: verdict.is_ok(),
        failure: verdict
            .err()
            .map(|f| nmax_core::report::red_text(header, &f)),
        block,
    }
}

/// A source claim's fast tier, network-free: the URL rules, then no
/// source into the own repo of the git repository holding `dir`.
#[napi]
pub fn source_fast(claim: SourceClaim, dir: String) -> SourceJudged {
    let header = bind::header(&map::header(claim.header));
    let verdict = nmax_source::fast(
        &pairs(&claim.sources),
        std::path::Path::new(&dir),
        nmax_source::git::system_git,
    );
    source_judged(&header, None, verdict)
}

/// A source claim's real tier, its inputs owned for libuv's thread.
pub struct SourceReal {
    id: String,
    about: String,
    header: String,
    sources: Vec<Source>,
    dir: String,
    /// `Some` only under the `local-network` feature (nmax's own tests).
    raw_base: Option<String>,
}

impl SourceReal {
    fn new(claim: SourceClaim, dir: String, raw_base: Option<String>) -> Self {
        Self {
            id: claim.id,
            about: claim.about,
            header: bind::header(&map::header(claim.header)),
            sources: claim.sources,
            dir,
            raw_base,
        }
    }

    fn run(&self) -> std::result::Result<SourceJudged, String> {
        let pairs = pairs(&self.sources);
        let claim = nmax_source::Claim {
            id: &self.id,
            about: &self.about,
            header: &self.header,
            sources: &pairs,
            dir: std::path::Path::new(&self.dir),
        };
        let git = nmax_source::git::system_git;
        let ran = match &self.raw_base {
            None => nmax_source::real(&claim, nmax_fetch::shared(), git),
            Some(raw_base) => local::real(&claim, raw_base, git)?,
        };
        Ok(source_judged(&self.header, ran.block, ran.verdict))
    }
}

impl napi::Task for SourceReal {
    type Output = SourceJudged;
    type JsValue = SourceJudged;

    fn compute(&mut self) -> Result<SourceJudged> {
        self.run().map_err(refused)
    }

    fn resolve(&mut self, _: napi::Env, output: SourceJudged) -> Result<SourceJudged> {
        Ok(output)
    }
}

/// A source claim's real tier: every page fetched once per process (https
/// only, the proxy its variables name), each quote matched, the block and
/// the verdict; resolved off the JS thread.
#[napi(ts_return_type = "Promise<SourceJudged>")]
pub fn source_real(
    claim: SourceClaim,
    dir: String,
) -> napi::bindgen_prelude::AsyncTask<SourceReal> {
    napi::bindgen_prelude::AsyncTask::new(SourceReal::new(claim, dir, None))
}

/// [`source_real`] against a local server, for nmax's own tests only: built
/// into the test addon (`ts/native/nmax-test.darwin-arm64.node`), never into
/// the shipped one, since `raw_base` could stand any host in for GitHub.
#[cfg(feature = "local-network")]
#[napi(ts_return_type = "Promise<SourceJudged>")]
pub fn source_real_local(
    claim: SourceClaim,
    dir: String,
    raw_base: String,
) -> napi::bindgen_prelude::AsyncTask<SourceReal> {
    napi::bindgen_prelude::AsyncTask::new(SourceReal::new(claim, dir, Some(raw_base)))
}

/// The local network: `http` allowed, no proxy, its own fetcher per
/// process, and each GitHub source's raw file fetched from `raw_base`
/// followed by its raw path (`/<owner>/<repo>/<sha>/<path>`), as the Rust
/// suite's `github_at` builds by hand.
#[cfg(feature = "local-network")]
mod local {
    use std::sync::OnceLock;

    use nmax_core::quote::{Schemes, SourceUrl, Url};
    use nmax_fetch::{Config, Fetcher};
    use nmax_source::git::GitCommand;
    use nmax_source::{Claim, Ran};

    fn fetcher() -> &'static Fetcher {
        static LOCAL: OnceLock<Fetcher> = OnceLock::new();
        LOCAL.get_or_init(|| {
            Fetcher::new(Config {
                proxy_from_env: false,
                schemes: Schemes::AllowHttp,
                ..Config::production()
            })
        })
    }

    fn relocated(mut url: SourceUrl, raw_base: &str) -> Result<SourceUrl, String> {
        if url.github.is_some() {
            let moved = format!("{}{}", raw_base.trim_end_matches('/'), url.fetch.path);
            url.fetch =
                Url::parse(&moved).map_err(|e| format!("nmax: rawBase {raw_base:?}: {e}"))?;
        }
        Ok(url)
    }

    pub fn real(claim: &Claim<'_>, raw_base: &str, git: GitCommand) -> Result<Ran, String> {
        Ok(
            match nmax_source::own_check(claim.sources, claim.dir, Schemes::AllowHttp, git) {
                Ok((urls, own)) => {
                    let urls = urls
                        .into_iter()
                        .map(|u| relocated(u, raw_base))
                        .collect::<Result<Vec<_>, String>>()?;
                    nmax_source::fetch_and_judge(claim, &urls, &own, fetcher())
                }
                Err(f) => Ran {
                    block: None,
                    verdict: Err(f),
                },
            },
        )
    }
}

/// Without the `local-network` feature no `raw_base` is ever given.
#[cfg(not(feature = "local-network"))]
mod local {
    use nmax_source::git::GitCommand;
    use nmax_source::{Claim, Ran};

    pub fn real(_: &Claim<'_>, _: &str, _: GitCommand) -> Result<Ran, String> {
        Err("nmax: internal: a local network in an addon built without it".to_owned())
    }
}
