"""Each of the binding's calls through `nmax._core`: its arguments read field for field into the
core's types and its result given back, worded in Python's vocabulary (`Vocabulary::PYTHON`).
Texts are those of the core's `bind` tests (crates/nmax-core/src/bind/*/tests.rs)."""

import pickle
from typing import cast

import pytest

from nmax import _core
from nmax._dto import (
    AssumptionDeclaration,
    Claim,
    ClaimDeclaration,
    DeclKind,
    Dispose,
    Header,
    Interface,
    Neighbourhood,
    PerturbationDeclaration,
    Ref,
    Run,
    RunId,
    SourceDeclaration,
    StandInDeclaration,
    SubjectDeclaration,
    Text,
    VersionInput,
    World,
)

GEO: Interface = {"key": 1, "about": "geo"}


def world(key: int, id_: str) -> World:
    return {"key": key, "id": id_, "interface": GEO, "depends_on": []}


# real-judge.test.ts's control and claim: the claim has no faithful stand-in, a perturbation,
# and the control.
CONTROL: Claim = {
    "key": 3,
    "id": "ctl_k",
    "interface": GEO,
    "control": {"kind": "none"},
    "faithful": [world(10, "f")],
    "form": {"kind": "statement", "fails_if": [{"kind": "stand_in", "world": world(11, "w")}]},
}
CLAIM: Claim = {
    "key": 2,
    "id": "geo_c",
    "interface": GEO,
    "control": {"kind": "claim", "key": 3, "id": "ctl_k"},
    "faithful": [],
    "form": {
        "kind": "statement",
        "fails_if": [
            {"kind": "perturbation", "world": world(12, "p")},
            {"kind": "stand_in", "world": world(11, "w")},
        ],
    },
}
N: Neighbourhood = {"claim": CLAIM, "control": CONTROL}
OK: Dispose = {"kind": "ok"}
CTL: RunId = {"kind": "control", "control": "ctl_k"}
REAL: RunId = {"kind": "real"}
PERT: RunId = {"kind": "perturbation", "perturbation": "p"}
PROC: RunId = {"kind": "in_process", "world": "w"}
NO_PROBE: VersionInput = {"declared": {"kind": "any"}, "probe": {"kind": "no_probe"}}


def ran(run: RunId, ok: bool) -> Run:
    return {
        "run": run,
        "result": {
            "kind": "rows",
            "events": [
                {
                    "clause": "statement",
                    "site": None,
                    "outcome": (
                        {"kind": "passed"} if ok else {"kind": "failed", "cause": "no", "at": None}
                    ),
                }
            ],
            "errors": [],
        },
        "dispose": OK,
        "at": None,
        "backtrace": None,
    }


GREEN_RUNS = [ran(CTL, True), ran(REAL, True), ran(PERT, False), ran(PROC, False)]


def reasons(failure: str | None) -> list[str]:
    assert failure is not None
    return failure.splitlines()[1:]


def test_plan_must_name_the_claims_runs_in_running_order() -> None:
    assert _core.plan(CLAIM, "real") == [
        {"run": CTL, "name": "control ctl_k"},
        {"run": REAL, "name": "the real system"},
        {"run": PERT, "name": "perturbation p in the claim's process"},
        {"run": PROC, "name": "wrong-world stand-in w in the claim's process"},
    ]
    assert [p["name"] for p in _core.plan(CONTROL, "fast")] == [
        "faithful stand-in f",
        "wrong-world stand-in w",
        "unreachable stand-in of geo",
    ]


def test_judge_must_be_green_on_good_runs_and_red_with_reasons() -> None:
    runs: list[Run] = [
        ran({"kind": "faithful", "world": "f"}, True),
        ran({"kind": "wrong_world", "world": "w"}, True),
        {
            "run": {"kind": "unreachable", "about": "geo"},
            "result": {"kind": "rows", "events": [], "errors": [{"kind": "threw", "message": "x"}]},
            "dispose": OK,
            "at": None,
            "backtrace": None,
        },
    ]
    judged = _core.judge({"claim": CONTROL, "control": None}, "fast", runs)
    assert judged["green"] is False
    assert reasons(judged["failure"]) == [
        "  wrong-world stand-in w: needs an assertion failure, got a pass"
    ]
    assert judged["block"].startswith("nmax: ctl_k: runs")
    assert judged["version_field"] == {"kind": "declared"}


def test_real_skip_must_skip_the_real_run_after_a_control_that_failed() -> None:
    assert _core.real_skip(N, REAL, [ran(CTL, False)]) == {
        "kind": "skip",
        "reason": {"kind": "skipped_control_failed"},
    }
    assert _core.real_skip(N, REAL, [ran(CTL, True)]) == {"kind": "run"}


def test_judge_real_must_word_a_raising_teardown_in_pythons_vocabulary() -> None:
    assert _core.judge_real(
        N, {"kind": "made", "dispose": OK, "at": None, "backtrace": None}, GREEN_RUNS, NO_PROBE
    )["green"]
    threw = _core.judge_real(
        N,
        {
            "kind": "made",
            "dispose": {"kind": "threw", "message": "d"},
            "at": "a.py:7",
            "backtrace": None,
        },
        GREEN_RUNS,
        NO_PROBE,
    )
    assert reasons(threw["failure"]) == [
        "  control ctl_k: needs a pass, didn't run (teardown raised: d) at a.py:7",
        "  the real system: needs a pass, didn't run (teardown raised: d) at a.py:7",
    ]


def test_judge_real_must_join_the_version_check() -> None:
    judged = _core.judge_real(
        N,
        {"kind": "made", "dispose": OK, "at": None, "backtrace": None},
        GREEN_RUNS,
        {
            "declared": {"kind": "range", "text": "=2.1.339"},
            "probe": {"kind": "answered", "answer": "2.1.340"},
        },
    )
    check = (
        "geo is 2.1.340, the claim says =2.1.339:"
        " read the changelog, then update the claim's version"
    )
    assert judged["green"] is False
    assert judged["failure"] == f"the version check failed:\n  {check}"
    assert judged["version_note"] == f"nmax: geo_c: version: {check}"
    assert judged["version_field"] == {"kind": "observed", "text": "=2.1.339 (geo is 2.1.340)"}


def test_table_of_runs_must_record_the_runs_rows() -> None:
    assert _core.table_of_runs(N, GREEN_RUNS) == {
        "stand_in": [],
        "unreachable": [],
        "real": [{"claim": "geo_c", "clause": "statement", "outcome": "pass"}],
        "ctl": [{"claim": "geo_c", "control": "ctl_k", "outcome": "pass"}],
        "proc": [
            {"claim": "geo_c", "clause": "statement", "world": "p", "outcome": "assert_fail"},
            {"claim": "geo_c", "clause": "statement", "world": "w", "outcome": "assert_fail"},
        ],
    }


def test_announce_must_name_the_run() -> None:
    assert _core.announce("geo_c", PERT) == "nmax: geo_c: perturbation p in the claim's process"


HEADER: Header = {
    "stated": {"kind": "statement", "statement": "geocoding a known address returns OK"},
    "scope": "a toy geocoder in this process: no network",
    "version": {"kind": "any"},
    "depends_on": [],
}


def test_red_text_must_give_the_header_the_failure_then_the_block() -> None:
    assert _core.red_text(
        HEADER,
        {"text": "the neighbourhood is invalid", "version_field": {"kind": "declared"}},
        "nmax: geo_c: runs",
    ) == (
        "geocoding a known address returns OK\n"
        "  scope: a toy geocoder in this process: no network\n"
        "  version: any\n"
        "the neighbourhood is invalid\n"
        "nmax: geo_c: runs"
    )
    assert _core.red_text(
        HEADER,
        {"text": "f", "version_field": {"kind": "observed", "text": "=2 (geo is 3)"}},
        None,
    ).splitlines()[2:] == ["  version: =2 (geo is 3)", "f"]


def test_assumption_report_must_be_the_cores() -> None:
    assert _core.assumption_report("geo", "it is stateless", "seen in its docs") == (
        "nmax: assumption (a report, not a check)\n"
        "  about:     geo\n"
        "  statement: it is stateless\n"
        "  context:   seen in its docs"
    )


def test_strict_refusal_must_be_the_cores_in_pythons_words() -> None:
    assert _core.strict_refusal("responses", "tests/test_geo.py:12") == (
        "nmax: strict mode refused a responses stub registered at tests/test_geo.py:12, outside "
        "a stand-in's factory: install it in a stand-in's factory (`@nmax.stand_in`), or an "
        "own-code stand-in's (`@nmax.own_code_stand_in`) for our own code"
    )


def test_the_ratchet_must_count_and_judge_in_pythons_vocabulary() -> None:
    assert _core.ratchet_count(["t.py::a::nmax_assumption", "t.py::b::nmax_fast"]) == {
        "kind": "counted",
        "count": 1,
    }
    assert _core.ratchet_count([]) == {"kind": "refused", "message": "pytest listed no test at all"}
    assert _core.ratchet_judge(1, "nmax-assumptions", "1\n")["kind"] == "ok"
    assert _core.ratchet_judge(2, "nmax-assumptions", "1\n")["kind"] == "refused"


def test_ratchet_judge_must_refuse_a_bool_count() -> None:
    assert _core.ratchet_judge(1, "nmax-assumptions", "1\n")["kind"] == "ok"
    with pytest.raises(TypeError) as raised:
        _ = _core.ratchet_judge(True, "nmax-assumptions", "1\n")
    assert str(raised.value) == "argument 'declared': a count must be an int, not True"


def round_trip(error: Exception) -> object:
    """`error` pickled and unpickled, or the exception pickling raised."""
    try:
        copied = cast(object, pickle.loads(pickle.dumps(error)))
    except pickle.PicklingError as failed:
        return failed
    return copied


def test_a_binding_error_must_belong_to_nmax_core() -> None:
    assert _core.BindingError.__module__ == "nmax._core"


def test_a_binding_error_must_survive_pickling() -> None:
    copied = round_trip(_core.BindingError("m"))
    assert type(copied) is _core.BindingError
    assert copied.args == ("m",)


def given(text: str) -> Text:
    return {"kind": "given", "text": text}


def ref(kind: DeclKind, label: str) -> Ref:
    return {"kind": kind, "label": label}


SUBJECT = ref("subject", "geo")
SUBJECT_DECL: SubjectDeclaration = {
    "options": {"kind": "given", "keys": ["about", "real", "unreachable", "version_probe"]},
    "about": given("geo"),
    "real": {"kind": "function"},
    "unreachable": {"kind": "function"},
    "version_probe": {"kind": "function"},
}


def test_check_subject_must_refuse_in_pythons_words() -> None:
    assert _core.check_subject(SUBJECT_DECL) == []
    bad: SubjectDeclaration = {**SUBJECT_DECL, "version_probe": {"kind": "other", "found": "a str"}}
    assert _core.check_subject(bad) == ["nmax.subject: `version_probe` is a function, not a str"]


STAND_IN_DECL: StandInDeclaration = {
    "subject": SUBJECT,
    "name": given("faithful_geo"),
    "factory": {"kind": "function"},
    "options": {"kind": "absent"},
    "depends_on": {"kind": "absent"},
}


def test_check_stand_in_must_refuse_in_pythons_words() -> None:
    assert _core.check_stand_in(STAND_IN_DECL) == []
    bad: StandInDeclaration = {**STAND_IN_DECL, "options": {"kind": "given", "keys": ["dependsOn"]}}
    assert _core.check_stand_in(bad) == [
        "nmax.stand_in: unknown key `dependsOn`; expected depends_on"
    ]


def test_check_perturbation_must_refuse_in_pythons_words() -> None:
    ok: PerturbationDeclaration = {
        "subject": SUBJECT,
        "name": given("answers_ok"),
        "factory": {"kind": "function"},
        "options": {"kind": "absent"},
    }
    assert _core.check_perturbation(ok) == []
    assert _core.check_perturbation(
        {**ok, "options": {"kind": "given", "keys": ["depends_on"]}}
    ) == [
        "nmax.perturbation: a perturbation has no `depends_on`: it is the real subject set up"
        + " differently; the claims listing it can declare their own"
    ]


CLAIM_DECL: ClaimDeclaration = {
    "subject": SUBJECT,
    "name": given("known_address"),
    "options": {
        "kind": "given",
        "keys": ["statement", "scope", "version", "control", "faithful", "fails_if"],
    },
    "statement": given("a known address returns OK"),
    "clauses": {"kind": "absent"},
    "needs": {"kind": "absent"},
    "scope": given("a toy subject in this test process"),
    "version": {"kind": "any"},
    "depends_on": {"kind": "absent"},
    "control": {"kind": "none"},
    "faithful": {"kind": "given", "refs": [ref("stand_in", "faithful_geo")]},
    "fails_if": {"kind": "flat", "refs": [ref("stand_in", "always_zero")]},
    "body": {"kind": "function"},
}


def test_check_claim_must_refuse_an_own_code_stand_in_as_its_control() -> None:
    assert _core.check_claim(CLAIM_DECL) == []
    bad: ClaimDeclaration = {
        **CLAIM_DECL,
        "control": {"kind": "given", "control": ref("own_code_stand_in", "own_geo")},
    }
    assert _core.check_claim(bad) == [
        "nmax.claim: `control` is None or a claim, not the own-code stand-in `own_geo`"
    ]


def test_check_assumption_must_refuse_in_pythons_words() -> None:
    ok: AssumptionDeclaration = {
        "name": given("stateless"),
        "options": {"kind": "given", "keys": ["about", "statement", "context"]},
        "about": given("geo"),
        "statement": given("it is stateless"),
        "context": given("seen in its docs"),
    }
    assert _core.check_assumption(ok) == []
    bad: AssumptionDeclaration = {
        **ok,
        "options": {"kind": "given", "keys": ["about", "statement"]},
        "context": {"kind": "absent"},
    }
    assert _core.check_assumption(bad) == ['nmax.assumption: `context` is required (`context="…"`)']


SHA = "d64421a1fcd56d17b6a6347935246fbd22052b74"
SOURCE_DECL: SourceDeclaration = {
    "name": given("oneshot"),
    "options": {"kind": "given", "keys": ["about", "statement", "scope", "version", "sources"]},
    "about": given("github:tokio-rs/tokio"),
    "statement": given("a oneshot Sender sends at most once"),
    "scope": given("tokio's source at one commit"),
    "version": {"kind": "exact", "values": [SHA]},
    "depends_on": {"kind": "absent"},
    "sources": {
        "kind": "given",
        "sources": [
            {
                "kind": "given",
                "keys": ["url", "quote"],
                "url": given(
                    f"https://github.com/tokio-rs/tokio/blob/{SHA}/tokio/src/sync/oneshot.rs"
                ),
                "quote": given("pub fn send(mut self, t: T) -> Result<(), T> {"),
            }
        ],
    },
}


def test_check_source_must_refuse_in_pythons_words() -> None:
    assert _core.check_source(SOURCE_DECL) == []
    bad: SourceDeclaration = {**SOURCE_DECL, "sources": {"kind": "other", "found": "a dict"}}
    assert _core.check_source(bad) == [
        'nmax.source: `sources` is a list of {"url": …, "quote": …}, not a dict'
    ]
