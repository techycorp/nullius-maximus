"""`nmax.run_claim` (writer's call 7): validates a claim's neighbourhood, runs each run `plan`
names (the fast tier: each on a fresh value its factory makes, torn down after its body), and
judges them, all through the core. No pytest import: a consumer's own harness calls it
(Decision 34)."""

from __future__ import annotations

from collections.abc import Callable
from dataclasses import dataclass
from typing import Literal, TypeVar, cast

import nmax._core as _core
from nmax._dto import Judged, Neighbourhood, PlannedRun, RunId
from nmax._dto import Run as RunRecord
from nmax._plain import claim_data, header, neighbourhood
from nmax._real import real_tier
from nmax._records import Claim
from nmax._runs import AnyClaim, run_on, stand_in

T = TypeVar("T")
Tier = Literal["fast", "real"]
Announce = Callable[[str], None]


@dataclass(frozen=True)
class ClaimReport:
    """A claim's judged runs: green, or the red text (the header, the reasons, the block)."""

    green: bool
    message: str | None
    """The red text: the header, the reasons, then the block of runs if any ran."""
    block: str | None
    """The block of runs; `None` when nothing ran (an invalid neighbourhood)."""
    site_notes: tuple[str, ...]
    fast_tier_notes: tuple[str, ...]
    version_note: str | None
    runs: tuple[RunRecord, ...]
    """Each run as recorded and passed to `judge`."""


def _fast_run(claim: AnyClaim, run: RunId) -> RunRecord:
    match run["kind"]:
        case "faithful" | "wrong_world":
            world = stand_in(claim, str(run.get("world")))
            return run_on(claim, run, world.name, world.factory, stubs=True)
        case "unreachable":
            unreachable = claim.subject.unreachable
            name = getattr(unreachable, "__name__", "unreachable")
            return run_on(claim, run, name, unreachable, stubs=True)
        case kind:
            raise RuntimeError(f"nmax: internal: a {kind} run in the fast tier of {claim.id}")


def _fast_tier(
    claim: AnyClaim, n: Neighbourhood, planned: list[PlannedRun], announce: Announce
) -> tuple[list[RunRecord], Judged]:
    runs: list[RunRecord] = []
    for p in planned:
        announce(_core.announce(claim.id, p["run"]))
        runs.append(_fast_run(claim, p["run"]))
    return runs, _core.judge(n, "fast", runs)


def _ignore(line: str) -> None:
    _ = line


def run_claim(claim: Claim[T], tier: Tier, *, announce: Announce = _ignore) -> ClaimReport:
    """Runs `claim`'s test in `tier` and judges it; `announce` gets each run's name before it
    starts. Any claim's value type: the runs never look at the value."""
    return _run(cast(AnyClaim, claim), tier, announce)


def _run(claim: AnyClaim, tier: Tier, announce: Announce) -> ClaimReport:
    n = neighbourhood(claim)
    head = header(claim)
    validated = _core.validate(n)
    failure = validated["failure"]
    if failure is not None:
        text = _core.red_text(head, {"text": failure, "version_field": {"kind": "declared"}}, None)
        return ClaimReport(False, text, None, (), (), None, ())
    planned = _core.plan(claim_data(claim), tier)
    runs, judged = (
        _fast_tier(claim, n, planned, announce)
        if tier == "fast"
        else real_tier(claim, n, planned, claim.version, announce)
    )
    red = judged["failure"]
    message = (
        None
        if red is None
        else _core.red_text(
            head, {"text": red, "version_field": judged["version_field"]}, judged["block"]
        )
    )
    return ClaimReport(
        green=judged["green"],
        message=message,
        block=judged["block"],
        site_notes=tuple(judged["site_notes"]),
        fast_tier_notes=tuple(judged["fast_tier_notes"]),
        version_note=judged["version_note"],
        runs=tuple(runs),
    )
