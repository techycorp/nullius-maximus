"""A toy geocoder for the red corpus, crates/nmax-negative/src/toy.rs's counterpart: one value
per kind, and the subject GEO."""

from dataclasses import dataclass
from typing import Literal

import nmax

Kind = Literal["faithful", "always_ok", "always_zero", "denied", "down"]


@dataclass(frozen=True)
class Geo:
    kind: Kind

    def geocode(self, address: str) -> str:
        match self.kind:
            case "faithful":
                return "ZERO_RESULTS" if address == "nowhere" else "OK"
            case "always_ok":
                return "OK"
            case "always_zero":
                return "ZERO_RESULTS"
            case "denied":
                return "REQUEST_DENIED"
            case "down":
                raise ConnectionError("connection refused")


def geo(kind: Kind) -> Geo:
    return Geo(kind)


GEO = nmax.subject(
    about="toy:geocoder", real=lambda: geo("faithful"), unreachable=lambda: geo("down")
)
