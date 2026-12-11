"""One run of a claim's body, shared by both tiers: a factory's value (writer's call 11), the body
on it with a fresh handle, the teardown, and the record passed to the core."""

from __future__ import annotations

import inspect
from collections.abc import Callable, Iterator
from contextlib import nullcontext
from dataclasses import dataclass
from typing import cast

from nmax._allowance import allowing
from nmax._dto import Dispose, Errored, RunId
from nmax._dto import Run as RunRecord
from nmax._factory import first, teardown
from nmax._handle import Handle, Live, is_marked
from nmax._records import Claim, Named, Perturbation, StandIn
from nmax._thrown import backtrace_of, cause_of, ends_session, outcome_of, place_of

AnyClaim = Claim[object]
Refusal = Callable[[object], str | None]

OK: Dispose = {"kind": "ok"}


@dataclass(frozen=True)
class Ended:
    """Where a run ended abnormally, when it did."""

    at: str | None = None
    backtrace: str | None = None


def ended(e: BaseException) -> Ended:
    return Ended(place_of(e), backtrace_of(e))


def raised(e: BaseException) -> str:
    """What raised `e` errors with: pytest's outcome refused (writer's call 10), or its cause."""
    outcome = outcome_of(e)
    return cause_of(e) if outcome is None else outcome


def _errored(e: BaseException) -> Errored:
    outcome = outcome_of(e)
    if outcome is None:
        return {"kind": "threw", "message": cause_of(e)}
    return {"kind": "cause", "text": outcome}


def run_body(claim: AnyClaim, value: object) -> tuple[Live, Ended]:
    """Runs `claim`'s body on `value` with a fresh handle; seals the record when it returns or
    raises. What the handle hasn't recorded already errors the run."""
    named = tuple(k.name for k in claim.form.clauses) if isinstance(claim.form, Named) else None
    live = Live(claim.id, named)
    try:
        claim.body(value, Handle(live))
    except BaseException as e:
        live.sealed = True
        if ends_session(e):
            raise
        if not is_marked(live, e):
            live.errors.append(_errored(e))
        return live, ended(e)
    live.sealed = True
    return live, Ended()


@dataclass(frozen=True)
class Made:
    """A factory's value, and its generator when it has a teardown."""

    value: object
    steps: Iterator[object] | None


def make(name: str, factory: Callable[..., object], *args: object, stubs: bool) -> Made:
    """`factory(*args)`'s value: what it returns, or what it yields first; under strict mode's
    allowance when it `stubs` (a stand-in's or `unreachable`, not `real` or a perturbation)."""
    with allowing() if stubs else nullcontext():
        if not inspect.isgeneratorfunction(factory):
            return Made(factory(*args), None)
        steps = cast(Iterator[object], factory(*args))
        return Made(first(name, steps), steps)


def tear_down(name: str, made: Made) -> tuple[Dispose, Ended]:
    """Runs `made`'s teardown, if any; what it raises is recorded, not raised."""
    if made.steps is None:
        return OK, Ended()
    try:
        teardown(name, made.steps)
    except BaseException as e:
        if ends_session(e):
            raise
        return {"kind": "threw", "message": raised(e)}, ended(e)
    return OK, Ended()


def tear_down_ending(name: str, made: Made, ending: BaseException) -> None:
    """Tears the value down while `ending` ends the session; a teardown that raises is noted on
    `ending` (3.11's notes) and never replaces it."""
    if made.steps is None:
        return
    try:
        teardown(name, made.steps)
    except BaseException as e:
        # `add_note` is 3.11's (PEP 678); on 3.10 the teardown's error is dropped.
        add_note = cast("Callable[[str], None] | None", getattr(ending, "add_note", None))
        if add_note is not None:
            add_note(f"nmax: the teardown of `{name}` also raised {raised(e)}")


def no_row(run: RunId, message: str, dispose: Dispose, at: Ended) -> RunRecord:
    """A run whose factory failed: no row, the factory's cause."""
    return {
        "run": run,
        "result": {"kind": "no_row", "reason": {"kind": "factory_failed", "message": message}},
        "dispose": dispose,
        "at": at.at,
        "backtrace": at.backtrace,
    }


def _accepted(value: object) -> str | None:
    _ = value
    return None


def run_on(
    claim: AnyClaim,
    run: RunId,
    name: str,
    factory: Callable[..., object],
    *args: object,
    stubs: bool,
    refused: Refusal = _accepted,
) -> RunRecord:
    """One run on a fresh value, `factory(*args)`: the factory (`stubs`: under strict mode's
    allowance), the body, the teardown. A factory that raises, or a value `refused` names, leaves
    no row; a teardown that raises spoils the run (the core joins it after its cause)."""
    try:
        made = make(name, factory, *args, stubs=stubs)
    except BaseException as e:
        if ends_session(e):
            raise
        return no_row(run, raised(e), OK, ended(e))
    refusal = refused(made.value)
    if refusal is not None:
        dispose, torn = tear_down(name, made)
        return no_row(run, refusal, dispose, torn)
    try:
        live, body = run_body(claim, made.value)
    except BaseException as ending:
        # What ends the session still tears the value down first, as a `with` block would.
        tear_down_ending(name, made, ending)
        raise
    dispose, torn = tear_down(name, made)
    last = torn if torn.at is not None else body
    return {
        "run": run,
        "result": {"kind": "rows", "events": live.events, "errors": live.errors},
        "dispose": dispose,
        "at": last.at,
        "backtrace": last.backtrace,
    }


def wrong_worlds(claim: AnyClaim) -> list[StandIn[object] | Perturbation[object]]:
    """The wrong worlds `claim` names (unique by ID once `validate` passed)."""
    if isinstance(claim.form, Named):
        return [w for k in claim.form.clauses for w in k.fails_if]
    return list(claim.form.fails_if)


def stand_in(claim: AnyClaim, world: str) -> StandIn[object]:
    """The stand-in `world` among those `claim` names."""
    found = [
        s
        for s in [*claim.faithful, *wrong_worlds(claim)]
        if isinstance(s, StandIn) and s.id == world
    ]
    if not found:
        raise RuntimeError(f"nmax: internal: no stand-in {world} for a planned run of {claim.id}")
    return found[0]
