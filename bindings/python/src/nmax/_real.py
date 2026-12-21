"""The real tier (Decisions 33, 37 and 43, TS's `realTier`): one real value, made by the
subject's `real`; its version probe, once, on that value; each run in `plan`'s order (the
control, the real run, perturbations, in-process runs) while it lives; then its teardown. The
core decides what to skip (`real_skip`), what a failed `real` or a teardown that raised leaves,
and the version check (`judge_real`). What ends the session tears the real value down first."""

from __future__ import annotations

from collections.abc import Callable
from typing import cast

import nmax._core as _core
from nmax._dto import DeclaredVersion, Judged, Neighbourhood, PlannedRun, Probed, RealValue, RunId
from nmax._dto import Run as RunRecord
from nmax._records import Perturbation, Subject
from nmax._runs import (
    OK,
    AnyClaim,
    ended,
    make,
    raised,
    run_body,
    run_on,
    stand_in,
    tear_down,
    tear_down_ending,
    wrong_worlds,
)
from nmax._shape import found
from nmax._thrown import ends_session, place_of

Announce = Callable[[str], None]


def _perturbation(claim: AnyClaim, world: str) -> Perturbation[object]:
    """The perturbation `world` among those `claim` names."""
    matches = [p for p in wrong_worlds(claim) if isinstance(p, Perturbation) and p.id == world]
    if not matches:
        raise RuntimeError(
            f"nmax: internal: no perturbation {world} for a planned run of {claim.id}"
        )
    return matches[0]


IMMUTABLE_SCALARS: tuple[type, ...] = (type(None), bool, int, float, complex, str, bytes)


def _immutable(value: object) -> bool:
    """Whether nothing can mutate `value`: an immutable scalar, or a tuple or frozenset of them,
    by exact type (a subclass's instance may carry a mutable `__dict__`). Python shares one object
    for equal immutables (interned strings, small ints, `None`), and no copy makes a new one."""
    if type(value) in IMMUTABLE_SCALARS:
        return True
    if type(value) in (tuple, frozenset):
        return all(_immutable(v) for v in cast("tuple[object, ...] | frozenset[object]", value))
    return False


def _own_value(p: Perturbation[object], real: object) -> Callable[[object], str | None]:
    """Refuses a perturbation's value that is the real value itself (Decision 37: a perturbation
    makes a new value). The refusal comes after the factory ran, so a mutation it made has
    already reached the real value and carries into later runs. An immutable real value can't
    be mutated, so it may be passed on unchanged (a perturbation that changes the environment
    and yields the URL it was given). A copy of the real value passes; a mutated real value
    returned as a copy isn't detected (no `&T`)."""

    def refused(value: object) -> str | None:
        if value is real and not _immutable(real):
            return (
                f"perturbation {p.id} returned the real value itself; a perturbation must return "
                "a new value"
            )
        return None

    return refused


def _on_real_value(claim: AnyClaim, run: RunId, real: object) -> RunRecord:
    """A run of `claim`'s body (or its control's) on the real value itself, not torn down."""
    live, body = run_body(claim, real)
    return {
        "run": run,
        "result": {"kind": "rows", "events": live.events, "errors": live.errors},
        "dispose": OK,
        "at": body.at,
        "backtrace": body.backtrace,
    }


def _real_run(claim: AnyClaim, run: RunId, real: object) -> RunRecord:
    """One real-tier run while the real value lives."""
    match run["kind"]:
        case "control":
            if claim.control is None:
                raise RuntimeError(
                    f"nmax: internal: a control run of {claim.id}, which names no control"
                )
            return _on_real_value(claim.control, run, real)
        case "real":
            return _on_real_value(claim, run, real)
        case "perturbation":
            p = _perturbation(claim, str(run.get("perturbation")))
            return run_on(
                claim, run, p.name, p.factory, real, stubs=False, refused=_own_value(p, real)
            )
        case "in_process":
            world = stand_in(claim, str(run.get("world")))
            return run_on(claim, run, world.name, world.factory, stubs=True)
        case kind:
            raise RuntimeError(f"nmax: internal: a {kind} run in the real tier of {claim.id}")


def _probe(subject: Subject[object], real: object) -> Probed:
    """The subject's version probe on the real value: its answer as returned, or why it failed
    (it raised, or answered something that isn't a `str`). No probe: `no_probe`."""
    probe = subject.version_probe
    if probe is None:
        return {"kind": "no_probe"}
    try:
        answer = cast(object, probe(real))
    except BaseException as e:
        if ends_session(e):
            raise
        return {"kind": "failed", "message": raised(e), "at": place_of(e)}
    if isinstance(answer, str):
        return {"kind": "answered", "answer": answer}
    return {"kind": "failed", "message": f"answered {found(answer)}, not a string", "at": None}


def _runs(
    claim: AnyClaim, n: Neighbourhood, planned: list[PlannedRun], real: object, announce: Announce
) -> list[RunRecord]:
    """Each planned run on the real value, or the core's reason to skip it."""
    runs: list[RunRecord] = []
    for p in planned:
        run = p["run"]
        scheduled = _core.real_skip(n, run, runs)
        if scheduled["kind"] == "skip":
            no_row: RunRecord = {
                "run": run,
                "result": {"kind": "no_row", "reason": scheduled["reason"]},
                "dispose": OK,
                "at": None,
                "backtrace": None,
            }
            runs.append(no_row)
            continue
        announce(_core.announce(claim.id, run))
        runs.append(_real_run(claim, run, real))
    return runs


def _without_real_value(
    claim: AnyClaim, n: Neighbourhood, declared: DeclaredVersion, e: BaseException
) -> tuple[list[RunRecord], Judged]:
    """`real` raised: no run happens, and the probe isn't called."""
    at = ended(e)
    failed: RealValue = {
        "kind": "failed",
        "message": raised(e),
        "at": at.at,
        "backtrace": at.backtrace,
    }
    probe: Probed = (
        {"kind": "no_probe"} if claim.subject.version_probe is None else {"kind": "not_run"}
    )
    return [], _core.judge_real(n, failed, [], {"declared": declared, "probe": probe})


def real_tier(
    claim: AnyClaim,
    n: Neighbourhood,
    planned: list[PlannedRun],
    declared: DeclaredVersion,
    announce: Announce,
) -> tuple[list[RunRecord], Judged]:
    """The real tier's runs, as passed to the core, and its judgement."""
    real = claim.subject.real
    name = getattr(real, "__name__", "real")
    try:
        made = make(name, real, stubs=False)
    except BaseException as e:
        if ends_session(e):
            raise
        return _without_real_value(claim, n, declared, e)
    try:
        probe = _probe(claim.subject, made.value)
        runs = _runs(claim, n, planned, made.value, announce)
    except BaseException as ending:
        tear_down_ending(name, made, ending)
        raise
    dispose, torn = tear_down(name, made)
    value: RealValue = {
        "kind": "made",
        "dispose": dispose,
        "at": torn.at,
        "backtrace": torn.backtrace,
    }
    return runs, _core.judge_real(n, value, runs, {"declared": declared, "probe": probe})
