"""A declared claim as the binding's plain data (TS's `plain.ts`): every declaration and subject
by its integer key, so two sharing an ID stay two; the declaration's texts for the report's
header."""

from __future__ import annotations

from nmax._dto import Claim as ClaimData
from nmax._dto import (
    Dependency,
    Form,
    Header,
    Interface,
    NamedClause,
    Neighbourhood,
    Stated,
    World,
    WrongWorld,
)
from nmax._records import Assumption, Claim, Named, Perturbation, StandIn, Subject

AnyClaim = Claim[object]


def _interface(s: Subject[object]) -> Interface:
    return {"key": s.key, "about": s.about}


def dependency(a: Assumption) -> Dependency:
    return {"id": a.id, "statement": a.statement}


def _world(w: StandIn[object] | Perturbation[object]) -> World:
    depends_on = [dependency(a) for a in w.depends_on] if isinstance(w, StandIn) else []
    return {"key": w.key, "id": w.id, "interface": _interface(w.subject), "depends_on": depends_on}


def _wrong_world(w: StandIn[object] | Perturbation[object]) -> WrongWorld:
    if isinstance(w, StandIn):
        return {"kind": "stand_in", "world": _world(w)}
    return {"kind": "perturbation", "world": _world(w)}


def _form(c: AnyClaim) -> Form:
    if not isinstance(c.form, Named):
        return {"kind": "statement", "fails_if": [_wrong_world(w) for w in c.form.fails_if]}
    clauses: list[NamedClause] = [
        {"name": k.name, "needs": list(k.needs), "fails_if": [_wrong_world(w) for w in k.fails_if]}
        for k in c.form.clauses
    ]
    return {"kind": "named", "clauses": clauses}


def claim_data(c: AnyClaim) -> ClaimData:
    """What `plan` takes."""
    return {
        "key": c.key,
        "id": c.id,
        "interface": _interface(c.subject),
        "control": (
            {"kind": "none"}
            if c.control is None
            else {"kind": "claim", "key": c.control.key, "id": c.control.id}
        ),
        "faithful": [_world(s) for s in c.faithful],
        "form": _form(c),
    }


def neighbourhood(c: AnyClaim) -> Neighbourhood:
    """The claim and its control's declaration, as `validate` and `judge` take them."""
    return {
        "claim": claim_data(c),
        "control": None if c.control is None else claim_data(c.control),
    }


def _stated(c: AnyClaim) -> Stated:
    if isinstance(c.form, Named):
        return {
            "kind": "clauses",
            "clauses": [{"name": k.name, "text": k.text} for k in c.form.clauses],
        }
    return {"kind": "statement", "statement": c.form.statement}


def header(c: AnyClaim) -> Header:
    """The report's header: the statement or clauses, scope, version and dependencies."""
    return {
        "stated": _stated(c),
        "scope": c.scope,
        "version": c.version,
        "depends_on": [dependency(a) for a in c.depends_on],
    }
