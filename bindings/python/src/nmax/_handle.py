"""The run handle (writer's call 8), bound to one run's record: `with t.clause("K") as k:` and
`with t.asserting():` append events (clause, site, passed or failed with its cause and place)
and errors to the record, which the core folds in `judge`. Once the body returns or raises the
record is sealed: a later call raises `RunError` and records nothing.

An exception a block raised that the handle recorded is marked in the run's record, by identity,
so the runner doesn't record it again when it reaches the body's end (TS's branding). This
module reads the stack (the sites), so it stays out of the gate's beartype claw."""

from __future__ import annotations

from dataclasses import dataclass, field
from types import TracebackType
from typing import Literal

from nmax._dto import Errored, Event, OutcomeFailed
from nmax._errors import RunError
from nmax._thrown import (
    cause_of,
    ends_session,
    is_assertion_failure,
    outcome_of,
    place_of,
    site_here,
)

IMPLICIT = "statement"
"""The core's ID of a claim's one implicit clause, declared with `statement`."""


@dataclass
class Live:
    """A run's record while its body runs."""

    claim: str
    named: tuple[str, ...] | None
    events: list[Event] = field(default_factory=list[Event])
    errors: list[Errored] = field(default_factory=list[Errored])
    depth: int = 0
    sealed: bool = False
    marked: list[BaseException] = field(default_factory=list[BaseException])


def is_marked(live: Live, e: BaseException) -> bool:
    return any(m is e for m in live.marked)


def _mark(live: Live, e: BaseException) -> None:
    live.marked.append(e)


def _refused(live: Live, what: str) -> RunError:
    e = RunError(f"nmax: {what}: the run is errored (its cause is in the claim's report)")
    _mark(live, e)
    return e


def _passed(clause: str, site: str | None) -> Event:
    return {"clause": clause, "site": site, "outcome": {"kind": "passed"}}


def _failed(clause: str, site: str | None, e: BaseException) -> Event:
    outcome: OutcomeFailed = {"kind": "failed", "cause": cause_of(e), "at": place_of(e)}
    return {"clause": clause, "site": site, "outcome": outcome}


def _not_a_failure(who: str, e: BaseException) -> Errored:
    """Why an exception that isn't an assertion failure, raised in `who`'s block, errors the run."""
    outcome = outcome_of(e)
    text = (
        f"{who}: the assertion raised {cause_of(e)}, not an assertion failure"
        if outcome is None
        else f"{who}: {outcome}"
    )
    return {"kind": "cause", "text": text}


class Clause:
    """`with t.clause("K") as k:`: an assertion failure in the block fails K and is suppressed,
    so the body goes on; anything else errors the run and propagates. `k.passed` after."""

    def __init__(self, live: Live, name: str) -> None:
        self._live: Live = live
        self._name: str = name
        self._site: str | None = None
        self._nested: bool = False
        self.passed: bool = False

    def __enter__(self) -> Clause:
        live, k = self._live, self._name
        if live.sealed:
            raise RunError(f"nmax: clause {k} asserted after its run ended")
        self._site = site_here()
        if live.named is None or k not in live.named:
            live.errors.append({"kind": "undeclared_clause", "claim": live.claim, "clause": k})
            raise _refused(live, f"t.clause({k})")
        if live.depth > 0:
            # As Rust and TS: flagged, and the block is an assertion of the outer clause.
            live.errors.append({"kind": "nested_clause", "clause": k})
            self._nested = True
            self.passed = True
            return self
        live.depth += 1
        return self

    def __exit__(
        self, kind: type[BaseException] | None, e: BaseException | None, tb: TracebackType | None
    ) -> bool:
        live, k = self._live, self._name
        if self._nested:
            return False
        live.depth -= 1
        if e is None:
            live.events.append(_passed(k, self._site))
            self.passed = True
            return False
        if is_marked(live, e) or ends_session(e):
            return False
        if is_assertion_failure(e):
            live.events.append(_failed(k, self._site, e))
            return True
        live.errors.append(_not_a_failure(f"clause {k}", e))
        _mark(live, e)
        return False


class Asserting:
    """`with t.asserting():`, a claim's one implicit clause: a failure is recorded and
    propagates, ending the run unless the body catches it."""

    def __init__(self, live: Live) -> None:
        self._live: Live = live
        self._site: str | None = None

    def __enter__(self) -> None:
        live = self._live
        if live.sealed:
            raise RunError("nmax: t.asserting asserted after its run ended")
        self._site = site_here()
        if live.named is not None:
            live.errors.append({"kind": "unnamed_asserting"})

    def __exit__(
        self, kind: type[BaseException] | None, e: BaseException | None, tb: TracebackType | None
    ) -> Literal[False]:
        live = self._live
        implicit = live.named is None
        if e is None:
            if implicit:
                live.events.append(_passed(IMPLICIT, self._site))
            return False
        if is_marked(live, e) or ends_session(e):
            return False
        if is_assertion_failure(e):
            if implicit:
                live.events.append(_failed(IMPLICIT, self._site, e))
        else:
            live.errors.append(_not_a_failure("t.asserting", e))
        _mark(live, e)
        return False


class Handle:
    """A claim's run handle, `t`: `nmax.Run`."""

    def __init__(self, live: Live) -> None:
        self._live: Live = live

    def clause(self, name: str) -> Clause:
        return Clause(self._live, name)

    def asserting(self) -> Asserting:
        return Asserting(self._live)
