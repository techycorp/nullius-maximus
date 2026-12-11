//! The Ruby binding (`techycorp-nmax`'s native extension), loaded by
//! `lib/nmax.rb` as `Nmax::Native`: the core's calls over plain data,
//! worded with Ruby's vocabulary (`Vocabulary::RUBY`). `read` reads Ruby
//! values into `nmax_core::bind`'s types and `write` gives its results
//! back; everything else (the checks, the conversion to the core's model,
//! the calls) is the core's. Rust never calls back into Ruby, and every
//! call holds the GVL but `source_real` (writer's call 9). A refusal, the
//! core's or `read`'s, raises `Nmax::Error` with exactly its message.
//!
//! Built with the `local-network` feature, it is the test bundle instead
//! (`nmax_test.bundle`, built by `scripts/build-test-ext.rb`, never
//! shipped): its init defines only `NmaxTest::Native.source_real_local`
//! and `NmaxTest::Error`, so the shipped calls are unused there.
#![cfg_attr(
    feature = "local-network",
    allow(
        dead_code,
        reason = "the test bundle's init defines only source_real_local"
    )
)]

mod gvl;
mod read;
mod source;
mod write;

use magnus::value::Lazy;
use magnus::{Error, ExceptionClass, Ruby, Value, function, prelude::*};
use nmax_core::Vocabulary;
use nmax_core::bind;

use read::{Count, arg};

const RB: &Vocabulary = &Vocabulary::RUBY;

type Written = Result<Value, Error>;

/// The module whose `Error` the init defines: the test bundle's is
/// `NmaxTest`.
const ERROR_MODULE: &str = if cfg!(feature = "local-network") {
    "NmaxTest"
} else {
    "Nmax"
};

/// `Nmax::Error` (`NmaxTest::Error` in the test bundle), which the init
/// defines.
static NMAX_ERROR: Lazy<ExceptionClass> = Lazy::new(|ruby| {
    ruby.define_module(ERROR_MODULE)
        .and_then(|m| m.const_get("Error"))
        .expect("the init defines the Error class")
});

/// A refusal of the binding's input, raised as `Nmax::Error` with exactly
/// this message.
fn refused(ruby: &Ruby, message: String) -> Error {
    Error::new(ruby.get_inner(&NMAX_ERROR), message)
}

/// The gem version and the source commit this extension was built from.
fn version(ruby: &Ruby) -> Written {
    write::version(ruby, env!("NMAX_BUILD_VERSION"), env!("NMAX_BUILD_COMMIT"))
}

/// The violations about the neighbourhood's claim (the control's own are
/// judged by the control's test), with their failure text.
fn validate(ruby: &Ruby, neighbourhood: Value) -> Written {
    let n = arg("validate", "neighbourhood", neighbourhood).map_err(|m| refused(ruby, m))?;
    let v = bind::validate(n).map_err(|m| refused(ruby, m))?;
    write::validated(ruby, v)
}

/// The claim's runs in `tier`, in running order, with their names.
fn plan(ruby: &Ruby, claim: Value, tier: Value) -> Written {
    let claim = arg("plan", "claim", claim).map_err(|m| refused(ruby, m))?;
    let tier = arg("plan", "tier", tier).map_err(|m| refused(ruby, m))?;
    write::planned(ruby, bind::plan(claim, tier))
}

/// Judges the neighbourhood's claim on its runs in `tier`.
fn judge(ruby: &Ruby, neighbourhood: Value, tier: Value, runs: Value) -> Written {
    let n = arg("judge", "neighbourhood", neighbourhood).map_err(|m| refused(ruby, m))?;
    let tier = arg("judge", "tier", tier).map_err(|m| refused(ruby, m))?;
    let runs = arg("judge", "runs", runs).map_err(|m| refused(ruby, m))?;
    let j = bind::judge(n, tier, runs, RB).map_err(|m| refused(ruby, m))?;
    write::judged(ruby, j)
}

/// Whether the real tier runs `run`, given the runs `done` before it.
fn real_skip(ruby: &Ruby, neighbourhood: Value, run: Value, done: Value) -> Written {
    let n = arg("real_skip", "neighbourhood", neighbourhood).map_err(|m| refused(ruby, m))?;
    let run = arg("real_skip", "run", run).map_err(|m| refused(ruby, m))?;
    let done = arg("real_skip", "done", done).map_err(|m| refused(ruby, m))?;
    let s = bind::real_skip(n, &run, done, RB).map_err(|m| refused(ruby, m))?;
    write::scheduled(ruby, s)
}

/// Judges the neighbourhood's claim on its real-tier runs, after what came
/// of the real value, then the version check (Decision 43) on what the
/// probe came to, joined with the verdict.
fn judge_real(
    ruby: &Ruby,
    neighbourhood: Value,
    real: Value,
    runs: Value,
    version: Value,
) -> Written {
    let n = arg("judge_real", "neighbourhood", neighbourhood).map_err(|m| refused(ruby, m))?;
    let real = arg("judge_real", "real", real).map_err(|m| refused(ruby, m))?;
    let runs = arg("judge_real", "runs", runs).map_err(|m| refused(ruby, m))?;
    let version = arg("judge_real", "version", version).map_err(|m| refused(ruby, m))?;
    let j = bind::judge_real(n, real, runs, version, RB).map_err(|m| refused(ruby, m))?;
    write::judged(ruby, j)
}

/// Fixture-only: the unfiltered `validate` of a whole model.
fn validate_model(ruby: &Ruby, model: Value) -> Written {
    let model = arg("validate_model", "model", model).map_err(|m| refused(ruby, m))?;
    write::violations(ruby, bind::validate_model(model))
}

/// Fixture-only: the verdict on a run table for one claim of a model.
fn verdict_table(ruby: &Ruby, table: Value, claim: Value, tier: Value) -> Written {
    let table = arg("verdict_table", "table", table).map_err(|m| refused(ruby, m))?;
    let claim = arg("verdict_table", "claim", claim).map_err(|m| refused(ruby, m))?;
    let tier = arg("verdict_table", "tier", tier).map_err(|m| refused(ruby, m))?;
    let v = bind::verdict_table(table, claim, tier).map_err(|m| refused(ruby, m))?;
    write::verdict(ruby, v)
}

/// Fixture-only: the run table `judge` records from these runs.
fn table_of_runs(ruby: &Ruby, neighbourhood: Value, runs: Value) -> Written {
    let n = arg("table_of_runs", "neighbourhood", neighbourhood).map_err(|m| refused(ruby, m))?;
    let runs = arg("table_of_runs", "runs", runs).map_err(|m| refused(ruby, m))?;
    let t = bind::table_of_runs(n, runs, RB).map_err(|m| refused(ruby, m))?;
    write::run_rows(ruby, t)
}

// The declaration checks: every rule a declaration must meet. Each returns
// the refusals in order, worded for Ruby (`Nmax.claim`); none means
// accepted.

fn check_subject(ruby: &Ruby, declaration: Value) -> Written {
    let d = arg("check_subject", "declaration", declaration).map_err(|m| refused(ruby, m))?;
    write::refusals(ruby, bind::check_subject(&d, RB))
}

fn check_stand_in(ruby: &Ruby, declaration: Value) -> Written {
    let d = arg("check_stand_in", "declaration", declaration).map_err(|m| refused(ruby, m))?;
    write::refusals(ruby, bind::check_stand_in(&d, RB))
}

fn check_perturbation(ruby: &Ruby, declaration: Value) -> Written {
    let d = arg("check_perturbation", "declaration", declaration).map_err(|m| refused(ruby, m))?;
    write::refusals(ruby, bind::check_perturbation(&d, RB))
}

fn check_claim(ruby: &Ruby, declaration: Value) -> Written {
    let d = arg("check_claim", "declaration", declaration).map_err(|m| refused(ruby, m))?;
    write::refusals(ruby, bind::check_claim(&d, RB))
}

fn check_assumption(ruby: &Ruby, declaration: Value) -> Written {
    let d = arg("check_assumption", "declaration", declaration).map_err(|m| refused(ruby, m))?;
    write::refusals(ruby, bind::check_assumption(&d, RB))
}

fn check_source(ruby: &Ruby, declaration: Value) -> Written {
    let d = arg("check_source", "declaration", declaration).map_err(|m| refused(ruby, m))?;
    write::refusals(ruby, bind::check_source(&d, RB))
}

/// The line naming a run before it starts.
fn announce(ruby: &Ruby, claim: Value, run: Value) -> Written {
    let claim: String = arg("announce", "claim", claim).map_err(|m| refused(ruby, m))?;
    let run = arg("announce", "run", run).map_err(|m| refused(ruby, m))?;
    Ok(ruby
        .str_new(&nmax_core::report::announce(&claim, &run))
        .as_value())
}

/// A red claim's text, the generated test's failure message: the header
/// (its version field as the failure gives it), the failure, then the
/// block of runs when the runs happened.
fn red_text(ruby: &Ruby, header: Value, failure: Value, block: Value) -> Written {
    let header = arg("red_text", "header", header).map_err(|m| refused(ruby, m))?;
    let failure = arg("red_text", "failure", failure).map_err(|m| refused(ruby, m))?;
    let block: Option<String> = arg("red_text", "block", block).map_err(|m| refused(ruby, m))?;
    Ok(ruby
        .str_new(&bind::red_text(&header, &failure, block.as_deref()))
        .as_value())
}

/// An assumption's report, which its generated example shows.
fn assumption_report(ruby: &Ruby, about: Value, statement: Value, context: Value) -> Written {
    let about: String = arg("assumption_report", "about", about).map_err(|m| refused(ruby, m))?;
    let statement: String =
        arg("assumption_report", "statement", statement).map_err(|m| refused(ruby, m))?;
    let context: String =
        arg("assumption_report", "context", context).map_err(|m| refused(ruby, m))?;
    Ok(ruby
        .str_new(&nmax_core::assumption::report(&about, &statement, &context))
        .as_value())
}

/// The assumptions among a listing's example names (those ending
/// ` nmax_assumption`), every name counted: the caller removes repeats.
fn ratchet_count(ruby: &Ruby, names: Value) -> Written {
    let names: Vec<String> = arg("ratchet_count", "names", names).map_err(|m| refused(ruby, m))?;
    write::counted(ruby, bind::ratchet_count(&names, RB))
}

/// The ratchet's verdict on `declared` assumptions against the count file
/// named `file` holding `text` (nil: no file).
fn ratchet_judge(ruby: &Ruby, declared: Value, file: Value, text: Value) -> Written {
    let declared: Count =
        arg("ratchet_judge", "declared", declared).map_err(|m| refused(ruby, m))?;
    let file: String = arg("ratchet_judge", "file", file).map_err(|m| refused(ruby, m))?;
    let text: Option<String> = arg("ratchet_judge", "text", text).map_err(|m| refused(ruby, m))?;
    write::ratcheted(
        ruby,
        bind::ratchet_judge(declared.0, &file, text.as_deref(), RB),
    )
}

/// A source claim's fast tier, network-free: the URL rules, then no
/// source into the own repo of the git repository holding `dir`.
fn source_fast(ruby: &Ruby, claim: Value, dir: Value) -> Written {
    let claim: read::SourceClaim =
        arg("source_fast", "claim", claim).map_err(|m| refused(ruby, m))?;
    let dir: String = arg("source_fast", "dir", dir).map_err(|m| refused(ruby, m))?;
    let header = bind::header(&claim.header);
    let verdict = nmax_source::fast(
        &claim.pairs(),
        std::path::Path::new(&dir),
        nmax_source::git::system_git,
    );
    write::source_judged(ruby, &header, None, verdict)
}

/// A source claim's real tier, with the GVL released: every page fetched
/// once per process (https only, the proxy its variables name), each quote
/// matched, the block and the verdict. A raising interrupt ends it between
/// fetches; git's run stands across interrupts (`source`).
fn source_real(ruby: &Ruby, claim: Value, dir: Value) -> Written {
    let claim: read::SourceClaim =
        arg("source_real", "claim", claim).map_err(|m| refused(ruby, m))?;
    let dir: String = arg("source_real", "dir", dir).map_err(|m| refused(ruby, m))?;
    let (header, ran) = source::real(ruby, &claim, &dir, nmax_fetch::shared(), Ok)?;
    write::source_judged(ruby, &header, ran.block, ran.verdict)
}

/// [`source_real`] against a local server, for nmax's own tests only: in
/// the test bundle, never the shipped one, since `raw_base` could stand any
/// host in for GitHub.
#[cfg(feature = "local-network")]
fn source_real_local(ruby: &Ruby, claim: Value, dir: Value, raw_base: Value) -> Written {
    let claim: read::SourceClaim =
        arg("source_real_local", "claim", claim).map_err(|m| refused(ruby, m))?;
    let dir: String = arg("source_real_local", "dir", dir).map_err(|m| refused(ruby, m))?;
    let raw_base: String =
        arg("source_real_local", "raw_base", raw_base).map_err(|m| refused(ruby, m))?;
    let (header, ran) = source::real(ruby, &claim, &dir, local::fetcher(), |u| {
        local::relocated(u, &raw_base)
    })?;
    write::source_judged(ruby, &header, ran.block, ran.verdict)
}

/// The local network (nmax-node's `local`): `http` allowed, no proxy, its
/// own fetcher per process, and each GitHub source's raw file fetched from
/// `raw_base` followed by its raw path (`/<owner>/<repo>/<sha>/<path>`).
#[cfg(feature = "local-network")]
mod local {
    use std::sync::OnceLock;

    use nmax_core::quote::{Schemes, SourceUrl, Url};
    use nmax_fetch::{Config, Fetcher};

    pub fn fetcher() -> &'static Fetcher {
        static LOCAL: OnceLock<Fetcher> = OnceLock::new();
        LOCAL.get_or_init(|| {
            Fetcher::new(Config {
                proxy_from_env: false,
                schemes: Schemes::AllowHttp,
                ..Config::production()
            })
        })
    }

    pub fn relocated(mut url: SourceUrl, raw_base: &str) -> Result<SourceUrl, String> {
        if url.github.is_some() {
            let moved = format!("{}{}", raw_base.trim_end_matches('/'), url.fetch.path);
            url.fetch =
                Url::parse(&moved).map_err(|e| format!("nmax: raw_base {raw_base:?}: {e}"))?;
        }
        Ok(url)
    }
}

/// Strict mode's refusal of a `library` stub registered at `site`, with
/// the way out in Ruby's declarations.
fn strict_refusal(ruby: &Ruby, library: Value, site: Value) -> Written {
    let library: String =
        arg("strict_refusal", "library", library).map_err(|m| refused(ruby, m))?;
    let site: String = arg("strict_refusal", "site", site).map_err(|m| refused(ruby, m))?;
    Ok(ruby
        .str_new(&nmax_core::report::strict_refusal(&library, &site, RB))
        .as_value())
}

#[cfg(not(feature = "local-network"))]
#[magnus::init]
fn init(ruby: &Ruby) -> Result<(), Error> {
    let nmax = ruby.define_module("Nmax")?;
    nmax.define_error("Error", ruby.exception_standard_error())?;
    let native = nmax.define_module("Native")?;
    native.define_module_function("version", function!(version, 0))?;
    native.define_module_function("validate", function!(validate, 1))?;
    native.define_module_function("plan", function!(plan, 2))?;
    native.define_module_function("judge", function!(judge, 3))?;
    native.define_module_function("real_skip", function!(real_skip, 3))?;
    native.define_module_function("judge_real", function!(judge_real, 4))?;
    native.define_module_function("validate_model", function!(validate_model, 1))?;
    native.define_module_function("verdict_table", function!(verdict_table, 3))?;
    native.define_module_function("table_of_runs", function!(table_of_runs, 2))?;
    native.define_module_function("check_subject", function!(check_subject, 1))?;
    native.define_module_function("check_stand_in", function!(check_stand_in, 1))?;
    native.define_module_function("check_perturbation", function!(check_perturbation, 1))?;
    native.define_module_function("check_claim", function!(check_claim, 1))?;
    native.define_module_function("check_assumption", function!(check_assumption, 1))?;
    native.define_module_function("check_source", function!(check_source, 1))?;
    native.define_module_function("announce", function!(announce, 2))?;
    native.define_module_function("red_text", function!(red_text, 3))?;
    native.define_module_function("assumption_report", function!(assumption_report, 3))?;
    native.define_module_function("ratchet_count", function!(ratchet_count, 1))?;
    native.define_module_function("ratchet_judge", function!(ratchet_judge, 3))?;
    native.define_module_function("strict_refusal", function!(strict_refusal, 2))?;
    native.define_module_function("source_fast", function!(source_fast, 2))?;
    native.define_module_function("source_real", function!(source_real, 2))?;
    Ok(())
}

/// The test bundle's init (`Init_nmax_test`).
#[cfg(feature = "local-network")]
#[magnus::init(name = "nmax_test")]
fn init_test(ruby: &Ruby) -> Result<(), Error> {
    let test = ruby.define_module("NmaxTest")?;
    test.define_error("Error", ruby.exception_standard_error())?;
    let native = test.define_module("Native")?;
    native.define_module_function("source_real_local", function!(source_real_local, 3))?;
    Ok(())
}
