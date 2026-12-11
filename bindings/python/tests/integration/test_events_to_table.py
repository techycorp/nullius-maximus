"""The events-to-table conversion on its own (Q81 b), as
bindings/node/ts/tests/integration/events-to-table.test.ts: for every distinct row of every verdict
fixture, the runs the runner would record for that outcome convert back to that row, so the
conversion loses nothing the verdict reads. An error is recorded two ways: the run errored, or the
clause was never reached. A run that left no row leaves none."""

import json
from dataclasses import dataclass

import pytest
from lean_fixtures import (  # pyright: ignore[reportImplicitRelativeImport]
    read_verdict,
    to_model,
)

from nmax import _core
from nmax._dto import (
    Claim,
    ControlNone,
    Errored,
    Event,
    Neighbourhood,
    Outcome,
    RunId,
    RunResult,
    RunTable,
)


@dataclass(frozen=True)
class Row:
    """A run table's row, flattened: its table, its key's fields, its outcome."""

    table: str
    claim: str
    clause: str | None
    world: str | None
    about: str | None
    control: str | None
    outcome: Outcome

    def key(self) -> str:
        return json.dumps(
            [self.table, self.claim, self.clause, self.world, self.about, self.control]
        )


def rows_of(t: RunTable) -> list[Row]:
    return [
        *(
            Row("stand_in", r["claim"], r["clause"], r["world"], None, None, r["outcome"])
            for r in t["stand_in"]
        ),
        *(
            Row("unreachable", r["claim"], None, None, r["about"], None, r["outcome"])
            for r in t["unreachable"]
        ),
        *(Row("real", r["claim"], r["clause"], None, None, None, r["outcome"]) for r in t["real"]),
        *(Row("ctl", r["claim"], None, None, None, r["control"], r["outcome"]) for r in t["ctl"]),
        *(
            Row("proc", r["claim"], r["clause"], r["world"], None, None, r["outcome"])
            for r in t["proc"]
        ),
    ]


def clauses_of(c: Claim) -> list[str]:
    form = c["form"]
    return ["statement"] if form["kind"] == "statement" else [k["name"] for k in form["clauses"]]


def listed_perturbations(c: Claim) -> list[str]:
    form = c["form"]
    worlds = (
        form["fails_if"]
        if form["kind"] == "statement"
        else [w for k in form["clauses"] for w in k["fails_if"]]
    )
    return [w["world"]["id"] for w in worlds if w["kind"] == "perturbation"]


def run_of(row: Row, claim: Claim) -> RunId:
    """The run a row belongs to."""
    match row.table, row.world, row.about, row.control:
        case "stand_in", str(world), _, _:
            faithful = any(f["id"] == world for f in claim["faithful"])
            return (
                {"kind": "faithful", "world": world}
                if faithful
                else {"kind": "wrong_world", "world": world}
            )
        case "proc", str(world), _, _:
            if world in listed_perturbations(claim):
                return {"kind": "perturbation", "perturbation": world}
            return {"kind": "in_process", "world": world}
        case "unreachable", _, str(about), _:
            return {"kind": "unreachable", "about": about}
        case "ctl", _, _, str(control):
            return {"kind": "control", "control": control}
        case _:
            return {"kind": "real"}


def passed(clause: str) -> Event:
    return {"clause": clause, "site": "test_a.py:1", "outcome": {"kind": "passed"}}


def failed(clause: str) -> Event:
    return {
        "clause": clause,
        "site": "test_a.py:1",
        "outcome": {"kind": "failed", "cause": "no", "at": None},
    }


def rows(events: list[Event], errors: list[Errored] | None = None) -> RunResult:
    return {"kind": "rows", "events": events, "errors": errors or []}


def recordings(outcome: Outcome, clauses: list[str]) -> list[RunResult]:
    """What a run records for an outcome: of one clause, or of every clause for a whole run."""
    match outcome:
        case "pass":
            return [rows([passed(k) for k in clauses])]
        case "assert_fail":
            return [rows([failed(k) if i == 0 else passed(k) for i, k in enumerate(clauses)])]
        case "error":
            return [rows([], [{"kind": "threw", "message": "m"}]), rows([])]


def whole(row: Row) -> bool:
    return row.table in ("unreachable", "ctl")


def expected_keys(row: Row, claim: Claim) -> list[str]:
    """The keys of every row one run of `row`'s run records: one per declared clause, or the one
    whole-run row."""
    if whole(row):
        return [row.key()]
    return sorted(
        Row(row.table, row.claim, k, row.world, row.about, row.control, row.outcome).key()
        for k in dict.fromkeys(clauses_of(claim))
    )


NO_CONTROL: ControlNone = {"kind": "none"}


@dataclass(frozen=True)
class Converted:
    row: Row
    back: list[list[Row]]
    expected: list[str]
    none: list[Row]


def table_of(neighbourhood: Neighbourhood, run: RunId, result: RunResult) -> list[Row]:
    return rows_of(
        _core.table_of_runs(
            neighbourhood,
            [
                {
                    "run": run,
                    "result": result,
                    "dispose": {"kind": "ok"},
                    "at": None,
                    "backtrace": None,
                }
            ],
        )
    )


def convert(row: Row, declared: dict[str, Claim]) -> Converted | None:
    """`row` back through `table_of_runs`, or None when no declaration can say its run."""
    claim = declared.get(row.claim)
    control = declared.get(row.control) if row.control is not None else None
    if claim is None or (row.table == "ctl" and control is None):
        return None
    clauses = clauses_of(control or claim) if whole(row) else [row.clause or ""]
    if not whole(row) and row.clause not in clauses_of(claim):
        return None
    # The recorded rows don't depend on the control, so the claim names the row's control, or none.
    neighbourhood: Neighbourhood = (
        {"claim": {**claim, "control": NO_CONTROL}, "control": None}
        if control is None
        else {
            "claim": {
                **claim,
                "control": {"kind": "claim", "key": control["key"], "id": control["id"]},
            },
            "control": control,
        }
    )
    run = run_of(row, claim)
    return Converted(
        row=row,
        back=[table_of(neighbourhood, run, result) for result in recordings(row.outcome, clauses)],
        expected=expected_keys(row, claim),
        none=table_of(
            neighbourhood,
            run,
            {"kind": "no_row", "reason": {"kind": "factory_failed", "message": "m"}},
        ),
    )


def test_table_of_runs_must_give_back_every_verdict_fixture_row_and_only_its_runs_rows() -> None:
    fixture = read_verdict()
    claims = [
        c["claim"]
        for c in reversed(to_model(fixture["model"])["claims"])
        if c["kind"] == "declared"
    ]
    # The first declared claim with each ID, as TS's `find`.
    declared = {c["id"]: c for c in claims}
    distinct = list({r: None for case in fixture["cases"] for r in rows_of(case["run"])})
    checked = [convert(row, declared) for row in distinct]
    converted = [c for c in checked if c is not None]
    assert len(converted) == 834
    assert len(checked) - len(converted) == 75
    lost = [
        c.row
        for c in converted
        if c.none
        or any(
            next((got.outcome for got in b if got.key() == c.row.key()), None) != c.row.outcome
            for b in c.back
        )
    ]
    assert lost == []
    extra = [
        c.row for c in converted if any(sorted(r.key() for r in b) != c.expected for b in c.back)
    ]
    assert extra == []


def test_table_of_runs_must_refuse_a_control_run_whose_control_isnt_the_neighbourhoods() -> None:
    claim: Claim = {
        "key": 2,
        "id": "geo_c",
        "interface": {"key": 1, "about": "geo"},
        "control": NO_CONTROL,
        "faithful": [],
        "form": {"kind": "statement", "fails_if": []},
    }
    with pytest.raises(_core.BindingError) as refused:
        _ = table_of(
            {"claim": claim, "control": None}, {"kind": "control", "control": "k"}, rows([])
        )
    assert str(refused.value) == "nmax: a run of control k, which isn't claim geo_c's control"
