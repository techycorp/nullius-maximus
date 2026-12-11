//! The report's texts by kind, each exact as the Rust wrapper printed it
//! before T1c; each text that uses a vocabulary field, also under
//! TypeScript's.

use super::*;
use crate::events::{AssertFailure, Event};
use crate::model::Evidence;
use crate::run::Outcome::{AssertFail, Error, Pass};

const R: &Vocabulary = &Vocabulary::RUST;
const TS: &Vocabulary = &Vocabulary::TS;

type S = &'static str;

fn k(s: &str) -> ClauseId {
    ClauseId::from(s)
}

fn passed(clause: &str, site: S) -> Event<S> {
    Event {
        clause: k(clause),
        site: Some(site),
        failure: None,
    }
}

fn failed(clause: &str, site: S, cause: &str, at: Option<&str>) -> Event<S> {
    Event {
        clause: k(clause),
        site: Some(site),
        failure: Some(AssertFailure {
            cause: cause.to_owned(),
            at: at.map(str::to_owned),
        }),
    }
}

/// A run of a claim with `clauses` (named unless it is the implicit one):
/// `events` folded, then each of `errors`.
fn ran(clauses: &[&str], events: Vec<Event<S>>, errors: &[&str]) -> Ran<S> {
    let mut run = crate::events::fold(events);
    for e in errors {
        run.error((*e).to_owned());
    }
    Ran {
        clauses: clauses.iter().map(|c| k(c)).collect(),
        named: clauses != ["statement"],
        run,
    }
}

fn implicit(events: Vec<Event<S>>, errors: &[&str]) -> Ran<S> {
    ran(&["statement"], events, errors)
}

fn dep(id: &str, statement: &str) -> Dependency {
    Dependency {
        id: id.to_owned(),
        statement: statement.to_owned(),
    }
}

fn done(run: RunId, result: Result<Ran<S>, &str>, at: Option<&str>) -> Done<S> {
    Done {
        run,
        result: result.map_err(str::to_owned),
        at: at.map(str::to_owned),
        backtrace: None,
    }
}

fn faithful(g: &str) -> RunId {
    RunId::Faithful(g.into())
}

fn wrong(g: &str) -> RunId {
    RunId::WrongWorld(g.into())
}

// The vocabulary.

#[test]
fn rusts_vocabulary_is_the_default_and_names_rusts_calls() {
    assert_eq!(Vocabulary::default(), *R);
    assert_eq!(
        (R.clause, R.asserting, R.ended, R.value_end),
        ("nmax::clause", "nmax::asserting", "panicked", "drop")
    );
}

#[test]
fn typescripts_vocabulary_names_its_calls() {
    assert_eq!(
        (
            TS.claim,
            TS.source,
            TS.clause,
            TS.asserting,
            TS.ended,
            TS.value_end
        ),
        (
            "nmax.claim",
            "nmax.source",
            "t.clause",
            "t.asserting",
            "threw",
            "dispose"
        )
    );
}

/// Ruby's words in every report and ratchet text that uses a vocabulary
/// field: a run or a factory that raised, the value's `close`, the run
/// handle's calls, rspec's listing and its example names
/// (the archive's ruby-wrapper plan, writer's calls 1-5).
#[test]
fn rubys_vocabulary_names_raised_close_and_rspec() {
    use crate::ratchet::{Problem, count};
    let rb = &Vocabulary::RUBY;
    let names = [
        "stateless nmax_assumption",
        "known_address nmax_fast",
        "stable nmax_assumption",
        "a claim named x::nmax_assumption",
    ];
    let got = vec![
        rb.name(crate::declare::Decl::Claim).to_owned(),
        rb.name(crate::declare::Decl::Source).to_owned(),
        Errored::Ended("boom").cause(rb),
        Errored::UnnamedAsserting.cause(rb),
        Errored::OtherClaimsClause {
            clause: "A",
            of: "other",
            run_of: "mine",
        }
        .cause(rb),
        Errored::NestedClause { clause: "B" }.cause(rb),
        NoRow::FactoryEnded("boom").cause(rb),
        NoRow::Ended {
            earlier: Some("factory failed: e"),
            message: "boom",
        }
        .cause(rb),
        NoRow::Ended {
            earlier: None,
            message: "boom",
        }
        .cause(rb),
        earlier_cause(&Ok(implicit(vec![], &[])), rb).unwrap_or_default(),
        Problem::NoTests.message(rb),
        format!("{:?}", count(&names, rb)),
    ];
    assert_eq!(
        got,
        vec![
            "Nmax.claim",
            "Nmax.source",
            "raised: boom",
            "an unnamed t.asserting in a claim with clauses: name its clause with t.clause",
            "t.clause(A) of claim other ran in a run of claim mine",
            "t.clause(B) inside another t.clause: each assertion is one clause's",
            "factory raised: boom",
            "factory failed: e; then close raised: boom",
            "close raised: boom",
            "the test ended without running its assertion, t.asserting",
            "rspec listed no test at all",
            "Ok(2)",
        ]
    );
}

// The header.

#[test]
fn the_header_puts_scope_version_and_dependencies_under_the_statement() {
    assert_eq!(
        header(
            "an impossible address returns ZERO_RESULTS",
            "a toy geocoder in this process: no network",
            ">=1.2, <2",
            &[
                dep(
                    "quota",
                    "quota exhaustion returns OVER_QUERY_LIMIT, not ZERO_RESULTS"
                ),
                dep("cache", "the geocoder caches nothing between calls"),
            ],
        ),
        "an impossible address returns ZERO_RESULTS\n  \
         scope: a toy geocoder in this process: no network\n  \
         version: >=1.2, <2\n  \
         depends on assumption quota: quota exhaustion returns OVER_QUERY_LIMIT, not ZERO_RESULTS\n  \
         depends on assumption cache: the geocoder caches nothing between calls"
    );
}

#[test]
fn a_fields_further_lines_are_indented_under_its_first() {
    assert_eq!(
        header("K: one\nJ: two", "line one\nline two", "any", &[]),
        "K: one\nJ: two\n  scope: line one\n         line two\n  version: any"
    );
}

#[test]
fn a_claim_with_clauses_states_each_clause_on_its_line() {
    assert_eq!(
        clauses_statement(&[("K", "one"), ("J", "two")]),
        "K: one\nJ: two"
    );
}

// Errored causes, by kind.

#[test]
fn a_body_ending_abnormally_errors_with_its_message() {
    assert_eq!(Errored::Ended("boom").cause(R), "panicked: boom");
    assert_eq!(Errored::Ended("boom").cause(TS), "threw: boom");
}

#[test]
fn an_unnamed_assertion_in_a_claim_with_clauses_names_both_calls() {
    assert_eq!(
        Errored::UnnamedAsserting.cause(R),
        "an unnamed nmax::asserting in a claim with clauses: name its clause with nmax::clause"
    );
    assert_eq!(
        Errored::UnnamedAsserting.cause(TS),
        "an unnamed t.asserting in a claim with clauses: name its clause with t.clause"
    );
}

#[test]
fn another_claims_clause_names_both_claims() {
    let e = Errored::OtherClaimsClause {
        clause: "A",
        of: "clauses::isolated",
        run_of: "clauses::careless",
    };
    assert_eq!(
        e.cause(R),
        "nmax::clause(A) of claim clauses::isolated ran in a run of claim clauses::careless"
    );
    assert_eq!(
        e.cause(TS),
        "t.clause(A) of claim clauses::isolated ran in a run of claim clauses::careless"
    );
}

#[test]
fn an_undeclared_clause_names_the_claim() {
    let e = Errored::UndeclaredClause {
        claim: "clauses::isolated",
        clause: "Z",
    };
    assert_eq!(e.cause(R), "claim clauses::isolated declares no clause Z");
    assert_eq!(e.cause(TS), e.cause(R));
}

#[test]
fn a_clause_inside_a_clause_names_the_inner_one() {
    let e = Errored::NestedClause { clause: "B" };
    assert_eq!(
        e.cause(R),
        "nmax::clause(B) inside another nmax::clause: each assertion is one clause's"
    );
    assert_eq!(
        e.cause(TS),
        "t.clause(B) inside another t.clause: each assertion is one clause's"
    );
}

// No-row causes, by kind.

#[test]
fn a_factory_ending_abnormally_leaves_no_row() {
    assert_eq!(
        NoRow::FactoryEnded("boom").cause(R),
        "factory panicked: boom"
    );
    assert_eq!(NoRow::FactoryEnded("boom").cause(TS), "factory threw: boom");
}

#[test]
fn a_failed_factory_real_or_skip_says_why() {
    assert_eq!(
        NoRow::FactoryFailed("no such flag").cause(R),
        "factory failed: no such flag"
    );
    assert_eq!(
        NoRow::RealFailed("no credentials").cause(R),
        "real() failed: no credentials"
    );
    assert_eq!(
        NoRow::SkippedNoValue.cause(R),
        "skipped: real() made no value"
    );
    assert_eq!(
        NoRow::SkippedControlFailed.cause(R),
        "skipped: the control failed"
    );
    for n in [
        NoRow::FactoryFailed("e"),
        NoRow::RealFailed("e"),
        NoRow::SkippedNoValue,
        NoRow::SkippedControlFailed,
    ] {
        assert_eq!(n.cause(TS), n.cause(R));
    }
}

#[test]
fn a_values_end_ending_abnormally_follows_the_earlier_cause() {
    let alone = NoRow::Ended {
        earlier: None,
        message: "drop boom",
    };
    assert_eq!(alone.cause(R), "drop panicked: drop boom");
    assert_eq!(alone.cause(TS), "dispose threw: drop boom");
    let after = NoRow::Ended {
        earlier: Some("panicked: boom"),
        message: "drop boom",
    };
    assert_eq!(
        after.cause(R),
        "panicked: boom; then drop panicked: drop boom"
    );
    assert_eq!(
        after.cause(TS),
        "panicked: boom; then dispose threw: drop boom"
    );
}

#[test]
fn the_earlier_cause_is_the_runs_or_its_no_row_cause() {
    let no_row: Result<Ran<S>, String> = Err("factory failed: e".into());
    assert_eq!(
        earlier_cause(&no_row, R).as_deref(),
        Some("factory failed: e")
    );
    assert_eq!(
        earlier_cause(&Ok(implicit(vec![passed("statement", "a:1")], &[])), R),
        None
    );
    assert_eq!(
        earlier_cause(&Ok(implicit(vec![], &["panicked: a", "panicked: b"])), R).as_deref(),
        Some("panicked: a; panicked: b")
    );
    assert_eq!(
        earlier_cause(&Ok(implicit(vec![], &[])), TS).as_deref(),
        Some("the test ended without running its assertion, t.asserting")
    );
    let two = ran(&["A", "B"], vec![passed("A", "a:1")], &[]);
    assert_eq!(
        earlier_cause(&Ok(two), R).as_deref(),
        Some("clause B: not reached")
    );
}

// A run's record in words.

#[test]
fn a_run_is_shown_as_its_outcome_or_what_it_left_not_reached() {
    let cases: Vec<(Ran<S>, &str)> = vec![
        (implicit(vec![passed("statement", "a:1")], &[]), "a pass"),
        (
            implicit(vec![failed("statement", "a:1", "no", None)], &[]),
            "an assertion failure",
        ),
        (implicit(vec![], &[]), "not reached"),
        (implicit(vec![], &["panicked: x"]), "an error"),
        (
            ran(&["A", "B"], vec![passed("A", "a:1")], &[]),
            "a clause not reached",
        ),
        (
            ran(&["A", "B"], vec![failed("A", "a:1", "no", None)], &[]),
            "an assertion failure, a clause not reached",
        ),
        (
            ran(
                &["A", "B"],
                vec![failed("A", "a:1", "no", None), passed("B", "a:2")],
                &[],
            ),
            "an assertion failure",
        ),
        (
            ran(&["A", "B"], vec![passed("A", "a:1")], &["panicked: x"]),
            "an error",
        ),
    ];
    for (r, shown) in cases {
        assert_eq!(r.shown(), shown, "{r:?}");
    }
}

#[test]
fn not_reached_is_only_for_a_run_that_didnt_error() {
    let r = ran(&["A", "B"], vec![passed("A", "a:1")], &[]);
    assert!(r.not_reached(Some(&k("B"))));
    assert!(!r.not_reached(Some(&k("A"))));
    assert!(r.not_reached(None));
    let errored = ran(&["A", "B"], vec![passed("A", "a:1")], &["panicked: x"]);
    assert!(!errored.not_reached(Some(&k("B"))));
    assert!(!errored.not_reached(None));
}

#[test]
fn an_errored_runs_cause_is_its_errors_placed_at_its_end() {
    let r = ran(
        &["A", "B"],
        vec![failed("A", "a:1", "no", Some("a:1:9"))],
        &["first", "second"],
    );
    let at = "x.rs:3:5".to_owned();
    assert_eq!(
        r.cause(Some(&k("A")), Some(&at), R),
        (Some("first; second".into()), Some(at.clone()))
    );
    assert_eq!(r.error_cause().as_deref(), Some("first; second"));
}

#[test]
fn a_clauses_cause_is_its_first_failure_with_its_place() {
    let r = ran(
        &["A", "B"],
        vec![
            failed("A", "a:1", "the first", Some("a:1:9")),
            failed("A", "a:2", "the second", Some("a:2:9")),
            passed("B", "a:3"),
        ],
        &[],
    );
    assert_eq!(
        r.cause(Some(&k("A")), None, R),
        (Some("the first".into()), Some("a:1:9".into()))
    );
    assert_eq!(r.cause(Some(&k("B")), None, R), (None, None));
    assert_eq!(
        r.cause(None, None, R),
        (Some("clause A: the first".into()), Some("a:1:9".into()))
    );
}

#[test]
fn a_whole_run_names_its_first_clause_that_didnt_pass() {
    let r = ran(
        &["A", "B", "C"],
        vec![passed("A", "a:1"), failed("C", "a:3", "no", Some("a:3:9"))],
        &[],
    );
    assert_eq!(
        r.cause(None, None, R),
        (Some("clause B: not reached".into()), None)
    );
    assert_eq!(r.cause(Some(&k("B")), None, R), (None, None));
}

#[test]
fn the_implicit_clause_not_reached_names_the_assertion_call() {
    let r = implicit(vec![], &[]);
    assert_eq!(
        r.cause(None, None, R),
        (
            Some("the test ended without running its assertion, nmax::asserting".into()),
            None
        )
    );
    assert_eq!(
        r.cause(None, None, TS),
        (
            Some("the test ended without running its assertion, t.asserting".into()),
            None
        )
    );
}

// The block of runs.

#[test]
fn the_block_of_a_one_clause_claim_gives_each_runs_outcome_cause_and_place() {
    let trace = "   11: x::geocode\n             at ./src/toy.rs:29:27";
    let runs = vec![
        Done {
            backtrace: Some(trace.to_owned()),
            ..done(
                faithful("red::down"),
                Ok(implicit(vec![], &["panicked: connection refused"])),
                Some("toy.rs:29:27"),
            )
        },
        done(
            wrong("red::denied"),
            Ok(implicit(
                vec![failed(
                    "statement",
                    "red.rs:82",
                    "assertion `left == right` failed\n  left: 1\n right: 2",
                    Some("red.rs:82:18"),
                )],
                &[],
            )),
            Some("red.rs:82:18"),
        ),
        Done {
            backtrace: Some(trace.to_owned()),
            ..done(
                RunId::Unreachable("toy:geocoder".into()),
                Ok(implicit(vec![], &["panicked: connection refused"])),
                Some("toy.rs:29:27"),
            )
        },
    ];
    assert_eq!(
        block(
            &"red::noisy".into(),
            &runs,
            &[],
            &[faithful("red::down")],
            R
        ),
        "nmax: red::noisy: runs\n  \
         faithful stand-in red::down: an error at toy.rs:29:27\n    \
         panicked: connection refused\n         \
         11: x::geocode\n                   \
         at ./src/toy.rs:29:27\n  \
         wrong-world stand-in red::denied: an assertion failure at red.rs:82:18\n    \
         assertion `left == right` failed\n      \
         left: 1\n     \
         right: 2\n  \
         unreachable stand-in of toy:geocoder: an error at toy.rs:29:27\n    \
         panicked: connection refused"
    );
}

#[test]
fn the_block_of_a_claim_with_clauses_lists_each_clauses_state() {
    let runs = vec![
        done(
            faithful("ok"),
            Ok(ran(
                &["A", "B"],
                vec![passed("A", "c:1"), passed("A", "c:2")],
                &["nmax::clause(B) inside another nmax::clause: each assertion is one clause's"],
            )),
            None,
        ),
        done(
            wrong("status_500"),
            Ok(ran(
                &["A", "B"],
                vec![failed(
                    "A",
                    "c:1",
                    "left: 500\nright: 200",
                    Some("c.rs:479:9"),
                )],
                &[],
            )),
            Some("c.rs:479:9"),
        ),
        done(
            wrong("both"),
            Ok(ran(
                &["A", "B"],
                vec![passed("A", "c:1"), passed("B", "c:2")],
                &[],
            )),
            None,
        ),
    ];
    assert_eq!(
        block(&"nested".into(), &runs, &[], &[], R),
        "nmax: nested: runs\n  \
         faithful stand-in ok: an error\n    \
         nmax::clause(B) inside another nmax::clause: each assertion is one clause's\n    \
         clause A: passed\n    \
         clause B: not reached\n  \
         wrong-world stand-in status_500: an assertion failure, a clause not reached\n    \
         clause A: failed at c.rs:479:9\n      \
         left: 500\n      \
         right: 200\n    \
         clause B: not reached\n  \
         wrong-world stand-in both: a pass\n    \
         clause A: passed\n    \
         clause B: passed"
    );
}

#[test]
fn a_run_that_didnt_happen_says_so_with_its_cause() {
    let runs = vec![
        done(RunId::Real, Err("real() failed: no credentials"), None),
        Done {
            backtrace: Some("   3: x::make".to_owned()),
            ..done(
                RunId::Perturbation("boom".into()),
                Err("factory panicked: boom"),
                Some("p.rs:30:13"),
            )
        },
    ];
    assert_eq!(
        block(
            &"c".into(),
            &runs,
            &[],
            &[RunId::Real, RunId::Perturbation("boom".into())],
            R
        ),
        "nmax: c: runs\n  \
         the real system: didn't run\n    \
         real() failed: no credentials\n  \
         perturbation boom in the claim's process: didn't run at p.rs:30:13\n    \
         factory panicked: boom\n         \
         3: x::make"
    );
}

#[test]
fn a_stand_ins_dependencies_print_under_each_of_its_runs() {
    let deps = vec![(
        WorldId::from("geo::zero"),
        vec![
            dep("retry", "a 429 carries Retry-After in seconds"),
            dep("cache", "the geocoder caches nothing between calls"),
        ],
    )];
    let runs = vec![
        done(
            faithful("geo::zero"),
            Ok(implicit(vec![passed("statement", "g:1")], &[])),
            None,
        ),
        done(
            wrong("geo::zero"),
            Ok(implicit(
                vec![failed("statement", "g:1", "no", Some("g.rs:1:1"))],
                &[],
            )),
            None,
        ),
        done(
            RunId::InProcess("geo::zero".into()),
            Ok(implicit(vec![passed("statement", "g:1")], &[])),
            None,
        ),
        done(
            RunId::Unreachable("geo".into()),
            Ok(implicit(vec![], &["panicked: down"])),
            None,
        ),
    ];
    assert_eq!(
        block(&"geo::c".into(), &runs, &deps, &[], R),
        "nmax: geo::c: runs\n  \
         faithful stand-in geo::zero: a pass\n    \
         depends on assumption retry: a 429 carries Retry-After in seconds\n    \
         depends on assumption cache: the geocoder caches nothing between calls\n  \
         wrong-world stand-in geo::zero: an assertion failure at g.rs:1:1\n    \
         depends on assumption retry: a 429 carries Retry-After in seconds\n    \
         depends on assumption cache: the geocoder caches nothing between calls\n    \
         no\n  \
         wrong-world stand-in geo::zero in the claim's process: a pass\n    \
         depends on assumption retry: a 429 carries Retry-After in seconds\n    \
         depends on assumption cache: the geocoder caches nothing between calls\n  \
         unreachable stand-in of geo: an error\n    \
         panicked: down"
    );
}

#[test]
fn the_block_names_the_assertion_call_through_the_vocabulary() {
    let runs = vec![done(faithful("f"), Ok(implicit(vec![], &[])), None)];
    assert_eq!(
        block(&"c".into(), &runs, &[], &[], TS),
        "nmax: c: runs\n  \
         faithful stand-in f: not reached\n    \
         the test ended without running its assertion, t.asserting"
    );
}

// Reasons.

fn reason(run: RunId, clause: Option<&str>, got: Option<Outcome>) -> Reason {
    Reason::Run {
        run,
        clause: clause.map(k),
        got,
    }
}

#[test]
fn a_clause_not_reached_is_shown_as_not_reached_not_an_error() {
    let runs = vec![done(
        faithful("red::faithful"),
        Ok(ran(&["ZERO", "KNOWN"], vec![passed("ZERO", "r:1")], &[])),
        None,
    )];
    let red = red_of(
        reason(faithful("red::faithful"), Some("KNOWN"), Some(Error)),
        &runs,
        R,
    );
    assert_eq!(red.got_shown.as_deref(), Some("not reached"));
    assert_eq!(red.cause, None);
    assert_eq!(
        Failure::Red(vec![red]).to_string(),
        "the claim's evidence doesn't hold:\n  \
         faithful stand-in red::faithful, clause KNOWN: needs a pass, got not reached"
    );
}

#[test]
fn a_whole_run_not_reached_is_shown_in_the_run_lines_words() {
    let runs = vec![done(
        RunId::Control("k".into()),
        Ok(ran(
            &["A", "B"],
            vec![failed("A", "r:1", "no", Some("r.rs:1:1"))],
            &[],
        )),
        None,
    )];
    let red = red_of(
        reason(RunId::Control("k".into()), None, Some(Error)),
        &runs,
        R,
    );
    assert_eq!(
        red,
        Red {
            reason: reason(RunId::Control("k".into()), None, Some(Error)),
            got_shown: Some("an assertion failure, a clause not reached".into()),
            cause: Some("clause A: no".into()),
            at: Some("r.rs:1:1".into()),
        }
    );
}

#[test]
fn an_errored_run_keeps_its_error_and_place() {
    let runs = vec![done(
        faithful("red::down"),
        Ok(implicit(vec![], &["panicked: connection refused"])),
        Some("toy.rs:29:27"),
    )];
    let red = red_of(reason(faithful("red::down"), None, Some(Error)), &runs, R);
    assert_eq!(red.got_shown, None);
    assert_eq!(
        Failure::Red(vec![red]).to_string(),
        "the claim's evidence doesn't hold:\n  \
         faithful stand-in red::down: needs a pass, got an error (panicked: connection refused) at toy.rs:29:27"
    );
}

#[test]
fn a_run_that_didnt_happen_keeps_its_cause_and_place() {
    let runs = vec![done(
        RunId::Real,
        Err("skipped: the control failed"),
        Some("x"),
    )];
    assert_eq!(
        red_of(reason(RunId::Real, None, None), &runs, R),
        Red {
            reason: reason(RunId::Real, None, None),
            got_shown: None,
            cause: Some("skipped: the control failed".into()),
            at: Some("x".into()),
        }
    );
}

#[test]
fn an_in_process_run_that_passed_says_what_it_shows() {
    let runs = vec![done(
        RunId::InProcess("bad".into()),
        Ok(implicit(vec![passed("statement", "r:1")], &[])),
        None,
    )];
    let red = red_of(
        reason(RunId::InProcess("bad".into()), None, Some(Pass)),
        &runs,
        R,
    );
    assert_eq!(
        red.cause.as_deref(),
        Some(
            "the test passed against a wrong-world stand-in in the claim's process: if its \
             fast-tier wrong-world run fails, its outcome depends on something other than the \
             injected value (a setting, a file, state in this process)"
        )
    );
}

#[test]
fn an_empty_cause_is_no_cause() {
    let runs = vec![done(faithful("f"), Ok(implicit(vec![], &[""])), None)];
    assert_eq!(
        red_of(reason(faithful("f"), None, Some(Error)), &runs, R).cause,
        None
    );
    assert_eq!(
        red_of(reason(faithful("g"), None, None), &runs, R),
        Red {
            reason: reason(faithful("g"), None, None),
            got_shown: None,
            cause: None,
            at: None,
        }
    );
}

#[test]
fn a_failure_prints_one_line_per_error_or_reason() {
    let invalid = Failure::Invalid(vec![
        ValidationError::ClauseNoWrongWorld {
            claim: "c".into(),
            clause: "statement".into(),
        },
        ValidationError::ClauseNoWrongWorld {
            claim: "d".into(),
            clause: "B".into(),
        },
    ]);
    assert_eq!(
        invalid.to_string(),
        "the claim's declarations break a rule:\n  clause_no_wrong_world: claim c lists no wrong world in fails_if\n  clause_no_wrong_world: clause B of claim d has no fails_if stand-in and no perturbation"
    );
    let red = |run, got, cause: Option<&str>, at: Option<&str>| Red {
        reason: reason(run, None, got),
        got_shown: None,
        cause: cause.map(str::to_owned),
        at: at.map(str::to_owned),
    };
    let reds = Failure::Red(vec![
        red(wrong("bad"), Some(Pass), None, None),
        red(
            RunId::Real,
            None,
            Some("real() failed: no credentials"),
            None,
        ),
        red(
            RunId::Unreachable("geo".into()),
            Some(Pass),
            None,
            Some("src/x.rs:3:5"),
        ),
        red(
            faithful("ok"),
            Some(Error),
            Some("panicked: boom"),
            Some("src/x.rs:4:5"),
        ),
        red(
            faithful("ml"),
            Some(AssertFail),
            Some("one\ntwo"),
            Some("src/x.rs:5:5"),
        ),
        red(faithful("ml2"), Some(AssertFail), Some("one\ntwo"), None),
    ]);
    assert_eq!(
        reds.to_string(),
        "the claim's evidence doesn't hold:\n  \
         wrong-world stand-in bad: needs an assertion failure, got a pass\n  \
         the real system: needs a pass, didn't run (real() failed: no credentials)\n  \
         unreachable stand-in of geo: needs an assertion failure or an error, got a pass at src/x.rs:3:5\n  \
         faithful stand-in ok: needs a pass, got an error (panicked: boom) at src/x.rs:4:5\n  \
         faithful stand-in ml: needs a pass, got an assertion failure at src/x.rs:5:5:\n    \
         one\n    \
         two\n  \
         faithful stand-in ml2: needs a pass, got an assertion failure:\n    \
         one\n    \
         two"
    );
    let source = Failure::Source(vec![SourceError::NoSources]);
    assert_eq!(
        source.to_string(),
        format!(
            "the claim's sources break a rule:\n  {}",
            SourceError::NoSources
        )
    );
}

#[test]
fn a_run_that_didnt_happen_gets_one_reason() {
    let reasons = vec![
        reason(RunId::Real, Some("A"), None),
        reason(faithful("f"), Some("A"), Some(Error)),
        reason(RunId::Real, Some("B"), None),
        Reason::Isolation {
            run: RunId::Perturbation("p".into()),
            filed: k("A"),
            clause: k("B"),
            got: None,
        },
        reason(RunId::Perturbation("p".into()), Some("A"), None),
    ];
    assert_eq!(
        one_per_missing_run(reasons),
        vec![
            reason(RunId::Real, None, None),
            reason(faithful("f"), Some("A"), Some(Error)),
            reason(RunId::Perturbation("p".into()), None, None),
        ]
    );
}

// The fast tier's note.

fn claim(clauses: &[&str], fails_if: &[(&str, &str)], perturbs: &[(&str, &str)]) -> Claim {
    let pairs = |ps: &[(&str, &str)]| -> Vec<(ClauseId, WorldId)> {
        ps.iter().map(|(c, g)| (k(c), WorldId::from(*g))).collect()
    };
    Claim {
        id: "geo::c".into(),
        about: "geo".into(),
        clauses: clauses.iter().map(|c| k(c)).collect(),
        needs: vec![],
        evidence: Evidence::VerifiedTest {
            control: None,
            faithful: vec![],
            fails_if: pairs(fails_if),
            perturbs: pairs(perturbs),
        },
    }
}

#[test]
fn the_fast_tier_notes_each_clause_whose_only_wrong_world_is_a_perturbation() {
    assert_eq!(
        fast_tier_notes(&claim(&["statement"], &[], &[("statement", "p")])),
        ["nmax: geo::c: wrong world only in the real tier"]
    );
    assert_eq!(
        fast_tier_notes(&claim(
            &["A", "B", "C"],
            &[("A", "f"), ("C", "g")],
            &[("B", "p"), ("C", "q")]
        )),
        ["nmax: geo::c: clause B: wrong world only in the real tier"]
    );
    assert!(fast_tier_notes(&claim(&["statement"], &[("statement", "f")], &[])).is_empty());
}

// Judging.

#[test]
fn judge_gives_the_block_and_green() {
    let c = claim(&["statement"], &[("statement", "w")], &[]);
    let runs = vec![
        done(
            faithful("f"),
            Ok(implicit(vec![passed("statement", "a:1")], &[])),
            None,
        ),
        done(
            wrong("w"),
            Ok(implicit(vec![failed("statement", "a:1", "no", None)], &[])),
            None,
        ),
        done(
            RunId::Unreachable("geo".into()),
            Ok(implicit(vec![], &["panicked: x"])),
            None,
        ),
    ];
    let c = Claim {
        evidence: Evidence::VerifiedTest {
            control: None,
            faithful: vec!["f".into()],
            fails_if: c.fails_if().to_vec(),
            perturbs: vec![],
        },
        ..c
    };
    let j = judge(&c, Tier::Fast, &runs, &[], R);
    assert_eq!(j.verdict, Ok(()));
    assert_eq!(j.block, block(&c.id, &runs, &[], &[], R));
    assert!(
        j.block
            .starts_with("nmax: geo::c: runs\n  faithful stand-in f: a pass")
    );
}

#[test]
fn judge_gives_one_red_per_reason_and_backtraces_for_red_runs_only() {
    let c = Claim {
        evidence: Evidence::VerifiedTest {
            control: None,
            faithful: vec!["f".into()],
            fails_if: vec![(k("statement"), "w".into())],
            perturbs: vec![],
        },
        ..claim(&["statement"], &[], &[])
    };
    let runs = vec![
        Done {
            backtrace: Some("   1: f".into()),
            ..done(
                faithful("f"),
                Ok(implicit(vec![], &["panicked: boom"])),
                Some("a:1:1"),
            )
        },
        done(
            wrong("w"),
            Ok(implicit(vec![passed("statement", "a:1")], &[])),
            None,
        ),
        Done {
            backtrace: Some("   1: dead".into()),
            ..done(
                RunId::Unreachable("geo".into()),
                Ok(implicit(vec![], &["panicked: x"])),
                Some("a:2:1"),
            )
        },
    ];
    let j = judge(&c, Tier::Fast, &runs, &[], R);
    assert_eq!(
        j.verdict,
        Err(vec![
            Red {
                reason: reason(faithful("f"), None, Some(Error)),
                got_shown: None,
                cause: Some("panicked: boom".into()),
                at: Some("a:1:1".into()),
            },
            Red {
                reason: reason(wrong("w"), None, Some(Pass)),
                got_shown: None,
                cause: None,
                at: None,
            },
        ])
    );
    assert_eq!(
        j.block,
        block(&c.id, &runs, &[], &[faithful("f"), wrong("w")], R)
    );
    assert!(j.block.contains("      1: f"));
    assert!(!j.block.contains("1: dead"));
}

#[test]
fn judge_gives_a_missing_run_one_reason() {
    let c = Claim {
        evidence: Evidence::VerifiedTest {
            control: None,
            faithful: vec![],
            fails_if: vec![(k("A"), "w".into())],
            perturbs: vec![(k("B"), "p".into())],
        },
        ..claim(&["A", "B"], &[], &[])
    };
    let both = |a: bool| {
        Ok(ran(
            &["A", "B"],
            vec![
                if a {
                    passed("A", "a:1")
                } else {
                    failed("A", "a:1", "no", None)
                },
                passed("B", "a:2"),
            ],
            &[],
        ))
    };
    let runs = vec![
        done(RunId::Real, both(true), None),
        done(
            RunId::Perturbation("p".into()),
            Err("factory failed: e"),
            None,
        ),
        done(RunId::InProcess("w".into()), both(false), None),
    ];
    let j = judge(&c, Tier::Real, &runs, &[], R);
    assert_eq!(
        j.verdict,
        Err(vec![Red {
            reason: reason(RunId::Perturbation("p".into()), None, None),
            got_shown: None,
            cause: Some("factory failed: e".into()),
            at: None,
        }])
    );
}

// The site note.

fn site_claim(clauses: &[&str], fails_if: &[(&str, &str)], perturbs: &[(&str, &str)]) -> Claim {
    let pairs = |ps: &[(&str, &str)]| -> Vec<(ClauseId, WorldId)> {
        ps.iter().map(|(c, g)| (k(c), WorldId::from(*g))).collect()
    };
    Claim {
        id: "c".into(),
        about: "geo".into(),
        clauses: clauses.iter().map(|c| k(c)).collect(),
        needs: vec![],
        evidence: Evidence::VerifiedTest {
            control: None,
            faithful: vec!["f".into()],
            fails_if: pairs(fails_if),
            perturbs: pairs(perturbs),
        },
    }
}

#[test]
fn a_site_no_wrong_world_fails_is_noted_without_a_clause_in_a_one_clause_claim() {
    let c = site_claim(&["statement"], &[("statement", "w")], &[]);
    let runs = vec![
        done(
            faithful("f"),
            Ok(implicit(
                vec![
                    passed("statement", "t.rs:156"),
                    passed("statement", "t.rs:160"),
                ],
                &[],
            )),
            None,
        ),
        done(
            wrong("w"),
            Ok(implicit(
                vec![failed("statement", "t.rs:156", "no", None)],
                &[],
            )),
            None,
        ),
    ];
    assert_eq!(
        uncovered_sites(&c, &runs),
        vec![(k("statement"), "t.rs:160")]
    );
    assert_eq!(
        site_note(&c, &k("statement"), &"t.rs:160"),
        "nmax: c: the assertion at t.rs:160 failed in no wrong world of this tier"
    );
    assert_eq!(
        judge(&c, Tier::Fast, &runs, &[], R).site_notes,
        ["nmax: c: the assertion at t.rs:160 failed in no wrong world of this tier"]
    );
}

#[test]
fn a_claim_with_clauses_names_the_clause_in_its_note() {
    let c = site_claim(&["A", "B"], &[("A", "w")], &[("B", "p")]);
    assert_eq!(
        site_note(&c, &k("A"), &"s.rs:507"),
        "nmax: c: clause A: the assertion at s.rs:507 failed in no wrong world of this tier"
    );
}

#[test]
fn the_real_tier_reads_the_real_run_and_its_perturbations_and_in_process_runs() {
    let c = site_claim(&["A", "B"], &[("A", "w")], &[("B", "p")]);
    let runs = vec![
        done(
            RunId::Real,
            Ok(ran(
                &["A", "B"],
                vec![passed("A", "r:1"), passed("B", "r:2"), passed("B", "r:3")],
                &[],
            )),
            None,
        ),
        done(
            RunId::Perturbation("p".into()),
            Ok(ran(
                &["A", "B"],
                vec![passed("A", "r:1"), failed("B", "r:2", "no", None)],
                &[],
            )),
            None,
        ),
        done(
            RunId::InProcess("w".into()),
            Ok(ran(&["A", "B"], vec![failed("A", "r:1", "no", None)], &[])),
            None,
        ),
    ];
    assert_eq!(uncovered_sites(&c, &runs), vec![(k("B"), "r:3")]);
}

#[test]
fn unrun_worlds_and_runs_that_didnt_pass_give_no_sites() {
    let c = site_claim(&["A", "B"], &[("A", "w"), ("B", "v")], &[]);
    let runs = vec![
        done(
            faithful("f"),
            Ok(ran(
                &["A", "B"],
                vec![passed("A", "a:1"), passed("B", "a:2")],
                &[],
            )),
            None,
        ),
        done(
            faithful("g"),
            Ok(ran(
                &["A", "B"],
                vec![passed("A", "a:9"), failed("B", "a:2", "no", None)],
                &[],
            )),
            None,
        ),
        done(wrong("w"), Err("factory panicked: x"), None),
        done(
            wrong("v"),
            Ok(ran(
                &["A", "B"],
                vec![passed("A", "a:1"), passed("B", "a:2")],
                &[],
            )),
            None,
        ),
        done(
            RunId::Unreachable("geo".into()),
            Ok(ran(&["A", "B"], vec![failed("B", "a:2", "no", None)], &[])),
            None,
        ),
    ];
    assert_eq!(uncovered_sites(&c, &runs), vec![(k("B"), "a:2")]);
}

/// Every faithful run over clauses A and B, each clause passing at any
/// subset of sites 1 and 2 (in site order), against each clause's wrong
/// world either leaving no row or failing its own clause at any subset of
/// the sites: a site is noted exactly when its clause has a wrong-world
/// run that happened, the faithful run passed (every clause reached) and
/// reached it, and no wrong-world run of the clause failed there; in
/// clause order, then site order.
#[test]
fn a_site_is_noted_exactly_when_no_run_wrong_world_of_its_clause_failed_it() {
    let subsets: [&[S]; 4] = [&[], &["1"], &["2"], &["1", "2"]];
    let c = site_claim(&["A", "B"], &[("A", "wa"), ("B", "wb")], &[]);
    let mut cases = 0;
    let mut noted = 0;
    for fa in subsets {
        for fb in subsets {
            for wa in [None, Some(0), Some(1), Some(2), Some(3)] {
                for wb in [None, Some(0), Some(1), Some(2), Some(3)] {
                    let mut events: Vec<Event<S>> = fa.iter().map(|s| passed("A", s)).collect();
                    events.extend(fb.iter().map(|s| passed("B", s)));
                    let world = |own: &str, other: &str, fails: Option<usize>| match fails {
                        None => Err("factory failed: x".to_owned()),
                        Some(i) => {
                            let mut es: Vec<Event<S>> = subsets[i]
                                .iter()
                                .map(|s| failed(own, s, "no", None))
                                .collect();
                            es.push(passed(other, "1"));
                            Ok(ran(&["A", "B"], es, &[]))
                        }
                    };
                    let runs = vec![
                        done(faithful("f"), Ok(ran(&["A", "B"], events, &[])), None),
                        Done {
                            result: world("A", "B", wa),
                            ..done(wrong("wa"), Ok(ran(&["A"], vec![], &[])), None)
                        },
                        Done {
                            result: world("B", "A", wb),
                            ..done(wrong("wb"), Ok(ran(&["A"], vec![], &[])), None)
                        },
                    ];
                    let passed_whole = !fa.is_empty() && !fb.is_empty();
                    let mut want: Vec<(ClauseId, S)> = Vec::new();
                    for (clause, reached, w) in [("A", fa, wa), ("B", fb, wb)] {
                        let Some(i) = w else { continue };
                        if !passed_whole {
                            continue;
                        }
                        for s in reached {
                            if !subsets[i].contains(s) {
                                want.push((k(clause), s));
                            }
                        }
                    }
                    noted += want.len();
                    assert_eq!(
                        uncovered_sites(&c, &runs),
                        want,
                        "{fa:?} {fb:?} {wa:?} {wb:?}"
                    );
                    cases += 1;
                }
            }
        }
    }
    assert_eq!(cases, 400);
    assert!(noted > 0);
}

// The red text and the announce line.

#[test]
fn a_red_claims_text_is_its_header_then_its_failure() {
    let f = Failure::Red(vec![Red {
        reason: reason(wrong("bad"), None, Some(Pass)),
        got_shown: None,
        cause: None,
        at: None,
    }]);
    assert_eq!(
        red_text("s\n  scope: x\n  version: any", &f),
        "s\n  scope: x\n  version: any\n\
         the claim's evidence doesn't hold:\n  \
         wrong-world stand-in bad: needs an assertion failure, got a pass"
    );
}

#[test]
fn a_run_is_announced_with_its_claim() {
    assert_eq!(
        announce("red::noisy", &RunId::Unreachable("toy:geocoder".into())),
        "nmax: red::noisy: unreachable stand-in of toy:geocoder"
    );
}

#[test]
fn a_site_reached_in_several_passing_runs_is_noted_once_in_first_reached_order() {
    let c = site_claim(&["statement"], &[("statement", "w")], &[]);
    let runs = vec![
        done(
            faithful("f"),
            Ok(implicit(
                vec![passed("statement", "s:2"), passed("statement", "s:1")],
                &[],
            )),
            None,
        ),
        done(
            faithful("g"),
            Ok(implicit(
                vec![
                    passed("statement", "s:3"),
                    passed("statement", "s:2"),
                    passed("statement", "s:9"),
                ],
                &[],
            )),
            None,
        ),
        done(
            wrong("w"),
            Ok(implicit(vec![failed("statement", "s:9", "no", None)], &[])),
            None,
        ),
        done(
            wrong("w"),
            Ok(implicit(vec![failed("statement", "s:1", "no", None)], &[])),
            None,
        ),
    ];
    assert_eq!(
        uncovered_sites(&c, &runs),
        vec![(k("statement"), "s:2"), (k("statement"), "s:3")]
    );
}

#[test]
fn strict_refusal_names_the_library_the_site_and_the_way_out() {
    let py = &Vocabulary::PYTHON;
    let rb = &Vocabulary::RUBY;
    assert_eq!(
        [
            strict_refusal("responses", "tests/test_geo.py:12", py),
            strict_refusal("webmock", "spec/geo_spec.rb:7", rb),
            strict_refusal("msw", "tests/geo.test.ts:3", TS),
            strict_refusal("mockito", "tests/geo.rs:9", R),
        ],
        [
            "nmax: strict mode refused a responses stub registered at tests/test_geo.py:12, \
             outside a stand-in's factory: install it in a stand-in's factory \
             (`@nmax.stand_in`), or an own-code stand-in's \
             (`@nmax.own_code_stand_in`) for our own code",
            "nmax: strict mode refused a webmock stub registered at spec/geo_spec.rb:7, \
             outside a stand-in's factory: install it in a stand-in's factory \
             (`Nmax.stand_in`), or an own-code stand-in's \
             (`Nmax.own_stand_in`) for our own code",
            "nmax: strict mode refused a msw stub registered at tests/geo.test.ts:3, \
             outside a stand-in's factory: install it in a stand-in's factory \
             (`nmax.standIn`)",
            "nmax: strict mode refused a mockito stub registered at tests/geo.rs:9, \
             outside a stand-in's factory: install it in a stand-in's factory \
             (`#[nmax::stand_in]`)",
        ]
    );
}
