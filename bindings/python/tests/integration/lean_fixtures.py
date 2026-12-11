"""The Lean fixtures (spec/lean/fixtures, format v5) as the binding's plain data, as
bindings/node/ts/tests/support/fixtures.ts reads them. Each tested claim a declaration can say goes
through the declaration shape (`Claim`, the one `judge`'s neighbourhoods use); a source claim, and a
tested claim listing a wrong world or a need under a clause it doesn't declare, go in the model's
own shape (`RawClaim`) and are counted. Lean's run table is already the binding's."""

from __future__ import annotations

import itertools
import json
from collections.abc import Callable, Iterator, Mapping
from pathlib import Path
from typing import Literal, TypedDict, cast

from nmax._dto import (
    Claim,
    ControlRef,
    Interface,
    Model,
    ModelClaim,
    NamedClause,
    Need,
    RawClaim,
    RunTable,
    World,
    WrongWorld,
)

FIXTURES = Path(__file__).resolve().parents[4] / "spec" / "lean" / "fixtures"


class Shape(TypedDict):
    id: str
    about: str


class FailsIf(TypedDict):
    clause: str
    stand_in: str


class Perturbs(TypedDict):
    clause: str
    perturbation: str


class TestedEvidence(TypedDict):
    kind: Literal["verified.test"]
    control: str | None
    faithful: list[str]
    fails_if: list[FailsIf]
    perturbs: list[Perturbs]


class SourceEvidence(TypedDict):
    kind: Literal["unverified.source"]


class FixtureClaim(TypedDict):
    id: str
    about: str
    clauses: list[str]
    needs: list[Need]
    evidence: TestedEvidence | SourceEvidence


class FixtureModel(TypedDict):
    claims: list[FixtureClaim]
    stand_ins: list[Shape]
    perturbations: list[Shape]
    unreachable: list[str]


class ValidateCase(TypedDict):
    name: str
    has_duplicate_ids: bool
    model: FixtureModel
    errors: list[dict[str, str]]


class VerdictOf(TypedDict):
    claim: str
    fast: bool
    real_tier: bool


class VerdictCase(TypedDict):
    name: str
    run: RunTable
    verdicts: list[VerdictOf]


class ValidateFile(TypedDict):
    format: Literal["v5"]
    cases: list[ValidateCase]


class VerdictFile(TypedDict):
    format: Literal["v5"]
    model: FixtureModel
    cases: list[VerdictCase]


def parse_fixture(name: str, text: str) -> dict[str, object]:
    """A fixture file's text, refused unless its format is v5, like the Rust reader."""
    parsed = cast(dict[str, object], json.loads(text))
    found = parsed.get("format")
    if found != "v5":
        raise ValueError(f'{name}.format: {json.dumps(found)}, expected "v5"')
    return parsed


def read_validate() -> ValidateFile:
    name = "validate.json"
    return cast(ValidateFile, cast(object, parse_fixture(name, (FIXTURES / name).read_text())))


def read_verdict() -> VerdictFile:
    name = "verdict.json"
    return cast(VerdictFile, cast(object, parse_fixture(name, (FIXTURES / name).read_text())))


Raw = Literal["source claim", "under an undeclared clause"]
Dangling = Literal["control", "world"]


def raw_reason(c: FixtureClaim) -> Raw | None:
    """Why a claim is passed in the model's own shape, if it is."""
    ev = c["evidence"]
    if ev["kind"] == "unverified.source":
        return "source claim"
    under = [
        *(e["clause"] for e in ev["fails_if"]),
        *(e["clause"] for e in ev["perturbs"]),
        *(n["clause"] for n in c["needs"]),
    ]
    return "under an undeclared clause" if any(k not in c["clauses"] for k in under) else None


def _has(among: list[Shape], id_: str) -> bool:
    return any(w["id"] == id_ for w in among)


def dangling(m: FixtureModel, c: FixtureClaim) -> list[Dangling]:
    """The references in `c` to nothing in `m` (a control must be another claim)."""
    ev = c["evidence"]
    if ev["kind"] == "unverified.source":
        return []
    control = ev["control"] is not None and _first_other(m, c, ev["control"]) is None
    worlds = [
        *(g for g in ev["faithful"] if not _has(m["stand_ins"], g)),
        *(e for e in ev["fails_if"] if not _has(m["stand_ins"], e["stand_in"])),
        *(e for e in ev["perturbs"] if not _has(m["perturbations"], e["perturbation"])),
    ]
    found: list[Dangling] = ["control"] if control else []
    return found + ["world" for _ in worlds]


def _first_other(m: FixtureModel, c: FixtureClaim, id_: str) -> int | None:
    """The position of the first claim other than `c` with ID `id_`."""
    return next(
        (i for i, d in enumerate(m["claims"]) if d is not c and d["id"] == id_),
        None,
    )


def to_model(m: FixtureModel) -> Model:
    """The fixture model as the binding's model, its claims in order: an interface per `about`,
    a claim key per position, a fresh key per other object."""
    abouts = list(
        dict.fromkeys(
            [x["about"] for x in [*m["claims"], *m["stand_ins"], *m["perturbations"]]]
            + m["unreachable"]
        )
    )
    fresh: Iterator[int] = itertools.count(len(abouts) + len(m["claims"]))

    def iface(about: str) -> Interface:
        return {"key": abouts.index(about), "about": about}

    def control(c: FixtureClaim, id_: str | None) -> ControlRef:
        # The control's key: the first other claim with its ID; a dangling one gets a fresh key.
        if id_ is None:
            return {"kind": "none"}
        target = _first_other(m, c, id_)
        key = next(fresh) if target is None else len(abouts) + target
        return {"kind": "claim", "key": key, "id": id_}

    def world(id_: str, fallback: str, among: list[Shape]) -> World:
        about = next((w["about"] for w in among if w["id"] == id_), fallback)
        return {"key": next(fresh), "id": id_, "interface": iface(about), "depends_on": []}

    def named(c: FixtureClaim, ev: TestedEvidence, i: int, name: str) -> NamedClause:
        # A clause declared twice: its needs and wrong worlds go under the first.
        if c["clauses"].index(name) != i:
            return {"name": name, "needs": [], "fails_if": []}
        stand_ins: list[WrongWorld] = [
            {"kind": "stand_in", "world": world(e["stand_in"], c["about"], m["stand_ins"])}
            for e in ev["fails_if"]
            if e["clause"] == name
        ]
        perturbations: list[WrongWorld] = [
            {
                "kind": "perturbation",
                "world": world(e["perturbation"], c["about"], m["perturbations"]),
            }
            for e in ev["perturbs"]
            if e["clause"] == name
        ]
        return {
            "name": name,
            "needs": [n["needs"] for n in c["needs"] if n["clause"] == name],
            "fails_if": stand_ins + perturbations,
        }

    def declared(i: int, c: FixtureClaim, ev: TestedEvidence) -> Claim:
        return {
            "key": len(abouts) + i,
            "id": c["id"],
            "interface": iface(c["about"]),
            "control": control(c, ev["control"]),
            "faithful": [world(g, c["about"], m["stand_ins"]) for g in ev["faithful"]],
            "form": {
                "kind": "named",
                "clauses": [named(c, ev, j, name) for j, name in enumerate(c["clauses"])],
            },
        }

    def model_claim(i: int, c: FixtureClaim) -> ModelClaim:
        ev = c["evidence"]
        if raw_reason(c) is None and ev["kind"] == "verified.test":
            return {"kind": "declared", "claim": declared(i, c, ev)}
        return {"kind": "raw", "claim": raw_claim(c, control)}

    def shape(w: Shape) -> World:
        return {"key": next(fresh), "id": w["id"], "interface": iface(w["about"]), "depends_on": []}

    return {
        "claims": [model_claim(i, c) for i, c in enumerate(m["claims"])],
        "stand_ins": [shape(w) for w in m["stand_ins"]],
        "perturbations": [shape(w) for w in m["perturbations"]],
        "unreachable": [iface(a) for a in m["unreachable"]],
    }


def raw_claim(
    c: FixtureClaim, control: Callable[[FixtureClaim, str | None], ControlRef]
) -> RawClaim:
    ev = c["evidence"]
    return {
        "id": c["id"],
        "about": c["about"],
        "clauses": list(c["clauses"]),
        "needs": list(c["needs"]),
        "evidence": (
            {"kind": "source"}
            if ev["kind"] == "unverified.source"
            else {
                "kind": "tested",
                "control": control(c, ev["control"]),
                "faithful": list(ev["faithful"]),
                "fails_if": [
                    {"clause": e["clause"], "world": e["stand_in"]} for e in ev["fails_if"]
                ],
                "perturbs": [
                    {"clause": e["clause"], "world": e["perturbation"]} for e in ev["perturbs"]
                ],
            }
        ),
    }


def error_key(e: Mapping[str, object]) -> str:
    """An error as a comparable key: its rule and IDs, not its text."""
    return json.dumps({k: v for k, v in e.items() if k != "text" and v is not None}, sort_keys=True)
