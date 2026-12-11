"""Strict mode's allowance (the plan's "Strict mode on `responses`", PY8), in process: a stand-in's
factory may register stubs up to its first `yield`, and nothing else may: not the value after
the `yield`, not a thread the factory starts, not a context copied or a task created in the
factory and run after it, not the subject's `real`, not a perturbation
(Decision 37: the real subject set up differently). The subject's `unreachable` is a stand-in
(the unreachable stand-in) and may. `responses`' own re-add after an `OrderedRegistry` mismatch
isn't refused. Inside a clause, a refusal errors the run; an assertion failure there fails the
clause. Removing, resetting and `add_passthru` are never refused."""

import asyncio
import contextvars
import threading
from collections.abc import Iterator

import pytest
import requests
import responses
from responses.registries import FirstMatchRegistry, OrderedRegistry
from strict_refusals import refused, taken  # pyright: ignore[reportImplicitRelativeImport]

import nmax
from nmax import StrictModeError, _declare, _strict, _strict_check
from nmax._dto import Errored, ResultRows, RunId
from nmax._dto import Run as RunRecord

M = __name__
FILE = "tests/integration/test_strict_allowance.py"
URL = "http://geo.invalid/where"
OTHER = "http://geo.invalid/elsewhere"


def refusal(line: int) -> str:
    return (
        f"nmax: strict mode refused a responses stub registered at {FILE}:{line}, outside a "
        "stand-in's factory: install it in a stand-in's factory (`@nmax.stand_in`), or an "
        "own-code stand-in's (`@nmax.own_code_stand_in`) for our own code"
    )


def line_of(marker: str) -> int:
    """The line of this file ending `# marker: <marker>`, found exactly once."""
    with open(FILE, encoding="utf-8") as f:
        lines = [i for i, line in enumerate(f, 1) if line.rstrip().endswith(f"# marker: {marker}")]
    assert len(lines) == 1, (marker, lines)
    return lines[0]


def quiet_mock(registry: type[FirstMatchRegistry] = FirstMatchRegistry) -> responses.RequestsMock:
    return responses.RequestsMock(assert_all_requests_are_fired=False, registry=registry)


# A geocoder over HTTP, its value the mock answering for it.
MOCKED = nmax.subject(about="toy:geo over HTTP", real=quiet_mock, unreachable=quiet_mock)
GEO = nmax.subject(about="toy:geo over HTTP", real=lambda: URL, unreachable=lambda: URL)


@nmax.stand_in(MOCKED)
def mock_geo() -> Iterator[responses.RequestsMock]:
    with quiet_mock() as mock:
        yield mock


def test_a_stub_added_to_a_stand_ins_value_after_its_yield_must_be_refused() -> None:
    with mock_geo.use() as mock:
        with refused() as refusal_raised:
            _ = mock.get(URL, body="late")  # marker: after the yield
        assert str(refusal_raised.value) == refusal(line_of("after the yield"))
        assert mock.registered() == []


@nmax.own_code_stand_in
def threaded_geo() -> Iterator[tuple[responses.RequestsMock, list[BaseException]]]:
    raised: list[BaseException] = []
    with quiet_mock() as mock:

        def stub() -> None:
            try:
                _ = mock.get(URL, body="from a thread")  # marker: on a thread
            except BaseException as e:
                raised.append(e)

        thread = threading.Thread(target=stub)
        thread.start()
        thread.join()
        _ = mock.get(OTHER, body="from the factory")
        yield mock, raised


def test_a_stub_from_a_thread_the_factory_starts_must_be_refused() -> None:
    with threaded_geo.use() as (mock, raised):
        assert len(raised) == 1
        assert type(raised[0]) is StrictModeError
        assert str(raised[0]) == refusal(line_of("on a thread"))
        taken(str(raised[0]))
        # Control: the factory's own stub, in the same factory, installed.
        assert [r.url for r in mock.registered()] == [OTHER]
        assert requests.get(OTHER, timeout=5).text == "from the factory"


@nmax.own_code_stand_in
def copying_geo() -> Iterator[tuple[responses.RequestsMock, contextvars.Context]]:
    with quiet_mock() as mock:
        # Control: the factory's own copy, run in the factory, installs.
        _ = contextvars.copy_context().run(mock.get, OTHER, body="copied in the factory")
        yield mock, contextvars.copy_context()


def test_a_stub_in_a_context_copied_in_the_factory_and_run_after_it_must_be_refused() -> None:
    with copying_geo.use() as (mock, copied):
        with refused() as refusal_raised:
            _ = copied.run(mock.get, URL, body="late")  # marker: copied context
        assert str(refusal_raised.value) == refusal(line_of("copied context"))
        assert [r.url for r in mock.registered()] == [OTHER]
        assert requests.get(OTHER, timeout=5).text == "copied in the factory"


async def stub_later(mock: responses.RequestsMock) -> None:
    await asyncio.sleep(0)
    _ = mock.get(URL, body="late")  # marker: in a task


def test_a_stub_from_a_task_the_factory_created_must_be_refused() -> None:
    async def main() -> None:
        tasks: list[asyncio.Task[None]] = []

        @nmax.own_code_stand_in
        def tasked_geo() -> Iterator[responses.RequestsMock]:
            with quiet_mock() as mock:
                tasks.append(asyncio.get_running_loop().create_task(stub_later(mock)))
                _ = mock.get(OTHER, body="from the factory")
                yield mock

        with tasked_geo.use() as mock:
            assert len(tasks) == 1
            with refused() as refusal_raised:
                await tasks[0]
            assert str(refusal_raised.value) == refusal(line_of("in a task"))
            # Control: the factory's own stub installed.
            assert [r.url for r in mock.registered()] == [OTHER]

    asyncio.run(main())


@nmax.stand_in(MOCKED)
def ordered_geo() -> Iterator[responses.RequestsMock]:
    with quiet_mock(registry=OrderedRegistry) as mock:
        _ = mock.get(URL, body="first")
        _ = mock.get(OTHER, body="second")
        yield mock


def test_responses_re_adding_a_stub_after_an_ordered_mismatch_must_not_be_refused() -> None:
    with ordered_geo.use() as mock:
        # OTHER isn't next in order: `OrderedRegistry.find` resets and re-adds URL's stub.
        with pytest.raises(requests.ConnectionError) as mismatch:
            _ = requests.get(OTHER, timeout=5)
        assert "Next 'Response' in the order doesn't match" in str(mismatch.value)
        assert [r.url for r in mock.registered()] == [URL]
        assert requests.get(URL, timeout=5).text == "first"


def test_removing_resetting_and_passthru_must_not_be_refused() -> None:
    with mock_geo.use() as mock:
        mock.add_passthru("http://passed.invalid/")
        assert mock.remove("GET", URL) == []
        mock.reset()
        assert mock.registered() == []
        assert mock.passthru_prefixes == ()


def test_the_sessions_end_must_unhook_responses_and_its_start_hook_it_again() -> None:
    hooked = FirstMatchRegistry.add
    _strict.close_session()
    try:
        assert FirstMatchRegistry.add is not hooked
        _ = quiet_mock().get(URL, body="unhooked")
    finally:
        _strict.open_session(_strict_check.check)
    assert FirstMatchRegistry.add is not hooked
    with refused():
        _ = quiet_mock().get(URL, body="hooked again")


# Claims' runs.

OK = "OK"


@nmax.stand_in(GEO)
def faithful_geo() -> Iterator[str]:
    with quiet_mock() as mock:
        _ = mock.get(URL, body=OK)
        yield URL


@nmax.stand_in(GEO)
def zero_geo() -> Iterator[str]:
    with quiet_mock() as mock:
        _ = mock.get(URL, body="ZERO_RESULTS")
        yield URL


def unreachable_geo() -> Iterator[str]:
    with quiet_mock() as mock:
        _ = mock.get(URL, body=requests.ConnectionError("connection refused"))
        yield URL


def common(**options: object) -> dict[str, object]:
    return {"scope": "a toy geocoder stubbed in this process", "version": "any"} | options


def answers_ok(url: str, t: nmax.Run) -> None:
    with t.asserting():
        assert requests.get(url, timeout=5).text == OK


def test_a_claims_stand_ins_and_unreachable_value_must_install_their_stubs() -> None:
    s = _declare.subject({"about": "toy:geo", "real": lambda: URL, "unreachable": unreachable_geo})
    claim = _declare.claim(
        s,
        answers_ok,
        common(
            statement="the geocoder answers OK",
            control=None,
            faithful=[_declare.stand_in(s, faithful_geo.factory, {})],
            fails_if=[_declare.stand_in(s, zero_geo.factory, {})],
        ),
        M,
    )
    report = nmax.run_claim(claim, "fast")
    assert report.message is None
    assert report.green


def stubbing_real() -> Iterator[str]:
    with quiet_mock() as mock:
        _ = mock.get(URL, body=OK)  # marker: in real
        yield URL


def test_a_stub_in_the_subjects_real_must_be_refused() -> None:
    s = _declare.subject({"about": "toy:geo", "real": stubbing_real, "unreachable": lambda: URL})
    claim = _declare.claim(
        s,
        answers_ok,
        common(
            statement="the geocoder answers OK",
            control=None,
            fails_if=[_declare.stand_in(s, zero_geo.factory, {})],
        ),
        M,
    )
    report = nmax.run_claim(claim, "real")
    assert report.message is not None
    assert f"StrictModeError: {refusal(line_of('in real'))}" in report.message
    taken(refusal(line_of("in real")))


def equals_ok(value: str, t: nmax.Run) -> None:
    with t.asserting():
        assert value == OK


def stubbing_perturbation(real: str) -> str:
    _ = real
    with quiet_mock() as mock:
        _ = mock.get(URL, body="ZERO_RESULTS")  # marker: in a perturbation
    return "ZERO_RESULTS"


def run_of(report: nmax.ClaimReport, run: RunId) -> RunRecord:
    found = [r for r in report.runs if r["run"] == run]
    assert len(found) == 1, (run, [r["run"] for r in report.runs])
    return found[0]


def test_a_stub_in_a_perturbation_must_be_refused() -> None:
    s = _declare.subject({"about": "toy:geo", "real": lambda: OK, "unreachable": lambda: "DOWN"})
    p = _declare.perturbation(s, stubbing_perturbation, {})
    claim = _declare.claim(
        s, equals_ok, common(statement="it answers OK", control=None, fails_if=[p]), M
    )
    report = nmax.run_claim(claim, "real")
    run = run_of(report, {"kind": "perturbation", "perturbation": f"{M}::stubbing_perturbation"})
    assert run["result"] == {
        "kind": "no_row",
        "reason": {
            "kind": "factory_failed",
            "message": (f"StrictModeError: {refusal(line_of('in a perturbation'))}"),
        },
    }
    taken(refusal(line_of("in a perturbation")))


def rows_of(run: RunRecord) -> ResultRows:
    result = run["result"]
    assert result["kind"] == "rows", result
    return result


def stub_in_clause(mock: responses.RequestsMock, t: nmax.Run) -> None:
    with t.clause("J"):
        assert mock.registered() == ["a stub"]
    with t.clause("K"):
        _ = mock.get(URL, body=OK)  # marker: in a clause


def breaks_k_mock() -> responses.RequestsMock:
    return quiet_mock()


def breaks_j_mock() -> responses.RequestsMock:
    return quiet_mock()


def test_a_refusal_inside_a_clause_must_error_the_run_and_an_assertion_failure_fail_it() -> None:
    s = _declare.subject({"about": "toy:geo", "real": quiet_mock, "unreachable": quiet_mock})
    mocked = _declare.stand_in(s, mock_geo.factory, {})
    breaks_k = _declare.stand_in(s, breaks_k_mock, {})
    breaks_j = _declare.stand_in(s, breaks_j_mock, {})
    claim = _declare.claim(
        s,
        stub_in_clause,
        common(
            clauses={"K": "k", "J": "j"},
            control=None,
            faithful=[mocked],
            fails_if={"K": [breaks_k], "J": [breaks_j]},
        ),
        M,
    )
    report = nmax.run_claim(claim, "fast")
    rows = rows_of(run_of(report, {"kind": "faithful", "world": f"{M}::mock_geo"}))
    errored: Errored = {
        "kind": "cause",
        "text": (
            f"clause K: the assertion raised StrictModeError: "
            f"{refusal(line_of('in a clause'))}, not an assertion failure"
        ),
    }
    assert rows["errors"] == [errored]
    # Control: clause J's assertion failure is recorded as J failed, not as an error.
    assert [(e["clause"], e["outcome"]["kind"]) for e in rows["events"]] == [("J", "failed")]
    # One for each run reaching clause K: the faithful stand-in, both wrong worlds, unreachable.
    taken(*[refusal(line_of("in a clause"))] * 4)
