"""Declarations the type-level negative cases (`cf_*.py`) use: two subjects of different types,
each kind of declaration of the first, and one stand-in of the second."""

from collections.abc import Iterator
from dataclasses import dataclass

import nmax


@dataclass(frozen=True)
class Geo:
    status: str

    def geocode(self, _address: str) -> str:
        return self.status


@dataclass(frozen=True)
class Clock:
    now: int


GEO = nmax.subject(about="toy:geocoder", real=lambda: Geo("OK"), unreachable=lambda: Geo("down"))
CLOCK = nmax.subject(about="toy:clock", real=lambda: Clock(1), unreachable=lambda: Clock(0))

stateless = nmax.assumption(
    "stateless", about="toy:geocoder", statement="s", context="a toy, read 2026-12-09"
)


@nmax.stand_in(GEO)
def zero() -> Geo:
    return Geo("ZERO_RESULTS")


@nmax.stand_in(GEO)
def faithful() -> Geo:
    return Geo("OK")


@nmax.perturbation(GEO)
def flipped(geo: Geo) -> Geo:
    return Geo(geo.status.lower())


@nmax.stand_in(CLOCK)
def frozen() -> Clock:
    return Clock(0)


@nmax.own_code_stand_in
def own() -> Iterator[Geo]:
    yield Geo("OK")


@nmax.claim(GEO, statement="s", scope="a toy", version="any", control=None, fails_if=[zero])
def known(_geo: Geo, _t: nmax.Run) -> None:
    pass
