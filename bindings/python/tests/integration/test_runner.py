"""The runner in process (`nmax.run_claim`, the counterpart of
bindings/node/ts/tests/integration/runner.test.ts): the run handle, its events and sealing,
assertion failure vs. error (writer's call 9), pytest's outcomes inside a run (writer's call 10),
factories and teardown (writer's call 11), judged by the core. Claims are made through `_declare`,
which registers nothing, so they can be made inside tests and are never collected by the gate's own
session.

Reds were staged under TS's named stubs in `nmax/_handle.py` (the plan's PY5): R, the handle
records nothing; S, the record never seals; C, everything raised in a clause is an assertion
failure; B, no marking of re-raised errors. Tests whose verdict R can't tell apart assert the
recorded errors, not only the verdict."""

import re
import unittest
from collections.abc import Callable, Iterator
from dataclasses import dataclass
from itertools import takewhile
from typing import NoReturn, Protocol, cast

import pytest

import nmax
from nmax import _declare
from nmax._dto import Errored, Event, ResultRows, RunFaithful, RunId
from nmax._dto import Run as RunRecord

M = __name__
FILE = "tests/integration/test_runner.py"
SITE = re.compile(rf"^{re.escape(FILE)}:\d+$")


@dataclass(frozen=True)
class Geo:
    known: str
    nowhere: str

    def answer(self, q: str) -> str:
        return self.nowhere if q == "nowhere" else self.known


class Down:
    def answer(self, q: str) -> str:
        raise ConnectionError(f"connection refused: {q}")


def toy(known: str, nowhere: str) -> Geo:
    return Geo(known, nowhere)


GEO = nmax.subject(
    about="toy:geo", real=lambda: toy("OK", "ZERO_RESULTS"), unreachable=lambda: Down()
)


@nmax.stand_in(GEO)
def faithful_geo() -> Geo:
    return toy("OK", "ZERO_RESULTS")


@nmax.stand_in(GEO)
def always_zero() -> Geo:
    return toy("ZERO_RESULTS", "ZERO_RESULTS")


@nmax.stand_in(GEO)
def always_ok() -> Geo:
    return toy("OK", "OK")


@nmax.stand_in(GEO)
def swapped() -> Geo:
    return toy("ZERO_RESULTS", "OK")


COMMON: dict[str, object] = {
    "scope": "a toy geocoder in this process: no network",
    "version": "any",
    "control": None,
}
BOTH = {"KNOWN": "a known address returns OK", "IMPOSSIBLE": "an impossible address returns ZERO"}

Body = Callable[[Geo, nmax.Run], None]


def make(body: Body, subject: object = GEO, **options: object) -> nmax.Claim[object]:
    """A claim whose body is `body`, made without registration."""
    return _declare.claim(subject, body, COMMON | options, M)


def named(body: Body, **options: object) -> nmax.Claim[object]:
    """A claim with clauses K and J, each broken only by its own stand-in."""
    return make(
        body,
        clauses={"K": "k", "J": "j"},
        faithful=[faithful_geo],
        fails_if={"K": [always_zero], "J": [always_ok]},
        **options,
    )


def stated(body: Body, subject: object = GEO, **options: object) -> nmax.Claim[object]:
    """A claim with a statement, broken by `always_zero`."""
    return make(
        body,
        subject,
        statement="s",
        faithful=options.pop("faithful", [faithful_geo]),
        fails_if=options.pop("fails_if", [always_zero]),
        **options,
    )


class Named(Protocol):
    @property
    def name(self) -> str: ...


def world(stand_in: Named) -> str:
    return f"{M}::{stand_in.name}"


FAITHFUL: RunId = {"kind": "faithful", "world": world(faithful_geo)}
UNREACHABLE: RunId = {"kind": "unreachable", "about": "toy:geo"}


def wrong(stand_in: Named) -> RunId:
    return {"kind": "wrong_world", "world": world(stand_in)}


def run_of(report: nmax.ClaimReport, run: RunId) -> RunRecord:
    found = [r for r in report.runs if r["run"] == run]
    assert len(found) == 1, (run, [r["run"] for r in report.runs])
    return found[0]


def rows_of(run: RunRecord) -> ResultRows:
    result = run["result"]
    assert result["kind"] == "rows", result
    return result


def events(run: RunRecord) -> list[tuple[str, str]]:
    return [(e["clause"], e["outcome"]["kind"]) for e in rows_of(run)["events"]]


def errors_of_faithful(claim: nmax.Claim[object]) -> list[Errored]:
    return rows_of(run_of(nmax.run_claim(claim, "fast"), FAITHFUL))["errors"]


def failed_cause(event: Event) -> str | None:
    outcome = event["outcome"]
    return outcome["cause"] if outcome["kind"] == "failed" else None


def failed_at(event: Event) -> str | None:
    outcome = event["outcome"]
    return outcome["at"] if outcome["kind"] == "failed" else None


# Clauses.


def both_addresses(g: Geo, t: nmax.Run) -> None:
    with t.clause("KNOWN"):
        assert g.answer("1600 Amphitheatre Parkway") == "OK"
    with t.clause("IMPOSSIBLE"):
        assert g.answer("nowhere") == "ZERO_RESULTS"


def test_two_clauses_each_broken_only_by_its_own_stand_in_must_be_green() -> None:
    claim = make(
        both_addresses,
        clauses=BOTH,
        faithful=[faithful_geo],
        fails_if={"KNOWN": [always_zero], "IMPOSSIBLE": [always_ok]},
    )
    report = nmax.run_claim(claim, "fast")
    assert report.message is None
    assert report.green
    assert events(run_of(report, FAITHFUL)) == [("KNOWN", "passed"), ("IMPOSSIBLE", "passed")]


def test_a_careless_stand_in_breaking_both_clauses_must_be_red_naming_the_other_clause() -> None:
    claim = make(
        both_addresses,
        clauses=BOTH,
        faithful=[faithful_geo],
        fails_if={"KNOWN": [swapped], "IMPOSSIBLE": [always_ok]},
    )
    report = nmax.run_claim(claim, "fast")
    assert not report.green
    assert report.message is not None
    assert (
        f"wrong-world stand-in {world(swapped)} (for clause KNOWN), clause IMPOSSIBLE: needs a "
        "pass, got an assertion failure"
    ) in report.message


def twice(g: Geo, t: nmax.Run) -> None:
    _ = g
    with t.clause("K"):
        raise AssertionError("the first assertion of K")
    with t.clause("K"):
        pass
    with t.clause("K"):
        raise AssertionError("the second failing assertion of K")
    with t.clause("J"):
        pass


def test_a_clause_failing_then_passing_must_stay_failed_with_its_first_cause_and_place() -> None:
    report = nmax.run_claim(named(twice), "fast")
    run = rows_of(run_of(report, FAITHFUL))
    assert [(e["clause"], e["outcome"]["kind"]) for e in run["events"]] == [
        ("K", "failed"),
        ("K", "passed"),
        ("K", "failed"),
        ("J", "passed"),
    ]
    first, _, second, _ = run["events"]
    assert SITE.match(first["site"] or "")
    assert SITE.match(second["site"] or "")
    assert first["site"] != second["site"]
    at = failed_at(first)
    assert at is not None
    assert SITE.match(at)
    assert report.block is not None
    assert (
        f"  faithful stand-in {world(faithful_geo)}: an assertion failure\n"
        f"    clause K: failed at {at}\n"
        "      AssertionError: the first assertion of K\n"
        "    clause J: passed"
    ) in report.block
    assert "the second failing assertion of K" not in report.block


# Needs, and a probe raising inside a clause.


@nmax.stand_in(GEO)
def no_value() -> Geo:
    return toy("", "")


@nmax.stand_in(GEO)
def wrong_x() -> Geo:
    return toy("y", "y")


@nmax.stand_in(GEO)
def x_geo() -> Geo:
    return toy("x", "x")


def dependent(g: Geo, t: nmax.Run) -> None:
    answer = g.answer("q")
    with t.clause("A") as a:
        assert answer != ""
    if not a.passed:
        return
    with t.clause("B"):
        assert answer == "x"


@pytest.mark.parametrize(
    ("needs", "green"),
    [pytest.param(True, True, id="needs"), pytest.param(False, False, id="no-needs")],
)
def test_needs_must_exempt_the_dependent_clause_in_its_premise_s_world(
    needs: bool, green: bool
) -> None:
    options: dict[str, object] = {"needs": {"B": ["A"]}} if needs else {}
    claim = make(
        dependent,
        clauses={"A": "an answer comes back", "B": "the answer is x"},
        faithful=[x_geo],
        fails_if={"A": [no_value], "B": [wrong_x]},
        **options,
    )
    report = nmax.run_claim(claim, "fast")
    assert report.green is green, report.message
    if not green:
        assert report.message is not None
        assert (
            f"wrong-world stand-in {world(no_value)} (for clause A), clause B: needs a pass, "
            "got not reached"
        ) in report.message


def probe_in_b(g: Geo, t: nmax.Run) -> None:
    answers: dict[str, str] = {}
    with t.clause("K"):
        assert g.answer("q") == "OK"
        answers["x"] = "OK"
    with t.clause("J"):
        assert answers["x"] == "OK"


def test_a_probe_raising_key_error_in_a_clause_must_error_the_run_naming_the_clause() -> None:
    report = nmax.run_claim(named(probe_in_b), "fast")
    run = rows_of(run_of(report, wrong(always_zero)))
    assert run["errors"] == [
        {
            "kind": "cause",
            "text": "clause J: the assertion raised KeyError: 'x', not an assertion failure",
        }
    ]
    assert [e["clause"] for e in run["events"]] == ["K"]


# Not reached.


def only_k(g: Geo, t: nmax.Run) -> None:
    with t.clause("K"):
        assert g.answer("a") == "OK"


def never_asserts(g: Geo, t: nmax.Run) -> None:
    _ = (g, t)


def test_a_clause_never_asserted_and_a_statement_never_asserted_must_be_not_reached() -> None:
    report = nmax.run_claim(named(only_k), "fast")
    assert not report.green
    assert report.block is not None
    assert (
        f"  faithful stand-in {world(faithful_geo)}: a clause not reached\n"
        "    clause K: passed\n    clause J: not reached"
    ) in report.block
    statement = nmax.run_claim(stated(never_asserts), "fast")
    assert not statement.green
    assert statement.block is not None
    assert f"  faithful stand-in {world(faithful_geo)}: not reached" in statement.block
    nothing: ResultRows = {"kind": "rows", "events": [], "errors": []}
    assert rows_of(run_of(statement, FAITHFUL)) == nothing


# Refused calls.


def nested(g: Geo, t: nmax.Run) -> None:
    _ = g
    with t.clause("K"), t.clause("J"):
        pass


def asserting_in_named(g: Geo, t: nmax.Run) -> None:
    _ = g
    with t.asserting():
        pass


def typo(g: Geo, t: nmax.Run) -> None:
    _ = g
    with t.clause("TYPO"):
        pass


def test_a_clause_inside_a_clause_must_error_the_run() -> None:
    assert errors_of_faithful(named(nested)) == [{"kind": "nested_clause", "clause": "J"}]


def test_t_asserting_in_a_claim_with_clauses_must_error_the_run() -> None:
    assert errors_of_faithful(named(asserting_in_named)) == [{"kind": "unnamed_asserting"}]


def test_an_undeclared_clause_name_must_error_the_run() -> None:
    assert errors_of_faithful(named(typo)) == [
        {"kind": "undeclared_clause", "claim": f"{M}::typo", "clause": "TYPO"}
    ]


def test_t_clause_in_a_claim_with_a_statement_must_error_the_run() -> None:
    assert errors_of_faithful(stated(typo)) == [
        {"kind": "undeclared_clause", "claim": f"{M}::typo", "clause": "TYPO"}
    ]


CAUGHT: list[BaseException] = []


def caught_typo(g: Geo, t: nmax.Run) -> None:
    _ = g
    try:
        with t.clause("TYPO"):
            pass
    except nmax.RunError as e:
        CAUGHT.append(e)
        raise


def test_a_refused_call_must_raise_a_run_error_its_cause_recorded_once() -> None:
    CAUGHT.clear()
    assert errors_of_faithful(named(caught_typo)) == [
        {"kind": "undeclared_clause", "claim": f"{M}::caught_typo", "clause": "TYPO"}
    ]
    # One per run: the faithful, two wrong worlds, the unreachable stand-in.
    assert len(CAUGHT) == 4
    assert {str(e) for e in CAUGHT} == {
        "nmax: t.clause(TYPO): the run is errored (its cause is in the claim's report)"
    }


# t.asserting.


def rethrown(g: Geo, t: nmax.Run) -> None:
    _ = g
    try:
        with t.asserting():
            raise AssertionError("one is not two")
    except AssertionError:
        raise


def swallowed(g: Geo, t: nmax.Run) -> None:
    _ = g
    try:
        with t.asserting():
            raise AssertionError("one is not two")
    except AssertionError:
        pass


def test_t_asserting_s_failure_caught_and_re_raised_must_leave_the_clause_failed_not_errored() -> (
    None
):
    run = run_of(nmax.run_claim(stated(rethrown), "fast"), FAITHFUL)
    assert rows_of(run)["errors"] == []
    assert events(run) == [("statement", "failed")]


def test_t_asserting_s_failure_swallowed_by_the_body_must_still_fail() -> None:
    report = nmax.run_claim(stated(swallowed), "fast")
    assert report.block is not None
    assert f"  faithful stand-in {world(faithful_geo)}: an assertion failure at " in report.block
    assert rows_of(run_of(report, FAITHFUL))["errors"] == []


# Assertion failure vs. error inside a clause (writer's call 9).


def plain_assert() -> None:
    exec(compile("assert 1 == 2", "<plain>", "exec"))


def unittest_equal() -> None:
    unittest.TestCase().assertEqual(1, 2)


def approx() -> None:
    measured = 1.0
    assert measured == pytest.approx(2.0)


def pytest_fail() -> NoReturn:
    pytest.fail("not there")


def did_not_raise() -> None:
    with pytest.raises(ValueError):
        pass


FAILURES = [
    pytest.param(plain_assert, "AssertionError", id="plain-assert"),
    pytest.param(unittest_equal, "AssertionError: 1 != 2", id="unittest-assertEqual"),
    pytest.param(approx, "AssertionError: assert 1.0 == 2.0 ± 2.0e-06", id="pytest-approx"),
    pytest.param(pytest_fail, "Failed: not there", id="pytest-fail"),
    pytest.param(did_not_raise, "Failed: DID NOT RAISE ValueError", id="pytest-raises"),
]


@pytest.mark.parametrize(("assertion", "cause"), FAILURES)
def test_an_assertion_failure_inside_a_clause_must_fail_the_clause(
    assertion: Callable[[], None], cause: str
) -> None:
    def body(g: Geo, t: nmax.Run) -> None:
        _ = g
        with t.clause("K"):
            assertion()
        with t.clause("J"):
            pass

    run = rows_of(run_of(nmax.run_claim(named(body), "fast"), FAITHFUL))
    assert run["errors"] == []
    assert [(e["clause"], e["outcome"]["kind"]) for e in run["events"]] == [
        ("K", "failed"),
        ("J", "passed"),
    ]
    first = failed_cause(run["events"][0])
    assert first is not None
    assert first.startswith(cause)


def test_pytest_xfail_in_a_clause_must_error_the_run() -> None:
    def body(g: Geo, t: nmax.Run) -> None:
        _ = g
        with t.clause("K"):
            pytest.xfail("not yet")

    assert errors_of_faithful(named(body)) == [
        {
            "kind": "cause",
            "text": (
                "clause K: pytest.xfail inside a run: nmax runs can't be xfailed (XFailed: not yet)"
            ),
        }
    ]


# pytest's outcomes inside a run (writer's call 10).

SKIPPED = "pytest.skip inside a run: nmax runs can't be skipped (Skipped: not today)"


def skips(g: Geo, t: nmax.Run) -> None:
    _ = (g, t)
    pytest.skip("not today")


def skips_in_a_clause(g: Geo, t: nmax.Run) -> None:
    _ = g
    with t.clause("K"):
        pytest.skip("not today")


def skips_in_t_asserting(g: Geo, t: nmax.Run) -> None:
    _ = g
    with t.asserting():
        pytest.skip("not today")


def test_pytest_skip_in_a_body_must_error_the_run() -> None:
    assert errors_of_faithful(stated(skips)) == [{"kind": "cause", "text": SKIPPED}]


def test_pytest_skip_in_a_clause_must_error_the_run() -> None:
    assert errors_of_faithful(named(skips_in_a_clause)) == [
        {"kind": "cause", "text": f"clause K: {SKIPPED}"}
    ]


def test_pytest_skip_in_t_asserting_must_error_the_run() -> None:
    assert errors_of_faithful(stated(skips_in_t_asserting)) == [
        {"kind": "cause", "text": f"t.asserting: {SKIPPED}"}
    ]


def test_pytest_importorskip_in_a_body_must_error_the_run() -> None:
    def body(g: Geo, t: nmax.Run) -> None:
        _ = (g, t, cast(object, pytest.importorskip("nmax_no_such_module")))

    [error] = errors_of_faithful(stated(body))
    assert error["kind"] == "cause"
    skipped = (
        "pytest.skip inside a run: nmax runs can't be skipped (Skipped: could not import "
        "'nmax_no_such_module'"
    )
    assert error["text"].startswith(skipped)


@nmax.stand_in(GEO)
def skipping_geo() -> Geo:
    pytest.skip("not today")


def asserts_ok(g: Geo, t: nmax.Run) -> None:
    with t.asserting():
        assert g.answer("a") == "OK"


def test_pytest_skip_in_a_factory_must_leave_no_row() -> None:
    report = nmax.run_claim(stated(asserts_ok, faithful=[skipping_geo]), "fast")
    skipping: RunFaithful = {"kind": "faithful", "world": world(skipping_geo)}
    run = run_of(report, skipping)
    assert run["result"] == {
        "kind": "no_row",
        "reason": {"kind": "factory_failed", "message": SKIPPED},
    }
    assert not report.green


def exits(g: Geo, t: nmax.Run) -> None:
    _ = (g, t)
    pytest.exit("stop the session")


def interrupted(g: Geo, t: nmax.Run) -> None:
    _ = (g, t)
    raise KeyboardInterrupt


def leaves(g: Geo, t: nmax.Run) -> None:
    _ = (g, t)
    raise SystemExit(3)


ENDINGS = [
    pytest.param(exits, pytest.exit.Exception, id="pytest-exit"),
    pytest.param(interrupted, KeyboardInterrupt, id="KeyboardInterrupt"),
    pytest.param(leaves, SystemExit, id="SystemExit"),
]


@pytest.mark.parametrize(("body", "cls"), ENDINGS)
def test_what_ends_the_session_must_propagate_after_the_teardown(
    body: Body, cls: type[BaseException]
) -> None:
    torn: list[str] = []

    @nmax.stand_in(GEO)
    def torn_geo() -> Iterator[Geo]:
        yield toy("OK", "ZERO_RESULTS")
        torn.append("torn down")

    with pytest.raises(cls):
        _ = nmax.run_claim(stated(body, faithful=[torn_geo]), "fast")
    assert torn == ["torn down"]


@pytest.mark.parametrize(("body", "cls"), ENDINGS)
def test_what_ends_the_session_must_still_propagate_when_the_teardown_raises_noting_it(
    body: Body, cls: type[BaseException]
) -> None:
    @nmax.stand_in(GEO)
    def stuck_geo() -> Iterator[Geo]:
        yield toy("OK", "ZERO_RESULTS")
        raise RuntimeError("stuck")

    with pytest.raises(BaseException) as raised:
        _ = nmax.run_claim(stated(body, faithful=[stuck_geo]), "fast")
    assert type(raised.value) is cls
    # `__notes__` is 3.11's (PEP 678); the checkers target 3.10.
    assert cast(object, getattr(raised.value, "__notes__", None)) == [
        "nmax: the teardown of `stuck_geo` also raised RuntimeError: stuck"
    ]


# Raised outside a clause.


class Unshowable(Exception):
    def __str__(self) -> str:  # pyright: ignore[reportImplicitOverride]
        raise RuntimeError("no str")

    def __repr__(self) -> str:  # pyright: ignore[reportImplicitOverride]
        return "Unshowable()"


OUTSIDE = [
    pytest.param(ValueError("boom"), "ValueError: boom", id="with-a-message"),
    pytest.param(ValueError(), "ValueError", id="without-a-message"),
    pytest.param(Unshowable(), "Unshowable: Unshowable()", id="str-raises"),
    pytest.param(pytest.fail.Exception("outside"), "Failed: outside", id="pytest-fail"),
]


@pytest.mark.parametrize(("raised", "message"), OUTSIDE)
def test_an_exception_outside_a_clause_must_error_the_run_with_its_cause(
    raised: BaseException, message: str
) -> None:
    def body(g: Geo, t: nmax.Run) -> None:
        _ = (g, t)
        raise raised

    report = nmax.run_claim(stated(body), "fast")
    assert rows_of(run_of(report, FAITHFUL)) == {
        "kind": "rows",
        "events": [],
        "errors": [{"kind": "threw", "message": message}],
    }
    assert report.block is not None
    assert f"    raised: {message}" in report.block


# Sealing.

KEPT: list[nmax.Run] = []
MISUSE: list[str] = []


def kept_handle(g: Geo, t: nmax.Run) -> None:
    if not KEPT:
        KEPT.append(t)
    else:
        try:
            with KEPT[0].clause("K"):
                pass
        except nmax.RunError as e:
            MISUSE.append(str(e))
        try:
            with KEPT[0].asserting():
                pass
        except nmax.RunError as e:
            MISUSE.append(str(e))
    with t.clause("K"):
        assert g.answer("a") == "OK"
    with t.clause("J"):
        assert g.answer("nowhere") == "ZERO_RESULTS"


def test_a_handle_from_an_ended_run_must_be_refused_and_write_nothing() -> None:
    KEPT.clear()
    MISUSE.clear()
    report = nmax.run_claim(named(kept_handle), "fast")
    assert len(MISUSE) == 6
    assert set(MISUSE) == {
        "nmax: clause K asserted after its run ended",
        "nmax: t.asserting asserted after its run ended",
    }
    assert events(run_of(report, wrong(always_zero))) == [("K", "failed"), ("J", "passed")]
    assert rows_of(run_of(report, wrong(always_zero)))["errors"] == []


# Marking is per run.

SHARED = TypeError("cached")


def throws_shared(g: Geo, t: nmax.Run) -> None:
    with t.clause("K") as k:
        assert g.answer("a") == "OK"
    if not k.passed:
        return
    try:
        with t.clause("J"):
            raise SHARED
    except TypeError:
        pass


def test_one_exception_raised_in_two_runs_and_two_claims_must_be_recorded_in_each() -> None:
    cause: Errored = {
        "kind": "cause",
        "text": "clause J: the assertion raised TypeError: cached, not an assertion failure",
    }
    for _ in range(2):
        report = nmax.run_claim(named(throws_shared, needs={"J": ["K"]}), "fast")
        assert not report.green
        assert rows_of(run_of(report, FAITHFUL))["errors"] == [cause]
        assert rows_of(run_of(report, wrong(always_ok)))["errors"] == [cause]


# The unreachable stand-in, factories and teardown.


def with_unreachable(unreachable: Callable[[], object]) -> nmax.Claim[object]:
    subject = nmax.subject(
        about="toy:geo", real=lambda: toy("OK", "ZERO_RESULTS"), unreachable=unreachable
    )

    @nmax.stand_in(subject)
    def faithful_geo() -> Geo:
        return toy("OK", "ZERO_RESULTS")

    @nmax.stand_in(subject)
    def always_zero() -> Geo:
        return toy("ZERO_RESULTS", "ZERO_RESULTS")

    def answers_ok(g: Geo, t: nmax.Run) -> None:
        answer = g.answer("a")
        with t.asserting():
            assert answer == "OK"

    return make(answers_ok, subject, statement="s", faithful=[faithful_geo], fails_if=[always_zero])


def test_an_unreachable_stand_in_that_errors_or_fails_must_be_green_and_one_passing_red() -> None:
    assert nmax.run_claim(with_unreachable(Down), "fast").green
    assert nmax.run_claim(with_unreachable(lambda: toy("ZERO", "ZERO")), "fast").green
    passes = nmax.run_claim(with_unreachable(lambda: toy("OK", "ZERO_RESULTS")), "fast")
    assert not passes.green
    assert passes.message is not None
    assert (
        "unreachable stand-in of toy:geo: needs an assertion failure or an error, got a pass"
        in passes.message
    )


def no_stub_today() -> Geo:
    raise ValueError("no stub today")


def never_yields() -> Iterator[Geo]:
    yield from ()


def stuck() -> Iterator[Down]:
    yield Down()
    raise RuntimeError("stuck")


def yields_twice() -> Iterator[Down]:
    yield Down()
    yield Down()


def test_an_unreachable_factory_raising_must_leave_no_row_with_its_place() -> None:
    report = nmax.run_claim(with_unreachable(no_stub_today), "fast")
    assert run_of(report, UNREACHABLE)["result"] == {
        "kind": "no_row",
        "reason": {"kind": "factory_failed", "message": "ValueError: no stub today"},
    }
    assert not report.green
    assert report.block is not None
    assert f"  unreachable stand-in of toy:geo: didn't run at {FILE}:" in report.block
    assert "    factory failed: ValueError: no stub today" in report.block


def test_a_generator_factory_never_yielding_must_leave_no_row() -> None:
    report = nmax.run_claim(with_unreachable(never_yields), "fast")
    assert run_of(report, UNREACHABLE)["result"] == {
        "kind": "no_row",
        "reason": {
            "kind": "factory_failed",
            "message": (
                "RuntimeError: nmax: the factory `never_yields` returned without "
                "yielding: a generator factory yields its value once"
            ),
        },
    }


def test_a_teardown_raising_must_spoil_the_run() -> None:
    report = nmax.run_claim(with_unreachable(stuck), "fast")
    assert run_of(report, UNREACHABLE)["dispose"] == {
        "kind": "threw",
        "message": "RuntimeError: stuck",
    }
    assert not report.green
    assert report.block is not None
    assert (
        "    raised: ConnectionError: connection refused: a; then teardown raised: "
        "RuntimeError: stuck"
    ) in report.block


def test_a_generator_factory_yielding_twice_must_spoil_the_run() -> None:
    report = nmax.run_claim(with_unreachable(yields_twice), "fast")
    assert run_of(report, UNREACHABLE)["dispose"] == {
        "kind": "threw",
        "message": (
            "RuntimeError: nmax: the factory `yields_twice` yielded twice: a factory "
            "yields its value once"
        ),
    }


def test_each_run_must_get_a_fresh_value_torn_down_after_its_body() -> None:
    log: list[str] = []
    subject = nmax.subject(about="toy:geo", real=lambda: toy("OK", "Z"), unreachable=Down)

    @nmax.stand_in(subject)
    def logged_faithful() -> Iterator[Geo]:
        log.append("made faithful")
        yield toy("OK", "Z")
        log.append("torn faithful")

    @nmax.stand_in(subject)
    def logged_zero() -> Iterator[Geo]:
        log.append("made zero")
        yield toy("Z", "Z")
        log.append("torn zero")

    def body(g: Geo, t: nmax.Run) -> None:
        log.append(f"body {g.answer('a')}")
        with t.asserting():
            assert g.answer("a") == "OK"

    claim = make(body, subject, statement="s", faithful=[logged_faithful], fails_if=[logged_zero])
    announced: list[str] = []
    assert nmax.run_claim(claim, "fast", announce=announced.append).green
    assert log == [
        "made faithful",
        "body OK",
        "torn faithful",
        "made zero",
        "body Z",
        "torn zero",
    ]
    assert announced == [
        f"nmax: {M}::body: faithful stand-in {M}::logged_faithful",
        f"nmax: {M}::body: wrong-world stand-in {M}::logged_zero",
        f"nmax: {M}::body: unreachable stand-in of toy:geo",
    ]


# Backtraces, validation, tiers.


def strict_number(text: str) -> int:
    return refuse(text) if not text.isdigit() else int(text)


def refuse(text: str) -> NoReturn:
    raise TypeError(f"not a number: {text}")


def crashes_in_a_helper(g: Geo, t: nmax.Run) -> None:
    answer = g.answer("a")
    with t.asserting():
        assert strict_number(answer) == 1


def test_a_red_run_that_crashed_in_a_helper_must_show_the_frames_outside_nmax() -> None:
    report = nmax.run_claim(stated(crashes_in_a_helper), "fast")
    assert not report.green
    assert report.block is not None
    lines = report.block.splitlines()
    start = [
        i
        for i, line in enumerate(lines)
        if line.startswith(f"  faithful stand-in {world(faithful_geo)}: an error at {FILE}:")
    ]
    assert len(start) == 1, report.block
    assert lines[start[0] + 1] == (
        "    t.asserting: the assertion raised TypeError: not a number: OK, not an assertion "
        "failure"
    )
    trace = list(takewhile(lambda line: line.startswith("      at "), lines[start[0] + 2 :]))
    assert [re.sub(r":\d+\)$", ")", line) for line in trace[:3]] == [
        f"      at refuse ({FILE})",
        f"      at strict_number ({FILE})",
        f"      at crashes_in_a_helper ({FILE})",
    ]
    assert len(trace) == 3


def refuse_hiding_locally(text: str) -> NoReturn:
    __tracebackhide__ = True
    raise TypeError(f"not a number: {text}")


# pytest also reads `__tracebackhide__` from a frame's globals: a module hiding all its frames.
HIDING_MODULE: dict[str, object] = {"__name__": "hiding_helpers", "__tracebackhide__": True}
exec(
    compile(
        'def refuse(text):\n    raise TypeError(f"not a number: {text}")\n', "<hiding>", "exec"
    ),
    HIDING_MODULE,
)
refuse_hiding_globally = cast(Callable[[str], NoReturn], HIDING_MODULE["refuse"])

HIDERS = [
    pytest.param(refuse_hiding_locally, id="locals"),
    pytest.param(refuse_hiding_globally, id="globals"),
]


@pytest.mark.parametrize("hider", HIDERS)
def test_a_frame_hidden_by_tracebackhide_must_be_left_out_of_the_backtrace(
    hider: Callable[[str], NoReturn],
) -> None:
    def crashes_in_a_hidden_helper(g: Geo, t: nmax.Run) -> None:
        answer = g.answer("a")
        with t.asserting():
            hider(answer)

    report = nmax.run_claim(stated(crashes_in_a_hidden_helper), "fast")
    assert report.block is not None
    lines = report.block.splitlines()
    starts = [i for i, line in enumerate(lines) if line.startswith("    t.asserting: ")]
    assert starts, report.block
    traces = [
        [
            re.sub(r":\d+\)$", ")", line)
            for line in takewhile(lambda line: line.startswith("      at "), lines[i + 1 :])
        ]
        for i in starts
    ]
    assert traces == [[f"      at crashes_in_a_hidden_helper ({FILE})"]] * len(starts)


def test_an_invalid_neighbourhood_must_be_red_with_the_header_and_run_nothing() -> None:
    report = nmax.run_claim(stated(asserts_ok, fails_if=[faithful_geo]), "fast")
    assert not report.green
    assert report.runs == ()
    assert report.message is not None
    assert report.message.startswith("s\n  scope: a toy geocoder in this process: no network\n")
