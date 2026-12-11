"""pyo3 ignores dict keys a DTO doesn't read, so a misspelt key must never read as an absent field:
every field is required, `None` included, and a misspelling is refused with pyo3's text (writer's
call 19), as bindings/node/ts/tests/integration/misspelt-keys.test.ts. Each case's correct spelling
is accepted and judged as it says (the control)."""

from collections.abc import Callable
from typing import cast

import pytest

from nmax import _core
from nmax._dto import (
    Claim,
    Event,
    FailureText,
    Header,
    Judged,
    Neighbourhood,
    RealValue,
    Run,
    RunResult,
    VersionInput,
    World,
)


def world(key: int, id_: str) -> World:
    return {"key": key, "id": id_, "interface": {"key": 1, "about": "geo"}, "depends_on": []}


CLAIM: Claim = {
    "key": 2,
    "id": "c",
    "interface": {"key": 1, "about": "geo"},
    "control": {"kind": "none"},
    "faithful": [world(10, "f")],
    "form": {"kind": "statement", "fails_if": [{"kind": "stand_in", "world": world(11, "w")}]},
}
CONTROL: Claim = {**CLAIM, "key": 3, "id": "k"}
WITH_CONTROL: Claim = {**CLAIM, "control": {"kind": "claim", "key": 3, "id": "k"}}
WRONG: Run = {
    "run": {"kind": "wrong_world", "world": "w"},
    "result": {
        "kind": "rows",
        "events": [
            {
                "clause": "statement",
                "site": None,
                "outcome": {"kind": "failed", "cause": "no", "at": None},
            }
        ],
        "errors": [],
    },
    "dispose": {"kind": "ok"},
    "at": None,
    "backtrace": None,
}
UNREACHABLE: Run = {
    "run": {"kind": "unreachable", "about": "geo"},
    "result": {"kind": "rows", "events": [], "errors": [{"kind": "threw", "message": "x"}]},
    "dispose": {"kind": "ok"},
    "at": None,
    "backtrace": None,
}


def faithful(result: RunResult, dispose_threw: bool = False) -> Run:
    return {
        "run": {"kind": "faithful", "world": "f"},
        "result": result,
        "dispose": {"kind": "threw", "message": "d"} if dispose_threw else {"kind": "ok"},
        "at": None,
        "backtrace": None,
    }


def rows(outcome: object) -> RunResult:
    event = cast(Event, cast(object, {"clause": "statement", "site": None, "outcome": outcome}))
    return {"kind": "rows", "events": [event], "errors": []}


def misspelt(value: object, before: str, after: str) -> object:
    """`value`, a dict, with key `before` renamed `after`."""
    return {after if k == before else k: v for k, v in cast(dict[str, object], value).items()}


def judge_faithful(run: object) -> Judged:
    """Judges the claim's faithful run `run` beside a wrong world that failed and an unreachable
    stand-in that errored."""
    return _core.judge(
        {"claim": CLAIM, "control": None}, "fast", [cast(Run, run), WRONG, UNREACHABLE]
    )


def refusal(call: Callable[[], object]) -> str:
    """ "returned", or the raised exception and its causes, each `Type: message`."""
    try:
        _ = call()
    except Exception as e:
        chain: list[BaseException] = [e]
        while (cause := chain[-1].__cause__) is not None:
            chain.append(cause)
        return "; caused by ".join(f"{type(x).__name__}: {x}" for x in chain)
    return "returned"


NO_ROW = faithful({"kind": "no_row", "reason": {"kind": "real_failed", "message": "m"}})
FAILED_EVENT = faithful(rows({"kind": "failed", "cause": "no", "at": None}))
DISPOSE_THREW = faithful(rows({"kind": "passed"}), dispose_threw=True)


def test_a_runs_result_must_be_refused_when_misspelt() -> None:
    assert judge_faithful(NO_ROW)["green"] is False
    assert (
        refusal(lambda: judge_faithful(misspelt(NO_ROW, "result", "reslt"))) == "KeyError: 'result'"
    )


def test_an_events_outcome_must_be_refused_when_misspelt() -> None:
    assert judge_faithful(FAILED_EVENT)["green"] is False
    event = misspelt(
        {
            "clause": "statement",
            "site": None,
            "outcome": {"kind": "failed", "cause": "no", "at": None},
        },
        "outcome",
        "outcom",
    )
    run = faithful({"kind": "rows", "events": [cast(Event, event)], "errors": []})
    assert refusal(lambda: judge_faithful(run)) == (
        "TypeError: argument 'runs': failed to extract field Run.result"
        "; caused by TypeError: failed to extract field RunResult.events"
        "; caused by KeyError: 'outcome'"
    )


def test_an_event_outcomes_kind_must_be_refused_when_misspelt() -> None:
    assert refusal(lambda: judge_faithful(faithful(rows({"kind": "pased"})))) == (
        "TypeError: argument 'runs': failed to extract field Run.result"
        "; caused by TypeError: failed to extract field RunResult.events"
        "; caused by TypeError: failed to extract field Event.outcome"
        "; caused by ValueError: EventOutcome: unknown kind 'pased',"
        " expected one of 'passed', 'failed'"
    )


def test_a_failed_outcomes_place_must_be_refused_when_misspelt() -> None:
    assert judge_faithful(FAILED_EVENT)["green"] is False
    outcome = {"kind": "failed", "cause": "no", "a": None}
    assert refusal(lambda: judge_faithful(faithful(rows(outcome)))) == (
        "TypeError: argument 'runs': failed to extract field Run.result"
        "; caused by TypeError: failed to extract field RunResult.events"
        "; caused by TypeError: failed to extract field Event.outcome"
        "; caused by KeyError: 'at'"
    )


def test_a_runs_dispose_must_be_refused_when_misspelt() -> None:
    assert judge_faithful(DISPOSE_THREW)["green"] is False
    refused = refusal(lambda: judge_faithful(misspelt(DISPOSE_THREW, "dispose", "dispos")))
    assert refused == "KeyError: 'dispose'"


def test_a_claims_control_must_be_refused_when_misspelt() -> None:
    assert _core.plan(WITH_CONTROL, "real")[:1] == [
        {"run": {"kind": "control", "control": "k"}, "name": "control k"}
    ]
    bad = cast(Claim, misspelt(WITH_CONTROL, "control", "contrl"))
    assert refusal(lambda: _core.plan(bad, "real")) == "KeyError: 'control'"


def test_a_neighbourhoods_control_must_be_refused_when_misspelt() -> None:
    whole: Neighbourhood = {"claim": WITH_CONTROL, "control": CONTROL}
    assert _core.validate(whole)["violations"] == []
    bad = cast(Neighbourhood, misspelt(whole, "control", "contrl"))
    assert refusal(lambda: _core.validate(bad)) == "KeyError: 'control'"


@pytest.mark.parametrize(
    ("neighbourhood", "text"),
    [
        pytest.param(
            {"claim": WITH_CONTROL, "control": None},
            "nmax: claim c names control k (key 3), but the neighbourhood has no control",
            id="missing",
        ),
        pytest.param(
            {"claim": WITH_CONTROL, "control": {**CONTROL, "key": 4}},
            "nmax: claim c names control k (key 3), but the neighbourhood's control is k (key 4)",
            id="another",
        ),
        pytest.param(
            {"claim": CLAIM, "control": CONTROL},
            "nmax: claim c has no control, but the neighbourhood gives control k (key 3)",
            id="unnamed",
        ),
    ],
)
def test_a_neighbourhoods_control_must_agree_with_the_one_the_claim_names(
    neighbourhood: Neighbourhood, text: str
) -> None:
    assert refusal(lambda: _core.validate(neighbourhood)) == f"BindingError: {text}"


# The version check's inputs (Decision 43), as
# bindings/node/ts/tests/trusted/napi-refusals.claim.test.ts's V4.
MADE: RealValue = {"kind": "made", "dispose": {"kind": "ok"}, "at": None, "backtrace": None}
REAL_RUN: Run = {
    "run": {"kind": "real"},
    "result": rows({"kind": "passed"}),
    "dispose": {"kind": "ok"},
    "at": None,
    "backtrace": None,
}
DECLARED = {"kind": "range", "text": "=2"}
ANSWERED = {"kind": "answered", "answer": "2"}
FAILED_PROBE = {"kind": "failed", "message": "m", "at": None}
OBSERVED = {"kind": "observed", "text": "=2 (geo is 3)"}
HEADER: Header = {
    "stated": {"kind": "statement", "statement": "s"},
    "scope": "x",
    "version": {"kind": "any"},
    "depends_on": [],
}


def judge_real_with(version: object) -> Judged:
    """Judges `CLAIM`'s real run, green, with the version input `version`."""
    return _core.judge_real(
        {"claim": CLAIM, "control": None}, MADE, [REAL_RUN], cast(VersionInput, version)
    )


def red_text_with(failure: object) -> str:
    return _core.red_text(HEADER, cast(FailureText, failure), None)


IN_VERSION = "TypeError: argument 'version': failed to extract field VersionInput.probe; caused by "
IN_FAILURE = (
    "TypeError: argument 'failure': failed to extract field FailureText.version_field; caused by "
)


@pytest.mark.parametrize(
    ("accept", "refuse", "text"),
    [
        pytest.param(
            {"declared": DECLARED, "probe": ANSWERED},
            {"declard": DECLARED, "probe": ANSWERED},
            "KeyError: 'declared'",
            id="declared",
        ),
        pytest.param(
            {"declared": DECLARED, "probe": ANSWERED},
            {"declared": DECLARED, "prob": ANSWERED},
            "KeyError: 'probe'",
            id="probe",
        ),
        pytest.param(
            {"declared": DECLARED, "probe": ANSWERED},
            {"declared": DECLARED, "probe": misspelt(ANSWERED, "answer", "anser")},
            f"{IN_VERSION}KeyError: 'answer'",
            id="answer",
        ),
        pytest.param(
            {"declared": DECLARED, "probe": FAILED_PROBE},
            {"declared": DECLARED, "probe": misspelt(FAILED_PROBE, "message", "mesage")},
            f"{IN_VERSION}KeyError: 'message'",
            id="message",
        ),
        pytest.param(
            {"declared": DECLARED, "probe": ANSWERED},
            {"declared": DECLARED, "probe": {**ANSWERED, "kind": "answred"}},
            f"{IN_VERSION}ValueError: Probed: unknown kind 'answred',"
            + " expected one of 'no_probe', 'not_run', 'answered', 'failed'",
            id="probe-kind",
        ),
    ],
)
def test_a_version_inputs_keys_must_be_refused_when_misspelt(
    accept: object, refuse: object, text: str
) -> None:
    note = (
        "geo's version probe failed (m)"
        if accept == {"declared": DECLARED, "probe": FAILED_PROBE}
        else "geo is 2; the claim says =2"
    )
    assert judge_real_with(accept)["version_note"] == f"nmax: c: version: {note}"
    assert refusal(lambda: judge_real_with(refuse)) == text


@pytest.mark.parametrize(
    ("refuse", "text"),
    [
        pytest.param({"txt": "t", "version_field": OBSERVED}, "KeyError: 'text'", id="text"),
        pytest.param(
            {"text": "t", "version_feld": OBSERVED}, "KeyError: 'version_field'", id="version_field"
        ),
        pytest.param(
            {"text": "t", "version_field": misspelt(OBSERVED, "text", "txt")},
            f"{IN_FAILURE}KeyError: 'text'",
            id="observed-text",
        ),
        pytest.param(
            {"text": "t", "version_field": {**OBSERVED, "kind": "observd"}},
            f"{IN_FAILURE}ValueError: VersionField: unknown kind 'observd',"
            + " expected one of 'declared', 'observed'",
            id="version-field-kind",
        ),
    ],
)
def test_a_failure_texts_keys_must_be_refused_when_misspelt(refuse: object, text: str) -> None:
    assert red_text_with({"text": "t", "version_field": OBSERVED}).splitlines()[2:] == [
        "  version: =2 (geo is 3)",
        "t",
    ]
    assert refusal(lambda: red_text_with(refuse)) == text
