"""The public declarations (writer's call 7). At run time each takes `**options` and passes what
was found to the core's checks, so an omitted or misspelt key gets the core's message, not
Python's `TypeError`; the typed signatures below (`_*Fn`) give the type checkers the same rules
where Python's types can say them (writer's call 17). `claim`, `source` and `assumption` also
register (`_registration`): this module reads the stack through it, so it stays out of the
gate's beartype claw."""

from __future__ import annotations

from collections.abc import Callable, Iterator, Mapping, Sequence
from typing import TYPE_CHECKING, Protocol, TypedDict, TypeVar, cast, overload

import nmax._declare as _declare
import nmax._registration as _registration
from nmax._factory import Factory
from nmax._records import (
    Assumption,
    Claim,
    Exact,
    OwnCodeStandIn,
    Perturbation,
    SourceClaim,
    StandIn,
    Subject,
)
from nmax._run import Run

if TYPE_CHECKING:
    from _pytest.fixtures import FixtureFunctionDefinition

T = TypeVar("T")

Version = str | Exact
WrongWorld = StandIn[T] | Perturbation[T]
Body = Callable[[T, Run], None]


class SourcePair(TypedDict):
    """One source: a page and an exact quote from it."""

    url: str
    quote: str


class _SubjectFn(Protocol):
    def __call__(
        self,
        *,
        about: str,
        real: Factory[T],
        unreachable: Factory[T],
        version_probe: Callable[[T], str] | None = None,
    ) -> Subject[T]: ...


class _StandInFn(Protocol):
    def __call__(
        self, subject: Subject[T], /, *, depends_on: Sequence[Assumption] = ...
    ) -> Callable[[Factory[T]], StandIn[T]]: ...


class _PerturbationFn(Protocol):
    def __call__(
        self, subject: Subject[T], /
    ) -> Callable[[Callable[[T], T] | Callable[[T], Iterator[T]]], Perturbation[T]]: ...


class _ClaimFn(Protocol):
    @overload
    def __call__(
        self,
        subject: Subject[T],
        /,
        *,
        statement: str,
        scope: str,
        version: Version,
        control: Claim[T] | None,
        fails_if: Sequence[WrongWorld[T]],
        faithful: Sequence[StandIn[T]] = ...,
        depends_on: Sequence[Assumption] = ...,
    ) -> Callable[[Body[T]], Claim[T]]: ...

    @overload
    def __call__(
        self,
        subject: Subject[T],
        /,
        *,
        clauses: Mapping[str, str],
        scope: str,
        version: Version,
        control: Claim[T] | None,
        fails_if: Mapping[str, Sequence[WrongWorld[T]]],
        needs: Mapping[str, Sequence[str]] = ...,
        faithful: Sequence[StandIn[T]] = ...,
        depends_on: Sequence[Assumption] = ...,
    ) -> Callable[[Body[T]], Claim[T]]: ...


class _AssumptionFn(Protocol):
    def __call__(self, name: str, /, *, about: str, statement: str, context: str) -> Assumption: ...


class _SourceFn(Protocol):
    def __call__(
        self,
        name: str,
        /,
        *,
        about: str,
        statement: str,
        scope: str,
        version: Version,
        sources: Sequence[SourcePair],
        depends_on: Sequence[Assumption] = ...,
    ) -> SourceClaim: ...


class _OwnCodeStandInFn(Protocol):
    """A stand-in for our own code (S4 a): may install stubs, takes no claims, has no runs."""

    # A generator factory first: its value is what it yields (writer's call 11).
    @overload
    def __call__(self, factory: Callable[[], Iterator[T]], /) -> OwnCodeStandIn[T]: ...

    @overload
    def __call__(self, factory: Callable[[], T], /) -> OwnCodeStandIn[T]: ...


class _ExactFn(Protocol):
    def __call__(self, value: str, /, *values: str) -> Exact: ...


def _subject(**options: object) -> Subject[object]:
    return _declare.subject(options)


def _stand_in(subject: object, /, **options: object) -> Callable[[object], StandIn[object]]:
    def decorate(factory: object) -> StandIn[object]:
        return _declare.stand_in(subject, factory, options)

    return decorate


def _own_code_stand_in(factory: object) -> OwnCodeStandIn[object]:
    return _declare.own_code_stand_in(factory)


def _perturbation(
    subject: object, /, **options: object
) -> Callable[[object], Perturbation[object]]:
    def decorate(factory: object) -> Perturbation[object]:
        return _declare.perturbation(subject, factory, options)

    return decorate


def _claim(subject: object, /, **options: object) -> Callable[[object], Claim[object]]:
    def decorate(body: object) -> Claim[object]:
        frame = _registration.caller()
        made = _declare.claim(subject, body, options, _declare.module_of(frame.f_globals))
        _registration.place(made, "nmax.claim", frame)
        return made

    return decorate


def _assumption(name: object, /, **options: object) -> Assumption:
    frame = _registration.caller()
    made = _declare.assumption(name, options, _declare.module_of(frame.f_globals))
    _registration.place(made, "nmax.assumption", frame)
    return made


def _source(name: object, /, **options: object) -> SourceClaim:
    frame = _registration.caller()
    made = _declare.source(name, options, _declare.module_of(frame.f_globals))
    _registration.place(made, "nmax.source", frame)
    return made


def _exact(*values: object) -> Exact:
    return _declare.exact(values)


def fixture(stand_in: StandIn[T] | OwnCodeStandIn[T]) -> FixtureFunctionDefinition:
    """A pytest fixture giving the stand-in's value (`geo = nmax.fixture(faithful_geo)`), named
    by the attribute it is bound to; its teardown runs after the test."""
    # Imported here so that `import nmax` doesn't import pytest: `nmax.run_claim`'s harness runs
    # without it (writer's call 7).
    import pytest

    def value() -> Iterator[T]:
        with stand_in.use() as made:
            yield made

    return pytest.fixture(value)


subject = cast(_SubjectFn, _subject)
stand_in = cast(_StandInFn, _stand_in)
own_code_stand_in = cast(_OwnCodeStandInFn, _own_code_stand_in)
perturbation = cast(_PerturbationFn, _perturbation)
claim = cast(_ClaimFn, _claim)
assumption = cast(_AssumptionFn, _assumption)
source = cast(_SourceFn, _source)
exact = cast(_ExactFn, _exact)
