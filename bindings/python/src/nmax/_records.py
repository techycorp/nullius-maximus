"""The declarations, as nmax makes them: each a frozen record, compared by identity (writer's
call 13: identity across the binding is an integer key per object). The public objects users
pass around are these records."""

from __future__ import annotations

import itertools
from collections.abc import Callable, Iterator
from contextlib import AbstractContextManager
from dataclasses import dataclass, field
from typing import Generic, TypeVar

from nmax._dto import DeclaredVersion
from nmax._factory import Factory, made
from nmax._run import Run

T = TypeVar("T")

_keys = itertools.count(1)


def next_key() -> int:
    """A declaration's integer key, given when it is declared."""
    return next(_keys)


@dataclass(frozen=True, eq=False)
class Subject(Generic[T]):
    """The outside system a claim is about, with its real and unreachable values."""

    key: int
    about: str
    real: Factory[T] = field(repr=False)
    unreachable: Factory[T] = field(repr=False)
    version_probe: Callable[[T], str] | None = field(repr=False)


@dataclass(frozen=True, eq=False)
class Assumption:
    """A belief nothing checks, recorded so it stays visible."""

    key: int
    id: str
    name: str
    about: str
    statement: str
    context: str


@dataclass(frozen=True, eq=False)
class StandIn(Generic[T]):
    """A value made without the real subject (`@nmax.stand_in`)."""

    key: int
    id: str
    name: str
    subject: Subject[T]
    factory: Factory[T] = field(repr=False)
    depends_on: tuple[Assumption, ...]

    def use(self) -> AbstractContextManager[T]:
        """The stand-in's value for a `with` block; its teardown runs when the block ends."""
        return made(self.name, self.factory)


@dataclass(frozen=True, eq=False)
class OwnCodeStandIn(Generic[T]):
    """A stand-in for our own code (S4 a, `@nmax.own_code_stand_in`): no subject, no claims."""

    key: int
    id: str
    name: str
    factory: Factory[T] = field(repr=False)

    def use(self) -> AbstractContextManager[T]:
        """The stand-in's value for a `with` block; its teardown runs when the block ends."""
        return made(self.name, self.factory)


@dataclass(frozen=True, eq=False)
class Perturbation(Generic[T]):
    """The real subject set up differently: a wrong world of the real tier."""

    key: int
    id: str
    name: str
    subject: Subject[T]
    factory: Callable[[T], T] | Callable[[T], Iterator[T]] = field(repr=False)


WrongWorld = StandIn[T] | Perturbation[T]


@dataclass(frozen=True, eq=False)
class Exact:
    """`nmax.exact("…", …)`: a version given as opaque values, kept as found until checked."""

    values: tuple[object, ...]


@dataclass(frozen=True)
class Clause(Generic[T]):
    """A named clause: its text, the clauses it needs, and its wrong worlds."""

    name: str
    text: str
    needs: tuple[str, ...]
    fails_if: tuple[StandIn[T] | Perturbation[T], ...]


@dataclass(frozen=True)
class Statement(Generic[T]):
    """One implicit clause."""

    statement: str
    fails_if: tuple[StandIn[T] | Perturbation[T], ...]


@dataclass(frozen=True)
class Named(Generic[T]):
    clauses: tuple[Clause[T], ...]


@dataclass(frozen=True, eq=False)
class Claim(Generic[T]):
    """A tested claim, as another claim's `control` names it."""

    key: int
    id: str
    name: str
    subject: Subject[T]
    form: Statement[T] | Named[T]
    scope: str
    version: DeclaredVersion
    depends_on: tuple[Assumption, ...]
    control: Claim[T] | None
    faithful: tuple[StandIn[T], ...]
    body: Callable[[T, Run], None] = field(repr=False)


@dataclass(frozen=True)
class Source:
    """One source: a page and an exact quote from it."""

    url: str
    quote: str


@dataclass(frozen=True, eq=False)
class SourceClaim:
    """A claim whose evidence is exact quotes from the subject's own pages."""

    key: int
    id: str
    name: str
    about: str
    statement: str
    scope: str
    version: DeclaredVersion
    depends_on: tuple[Assumption, ...]
    sources: tuple[Source, ...]
