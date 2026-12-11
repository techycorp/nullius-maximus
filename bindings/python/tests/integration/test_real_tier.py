"""The real tier in process (`nmax.run_claim(c, "real")`, the counterpart of
bindings/node/ts/tests/integration/real-tier.test.ts): one real value; the control, the real run,
each perturbation (its factory on the real value, the body, its own teardown), the in-process
stand-ins, in `plan`'s order; `real()` failing; a failing control; the real value's teardown
spoiling only the runs that used it. Claims are made through `_declare`, which registers nothing, so
they can be made inside tests.

An escaped pytest outcome fails a test here through the suite's guard (tests/conftest.py).

Reds (the plan's PY6), each a patch of `nmax/_real.py` applied and reverted: perturbations run
before the control; `real()`'s failure read as a value; `real_skip` ignored; the real value's
teardown spoiling every row; the refusal of a perturbation returning the real value removed;
no teardown of the real value when the session ends."""

import re
from collections.abc import Callable, Iterator
from dataclasses import dataclass
from typing import cast

import pytest

import nmax
from nmax import _declare
from nmax._dto import RunId

M = __name__
FILE = "tests/integration/test_real_tier.py"
PLACE = rf"{re.escape(FILE)}:\d+"


@dataclass(frozen=True)
class Svc:
    status: int
    reply: str
    name: str = "svc"


@dataclass
class Session:
    token: str


def equal(got: object, want: object) -> None:
    """An assertion failure naming both values, placed at the caller's line."""
    __tracebackhide__ = True
    if got != want:
        raise AssertionError(f"expected {want!r}, got {got!r}")


def torn_down(log: list[str], value: Svc, boom: bool = False) -> Iterator[Svc]:
    """Yields `value`; its teardown logs, then raises when `boom`."""
    yield value
    log.append(f"teardown {value.name}")
    if boom:
        raise RuntimeError(f"boom on teardown of {value.name}")


def subject(real: Callable[[], object]) -> nmax.Subject[object]:
    return _declare.subject({"about": "toy:svc", "real": real, "unreachable": lambda: Svc(503, "")})


def stand_in(s: nmax.Subject[object], factory: Callable[[], object]) -> nmax.StandIn[object]:
    return _declare.stand_in(s, factory, {})


def perturbation(s: nmax.Subject[object], factory: object) -> nmax.Perturbation[object]:
    return _declare.perturbation(s, factory, {})


def claim(s: nmax.Subject[object], body: object, **options: object) -> nmax.Claim[object]:
    common: dict[str, object] = {
        "scope": "a toy service in this test process",
        "version": "any",
        "control": None,
    }
    return _declare.claim(s, body, common | options, M)


def status_body(v: Svc, t: nmax.Run) -> None:
    with t.asserting():
        equal(v.status, 200)


def two_body(v: Svc, t: nmax.Run) -> None:
    with t.clause("A"):
        equal(v.status, 200)
    with t.clause("B"):
        equal(v.reply, "hi")


CLAUSES = {"A": "the status is 200", "B": "the reply is hi"}

SVC = subject(lambda: Svc(200, "hi", "real"))


def ok() -> Svc:
    return Svc(200, "hi")


def reply_no() -> Svc:
    return Svc(200, "no")


OK = stand_in(SVC, ok)
REPLY_NO = stand_in(SVC, reply_no)


def two_clauses(a: list[object], s: nmax.Subject[object] = SVC) -> nmax.Claim[object]:
    """A claim of clauses A and B over `s`: A's wrong worlds as given, B's `REPLY_NO`."""
    return claim(s, two_body, clauses=CLAUSES, faithful=[OK], fails_if={"A": a, "B": [REPLY_NO]})


def reasons(message: str | None) -> list[str]:
    """A red claim's reasons: the lines after "the claim's evidence doesn't hold:", up to the
    block."""
    assert message is not None
    lines = message.splitlines()
    heading = "the claim's evidence doesn't hold:"
    assert heading in lines, message
    after = lines[lines.index(heading) + 1 :]
    return [line for i, line in enumerate(after) if all(x.startswith("  ") for x in after[: i + 1])]


def pid(name: str) -> str:
    return f"{M}::{name}"


# Perturbations.


def test_a_perturbation_breaking_only_its_clause_must_be_real_green_and_fast_green() -> None:
    def status_500(real: Svc) -> Svc:
        return Svc(500, real.reply, "status_500")

    c = two_clauses([perturbation(SVC, status_500)])
    assert nmax.run_claim(c, "fast").green
    report = nmax.run_claim(c, "real")
    assert report.message is None
    assert report.green
    runs: list[RunId] = [
        {"kind": "real"},
        {"kind": "perturbation", "perturbation": pid("status_500")},
    ]
    assert [r["run"] for r in report.runs] == runs


def test_a_perturbation_that_changes_nothing_must_be_red_and_the_real_value_torn_down_once() -> (
    None
):
    log: list[str] = []

    def real() -> Iterator[Svc]:
        yield from torn_down(log, Svc(200, "hi", "real"))

    s = subject(real)

    def same(r: Svc) -> Svc:
        return Svc(r.status, r.reply, "same")

    c = claim(
        s,
        two_body,
        clauses=CLAUSES,
        faithful=[stand_in(s, ok)],
        fails_if={"A": [perturbation(s, same)], "B": [stand_in(s, reply_no)]},
    )
    report = nmax.run_claim(c, "real")
    assert not report.green
    assert reasons(report.message) == [
        (
            f"  perturbation {pid('same')} in the claim's process, clause A: needs an assertion "
            "failure, got a pass"
        )
    ]
    assert log == ["teardown real"]


def test_a_perturbation_returning_the_real_value_itself_must_be_refused() -> None:
    s = subject(lambda: Session("valid"))

    def valid() -> Session:
        return Session("valid")

    def expired(r: Session) -> Session:
        r.token = "expired"
        return r

    def noop_copy(r: Session) -> Session:
        return Session(r.token)

    def body(v: Session, t: nmax.Run) -> None:
        with t.asserting():
            equal(v.token, "valid")

    c = claim(
        s,
        body,
        statement="the token is valid",
        faithful=[stand_in(s, valid)],
        fails_if=[perturbation(s, expired), perturbation(s, noop_copy)],
    )
    report = nmax.run_claim(c, "real")
    # Without the refusal this claim is green: `expired` fails on the real value it mutated, and
    # so does `noop_copy`, which copies the mutated value.
    assert not report.green
    assert reasons(report.message) == [
        (
            f"  perturbation {pid('expired')} in the claim's process: needs an assertion failure, "
            f"didn't run (factory failed: perturbation {pid('expired')} returned the real value "
            "itself; a perturbation must return a new value)"
        ),
    ]


def environment_claim(real: object) -> nmax.Claim[object]:
    """A claim whose perturbation changes the environment (the network goes down) and yields the
    real value it was given, unchanged: a review's repro, a URL, among other values."""
    network = {"up": True}
    s = subject(lambda: real)

    def same() -> object:
        return real

    def offline(r: object) -> Iterator[object]:
        network["up"] = False
        try:
            yield r
        finally:
            network["up"] = True

    def body(_v: object, t: nmax.Run) -> None:
        with t.asserting():
            equal(network["up"], True)

    return claim(
        s,
        body,
        statement="the service answers",
        faithful=[stand_in(s, same)],
        fails_if=[perturbation(s, offline)],
    )


IMMUTABLE = [
    pytest.param("https://example.test/api", id="url"),
    pytest.param(None, id="none"),
    pytest.param(200, id="small-int"),
    pytest.param(True, id="bool"),
    pytest.param(2.5, id="float"),
    pytest.param(1j, id="complex"),
    pytest.param(b"payload", id="bytes"),
    pytest.param(("https://example.test/api", 443), id="tuple-of-immutables"),
    pytest.param(frozenset({"a", "b"}), id="frozenset-of-immutables"),
]


@pytest.mark.parametrize("real", IMMUTABLE)
def test_a_perturbation_yielding_an_immutable_real_value_unchanged_must_run(real: object) -> None:
    report = nmax.run_claim(environment_claim(real), "real")
    assert report.message is None
    assert report.green


class Tagged(str):
    """A `str` whose instances carry a `__dict__`, so they can be mutated."""


MUTABLE = [
    pytest.param(("https://example.test/api", ["header"]), id="tuple-holding-a-list"),
    pytest.param(("a", ("b", {"k": "v"})), id="nested-tuple-holding-a-dict"),
    pytest.param(Tagged("https://example.test/api"), id="str-subclass"),
]


@pytest.mark.parametrize("real", MUTABLE)
def test_a_perturbation_returning_a_real_value_that_can_be_mutated_must_be_refused(
    real: object,
) -> None:
    report = nmax.run_claim(environment_claim(real), "real")
    assert not report.green
    assert reasons(report.message) == [
        (
            f"  perturbation {pid('offline')} in the claim's process: needs an assertion failure, "
            f"didn't run (factory failed: perturbation {pid('offline')} returned the real value "
            "itself; a perturbation must return a new value)"
        ),
    ]


def test_a_perturbation_breaking_both_clauses_must_be_red_naming_the_other_clause() -> None:
    def all_down(_r: Svc) -> Svc:
        return Svc(500, "no", "all_down")

    report = nmax.run_claim(two_clauses([perturbation(SVC, all_down)]), "real")
    assert not report.green
    [reason] = reasons(report.message)
    assert re.fullmatch(
        (
            rf"  perturbation {re.escape(pid('all_down'))} in the claim's process "
            r"\(for clause A\), clause B: needs a pass, got an assertion failure "
            rf"\(AssertionError: expected 'hi', got 'no'\) at {PLACE}"
        ),
        reason,
    ), reason


def test_a_perturbation_s_factory_that_raises_must_leave_no_row_red_with_its_cause() -> None:
    def refused(_r: Svc) -> Svc:
        raise ConnectionError("no second instance")

    report = nmax.run_claim(two_clauses([perturbation(SVC, refused)]), "real")
    assert not report.green
    [reason] = reasons(report.message)
    assert re.fullmatch(
        (
            rf"  perturbation {re.escape(pid('refused'))} in the claim's process: needs an "
            r"assertion failure, didn't run \(factory failed: ConnectionError: no second "
            rf"instance\) at {PLACE}"
        ),
        reason,
    ), reason


def test_a_perturbed_value_whose_teardown_raises_must_leave_no_row_its_cause_after_the_run_s() -> (
    None
):
    log: list[str] = []

    def armed(r: Svc) -> Iterator[Svc]:
        yield from torn_down(log, Svc(500, r.reply, "armed"), boom=True)

    c = claim(
        SVC,
        status_body,
        statement="the status is 200",
        faithful=[OK],
        fails_if=[perturbation(SVC, armed)],
    )
    report = nmax.run_claim(c, "real")
    assert not report.green
    [reason] = reasons(report.message)
    assert re.fullmatch(
        (
            rf"  perturbation {re.escape(pid('armed'))} in the claim's process: needs an assertion "
            r"failure, didn't run \(AssertionError: expected 200, got 500; then teardown raised: "
            rf"RuntimeError: boom on teardown of armed\) at {PLACE}"
        ),
        reason,
    ), reason
    assert log == ["teardown armed"]


def test_the_real_value_s_teardown_raising_must_spoil_only_the_control_and_real_rows() -> None:
    log: list[str] = []

    def real() -> Iterator[Svc]:
        yield from torn_down(log, Svc(200, "hi", "real"), boom=True)

    s = subject(real)
    good = stand_in(s, ok)

    def down() -> Svc:
        return Svc(500, "hi")

    def status_500(r: Svc) -> Svc:
        return Svc(500, r.reply, "status_500")

    def status_known(v: Svc, t: nmax.Run) -> None:
        status_body(v, t)

    control = claim(
        s,
        status_known,
        statement="the status is 200",
        faithful=[good],
        fails_if=[stand_in(s, down)],
    )
    c = claim(
        s,
        status_body,
        statement="the status is 200",
        control=control,
        faithful=[good],
        fails_if=[perturbation(s, status_500)],
    )
    report = nmax.run_claim(c, "real")
    assert not report.green
    got = reasons(report.message)
    assert len(got) == 2, got
    spoiled = r"didn't run \(teardown raised: RuntimeError: boom on teardown of real\)"
    assert re.fullmatch(
        rf"  control {re.escape(control.id)}: needs a pass, {spoiled} at {PLACE}", got[0]
    ), got[0]
    assert re.fullmatch(rf"  the real system: needs a pass, {spoiled} at {PLACE}", got[1]), got[1]
    assert report.block is not None
    assert (
        f"  perturbation {pid('status_500')} in the claim's process: an assertion failure"
        in report.block
    )
    assert log == ["teardown real"]


def test_the_fast_tier_must_never_make_a_perturbation_s_value_and_the_real_tier_once() -> None:
    made: list[str] = []

    def counted_500(r: Svc) -> Svc:
        made.append(r.name)
        return Svc(500, r.reply, "counted_500")

    c = two_clauses([perturbation(SVC, counted_500)])
    assert nmax.run_claim(c, "fast").green
    assert made == []
    assert nmax.run_claim(c, "real").green
    assert made == ["real"]


# The real value.


def test_real_failing_must_give_the_real_run_its_cause_and_skip_what_needs_its_value() -> None:
    made: list[str] = []

    def offline() -> Svc:
        raise ConnectionError("offline")

    s = subject(offline)

    def status_500(r: Svc) -> Svc:
        made.append("status_500")
        return Svc(500, r.reply)

    def down() -> Svc:
        made.append("down")
        return Svc(500, "hi")

    c = claim(
        s,
        status_body,
        statement="the status is 200",
        faithful=[],
        fails_if=[perturbation(s, status_500), stand_in(s, down)],
    )
    announced: list[str] = []
    report = nmax.run_claim(c, "real", announce=announced.append)
    assert not report.green
    got = reasons(report.message)
    assert len(got) == 3, got
    assert re.fullmatch(
        (
            rf"  the real system: needs a pass, didn't run \(real\(\) failed: ConnectionError: "
            rf"offline\) at {PLACE}"
        ),
        got[0],
    ), got[0]
    assert got[1:] == [
        (
            f"  perturbation {pid('status_500')} in the claim's process: needs an assertion "
            "failure, didn't run (skipped: real() made no value)"
        ),
        (
            f"  wrong-world stand-in {pid('down')} in the claim's process: needs an assertion "
            "failure, didn't run (skipped: real() made no value)"
        ),
    ]
    assert made == []
    assert announced == []


def test_pytest_skip_in_real_must_fail_the_real_run_not_skip_it() -> None:
    def skipping() -> Svc:
        pytest.skip("no credentials")

    s = subject(skipping)

    def status_500(r: Svc) -> Svc:
        return Svc(500, r.reply)

    c = claim(
        s,
        status_body,
        statement="the status is 200",
        faithful=[],
        fails_if=[perturbation(s, status_500)],
    )
    report = nmax.run_claim(c, "real")
    assert not report.green
    got = reasons(report.message)
    assert len(got) == 2, got
    skipped = (
        "  the real system: needs a pass, didn't run (real() failed: pytest.skip inside a "
        "run: nmax runs can't be skipped (Skipped: no credentials))"
    )
    assert got[0].startswith(skipped), got


def test_the_probe_then_the_control_real_run_perturbations_and_in_process_runs_must_share_one_real_value() -> (  # noqa: E501
    None
):
    log: list[str] = []

    def real() -> Iterator[Svc]:
        log.append("make real")
        yield from torn_down(log, Svc(200, "hi", "real"))

    def probe(v: Svc) -> str:
        log.append(f"probe on {v.name}")
        return "1.0.0"

    s = _declare.subject(
        {
            "about": "toy:svc",
            "real": real,
            "unreachable": lambda: Svc(503, ""),
            "version_probe": probe,
        }
    )

    def kok() -> Svc:
        return Svc(200, "hi")

    def kdown() -> Svc:
        return Svc(500, "hi")

    def control_body(v: Svc, t: nmax.Run) -> None:
        log.append(f"control on {v.name}")
        status_body(v, t)

    control = claim(
        s,
        control_body,
        statement="the status is 200",
        faithful=[stand_in(s, kok)],
        fails_if=[stand_in(s, kdown)],
    )

    def first(r: Svc) -> Iterator[Svc]:
        log.append(f"make first from {r.name}")
        yield from torn_down(log, Svc(500, "hi", "first"))

    def second(r: Svc) -> Iterator[Svc]:
        log.append(f"make second from {r.name}")
        yield from torn_down(log, Svc(501, "hi", "second"))

    def wrong() -> Iterator[Svc]:
        log.append("make wrong")
        yield from torn_down(log, Svc(502, "hi", "wrong"))

    def body(v: Svc, t: nmax.Run) -> None:
        log.append(f"claim on {v.name}")
        status_body(v, t)

    p_first = perturbation(s, first)
    c = claim(
        s,
        body,
        statement="the status is 200",
        control=control,
        faithful=[],
        fails_if=[p_first, stand_in(s, wrong), perturbation(s, second), p_first],
    )
    report = nmax.run_claim(c, "real")
    assert report.message is None
    assert report.green
    assert log == [
        "make real",
        "probe on real",
        "control on real",
        "claim on real",
        "make first from real",
        "claim on first",
        "teardown first",
        "make second from real",
        "claim on second",
        "teardown second",
        "make wrong",
        "claim on wrong",
        "teardown wrong",
        "teardown real",
    ]


def test_a_failing_control_must_skip_the_real_run_and_still_run_the_others() -> None:
    log: list[str] = []
    s = subject(lambda: Svc(500, "hi", "real"))

    def kok() -> Svc:
        return Svc(200, "hi")

    def kdown() -> Svc:
        return Svc(500, "hi")

    control = claim(
        s,
        status_body,
        statement="the status is 200",
        faithful=[stand_in(s, kok)],
        fails_if=[stand_in(s, kdown)],
    )

    def reply_off(r: Svc) -> Svc:
        return Svc(r.status, "no", "reply_off")

    def silent() -> Svc:
        return Svc(200, "", "silent")

    def body(v: Svc, t: nmax.Run) -> None:
        log.append(f"claim on {v.name}")
        with t.asserting():
            equal(v.reply, "hi")

    c = claim(
        s,
        body,
        statement="the reply is hi",
        control=control,
        faithful=[],
        fails_if=[perturbation(s, reply_off), stand_in(s, silent)],
    )
    report = nmax.run_claim(c, "real")
    assert not report.green
    got = reasons(report.message)
    assert len(got) == 2, got
    assert re.fullmatch(
        (
            rf"  control {re.escape(control.id)}: needs a pass, got an assertion failure "
            rf"\(AssertionError: expected 200, got 500\) at {PLACE}"
        ),
        got[0],
    ), got[0]
    assert got[1] == "  the real system: needs a pass, didn't run (skipped: the control failed)"
    assert log == ["claim on reply_off", "claim on silent"]


def test_what_ends_the_session_must_tear_the_real_value_down_and_propagate() -> None:
    log: list[str] = []

    def real() -> Iterator[Svc]:
        yield from torn_down(log, Svc(200, "hi", "real"))

    s = subject(real)

    def status_500(r: Svc) -> Svc:
        return Svc(500, r.reply, "status_500")

    def body(v: Svc, _t: nmax.Run) -> None:
        log.append(f"claim on {v.name}")
        raise KeyboardInterrupt

    c = claim(
        s,
        body,
        statement="the status is 200",
        faithful=[stand_in(s, ok)],
        fails_if=[perturbation(s, status_500)],
    )
    with pytest.raises(KeyboardInterrupt):
        _ = nmax.run_claim(c, "real")
    assert log == ["claim on real", "teardown real"]


def test_what_ends_the_session_in_real_must_propagate_and_run_nothing() -> None:
    log: list[str] = []

    def interrupted() -> Svc:
        raise KeyboardInterrupt

    s = subject(interrupted)

    def status_500(r: Svc) -> Svc:
        log.append("status_500")
        return Svc(500, r.reply)

    c = claim(
        s,
        status_body,
        statement="the status is 200",
        faithful=[stand_in(s, ok)],
        fails_if=[perturbation(s, status_500)],
    )
    with pytest.raises(KeyboardInterrupt):
        _ = nmax.run_claim(c, "real")
    assert log == []


def interrupt(_v: object, _t: nmax.Run) -> None:
    raise KeyboardInterrupt


def interrupting_probe(_v: object) -> str:
    raise KeyboardInterrupt


ENDED_IN = [
    pytest.param(interrupt, None, id="the-body"),
    pytest.param(status_body, interrupting_probe, id="the-probe"),
]


@pytest.mark.parametrize(("body", "probe"), ENDED_IN)
def test_what_ends_the_session_must_win_over_the_real_value_s_teardown_error_noting_it(
    body: object, probe: Callable[[object], str] | None
) -> None:
    def stuck_real() -> Iterator[Svc]:
        yield Svc(200, "hi", "real")
        raise RuntimeError("stuck")

    s = _declare.subject(
        {
            "about": "toy:svc",
            "real": stuck_real,
            "unreachable": lambda: Svc(503, ""),
            "version_probe": probe,
        }
    )

    def status_500(r: Svc) -> Svc:
        return Svc(500, r.reply, "status_500")

    c = claim(
        s,
        body,
        statement="the status is 200",
        faithful=[stand_in(s, ok)],
        fails_if=[perturbation(s, status_500)],
    )
    with pytest.raises(BaseException) as raised:
        _ = nmax.run_claim(c, "real")
    assert type(raised.value) is KeyboardInterrupt
    # `__notes__` is 3.11's (PEP 678); the checkers target 3.10.
    assert cast(object, getattr(raised.value, "__notes__", None)) == [
        "nmax: the teardown of `stuck_real` also raised RuntimeError: stuck"
    ]


def test_pytest_skip_in_the_real_value_s_teardown_must_spoil_the_control_and_real_rows() -> None:
    def real() -> Iterator[Svc]:
        yield Svc(200, "hi", "real")
        pytest.skip("teardown skipped")

    s = subject(real)
    good = stand_in(s, ok)

    def down() -> Svc:
        return Svc(500, "hi")

    def status_500(r: Svc) -> Svc:
        return Svc(500, r.reply, "status_500")

    def status_known(v: Svc, t: nmax.Run) -> None:
        status_body(v, t)

    control = claim(
        s,
        status_known,
        statement="the status is 200",
        faithful=[good],
        fails_if=[stand_in(s, down)],
    )
    c = claim(
        s,
        status_body,
        statement="the status is 200",
        control=control,
        faithful=[good],
        fails_if=[perturbation(s, status_500)],
    )
    report = nmax.run_claim(c, "real")
    assert not report.green
    got = reasons(report.message)
    assert len(got) == 2, got
    spoiled = (
        r"didn't run \(teardown raised: pytest\.skip inside a run: nmax runs can't be skipped "
        r"\(Skipped: teardown skipped\)\)"
    )
    assert re.fullmatch(
        rf"  control {re.escape(control.id)}: needs a pass, {spoiled} at {PLACE}", got[0]
    ), got[0]
    assert re.fullmatch(rf"  the real system: needs a pass, {spoiled} at {PLACE}", got[1]), got[1]
