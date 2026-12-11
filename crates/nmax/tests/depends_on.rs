//! `scope`, `version` and `depends_on` in what nmax prints (Decision 37,
//! Q69 b; Decision 39): a claim's header under its statement, and a
//! stand-in's dependencies on the run lines of every claim using it. Over
//! hand-built declarations of a toy geocoder.

use std::process::Command;

use nmax::{AssumptionDecl, ClaimDecl, Clauses, Interface, StandInDecl, Tier};
use nmax::{asserting, run_claim};

pub struct Geo(&'static str);

static QUOTA: AssumptionDecl = AssumptionDecl {
    id: "tests::quota",
    about: "geo",
    statement: "quota exhaustion returns OVER_QUERY_LIMIT",
    context: "seen in a log, 2026-12-05",
};

static RETRY: AssumptionDecl = AssumptionDecl {
    id: "tests::retry",
    about: "geo",
    statement: "a 429 carries Retry-After in seconds",
    context: "seen once, 2026-12-05",
};

static CACHE: AssumptionDecl = AssumptionDecl {
    id: "tests::cache",
    about: "geo",
    statement: "the geocoder caches nothing between calls",
    context: "a toy belief",
};

static GEO: Interface<Geo> = Interface {
    about: "geo",
    real: || Ok(Geo("ZERO_RESULTS")),
    unreachable: || Geo(""),
    version_probe: None,
    block_on: None,
};

static FAITHFUL: StandInDecl<Geo> = StandInDecl {
    id: "faithful",
    interface: &GEO,
    make: || Geo("ZERO_RESULTS"),
    depends_on: &[&CACHE],
};

static ALWAYS_OK: StandInDecl<Geo> = StandInDecl {
    id: "always_ok",
    interface: &GEO,
    make: || Geo("OK"),
    depends_on: &[&RETRY, &CACHE],
};

fn zero_results(g: &Geo) {
    let s = g.0;
    asserting(|| assert_eq!(s, "ZERO_RESULTS"));
}

static CLAIM: ClaimDecl<Geo> = ClaimDecl {
    id: "with_faithful",
    interface: &GEO,
    scope: "a toy geocoder in this process: no network",
    version: nmax::DeclaredVersion::Range(">=1.2, <2"),
    depends_on: &[&QUOTA, &RETRY],
    control: None,
    faithful: &[&FAITHFUL],
    clauses: Clauses::Statement {
        fails_if: &[&ALWAYS_OK],
    },
    body: zero_results,
};

/// No faithful stand-in: the real tier runs `ALWAYS_OK` in process too.
static NO_FAITHFUL: ClaimDecl<Geo> = ClaimDecl {
    id: "no_faithful",
    interface: &GEO,
    scope: "a toy geocoder in this process: no network",
    version: nmax::DeclaredVersion::Any,
    depends_on: &[],
    control: None,
    faithful: &[],
    clauses: Clauses::Statement {
        fails_if: &[&ALWAYS_OK],
    },
    body: zero_results,
};

/// What every report must say of a dependency, and must never say.
fn wording(report: &str, a: &AssumptionDecl) {
    let id = a.id.split_once("::").map_or(a.id, |(_, rest)| rest);
    let line = format!("depends on assumption {id}: {}", a.statement);
    assert!(report.contains(&line), "lacks {line:?}:\n{report}");
    for evidence in ["verified by", "proven by"] {
        assert!(
            !report.contains(evidence),
            "says {evidence:?}, an assumption is never evidence:\n{report}"
        );
    }
}

#[test]
fn the_header_puts_scope_version_and_dependencies_under_the_statement() {
    let h = CLAIM.header("an impossible address returns ZERO_RESULTS");
    wording(&h, &QUOTA);
    wording(&h, &RETRY);
    assert_eq!(
        h,
        "an impossible address returns ZERO_RESULTS\n  \
         scope: a toy geocoder in this process: no network\n  \
         version: >=1.2, <2\n  \
         depends on assumption quota: quota exhaustion returns OVER_QUERY_LIMIT\n  \
         depends on assumption retry: a 429 carries Retry-After in seconds"
    );
}

#[test]
fn a_header_with_no_dependency_has_scope_and_version() {
    let h = NO_FAITHFUL.header("K: one\nJ: two");
    assert_eq!(
        h,
        "K: one\nJ: two\n  scope: a toy geocoder in this process: no network\n  version: any"
    );
}

#[cfg(feature = "source")]
#[test]
fn a_source_claims_header_is_the_same() {
    static DEPS: [&AssumptionDecl; 1] = [&QUOTA];
    let d = nmax::SourceDecl {
        id: "tests::docs",
        about: "geo",
        statement: "the docs say so",
        scope: "the vendor's docs, not the service",
        version: "=3",
        depends_on: &DEPS,
        sources: &[],
        dir: ".",
    };
    wording(&d.header(), &QUOTA);
    assert_eq!(
        d.header(),
        "the docs say so\n  \
         scope: the vendor's docs, not the service\n  \
         version: =3\n  \
         depends on assumption quota: quota exhaustion returns OVER_QUERY_LIMIT"
    );
}

/// Runs both claims in both tiers; `a_stand_ins_dependencies_...` reads
/// its stderr.
#[test]
#[ignore = "run by a_stand_ins_dependencies_print_on_the_run_lines_of_every_claim_using_it"]
fn child_runs_with_stand_ins_that_depend_on_assumptions() {
    for c in [&CLAIM, &NO_FAITHFUL] {
        for tier in [Tier::Fast, Tier::Real] {
            assert_eq!(run_claim(c, tier), Ok(()), "{}", c.id);
        }
    }
}

/// The lines under each run of a stand-in with dependencies, in both
/// claims and both tiers. Control: the child passed and printed its blocks;
/// the unreachable stand-in and real runs carry no dependency line.
#[test]
fn a_stand_ins_dependencies_print_on_the_run_lines_of_every_claim_using_it() {
    let out = Command::new(std::env::current_exe().expect("the test binary's path"))
        .args([
            "--exact",
            "child_runs_with_stand_ins_that_depend_on_assumptions",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .output()
        .expect("the child ran");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "the child passed:\n{stderr}");
    for a in [&RETRY, &CACHE] {
        wording(&stderr, a);
    }
    let cache = "depends on assumption cache: the geocoder caches nothing between calls";
    let retry = "depends on assumption retry: a 429 carries Retry-After in seconds";
    let cases: [(&str, &str, &[&str]); 7] = [
        (
            "with_faithful",
            "faithful stand-in faithful: a pass",
            &[cache],
        ),
        (
            "with_faithful",
            "wrong-world stand-in always_ok: ",
            &[retry, cache],
        ),
        ("with_faithful", "unreachable stand-in of geo: ", &[]),
        ("with_faithful", "the real system: a pass", &[]),
        (
            "no_faithful",
            "wrong-world stand-in always_ok: ",
            &[retry, cache],
        ),
        ("no_faithful", "the real system: a pass", &[]),
        (
            "no_faithful",
            "wrong-world stand-in always_ok in the claim's process: ",
            &[retry, cache],
        ),
    ];
    for (claim, run, want) in cases {
        assert_eq!(
            dependencies(&stderr, claim, run),
            want,
            "{claim}, {run}:\n{stderr}"
        );
    }
}

/// The dependency lines right under the first line starting with `run` in a
/// block of `claim`'s runs that has one; panics if no block has it.
fn dependencies<'a>(stderr: &'a str, claim: &str, run: &str) -> Vec<&'a str> {
    let header = format!("nmax: {claim}: runs");
    let lines: Vec<&'a str> = stderr.lines().collect();
    for (i, _) in lines.iter().enumerate().filter(|(_, l)| **l == header) {
        let block: Vec<&'a str> = lines[i + 1..]
            .iter()
            .copied()
            .take_while(|l| l.starts_with("  "))
            .collect();
        if let Some(at) = block
            .iter()
            .position(|l| l.starts_with(&format!("  {run}")))
        {
            return block[at + 1..]
                .iter()
                .copied()
                .take_while(|l| l.starts_with("    depends on assumption "))
                .map(str::trim_start)
                .collect();
        }
    }
    panic!("no block of {claim} has a run {run:?}:\n{stderr}")
}
