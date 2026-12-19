# nmax for Python

nmax checks what your tests believe about hosted services you can't run yourself, such as a payments
API or a public data feed. You write each belief as a claim in your pytest suite. nmax then checks
the evidence for it: a test against the real system, exact quotes from the system's own docs, or a
plain note that the belief is only an assumption.

## Install

```sh
pip install nmax
```

or `uv add --dev nmax`. The wheels are abi3, for manylinux_2_28 x86_64 and aarch64 and macOS arm64, with no source
distribution. To take an unreleased commit instead, see the Python guide's "From a commit":
https://github.com/techycorp/nullius-maximus/blob/master/docs/python.md#from-a-commit.

## Example

```python
from dataclasses import dataclass

import nmax


@dataclass(frozen=True)
class Geo:
    kind: str

    def geocode(self, address: str) -> str:
        if self.kind == "down":
            raise ConnectionError("connection refused")
        return "ZERO_RESULTS" if self.kind == "always_zero" or address == "nowhere" else "OK"


GEO = nmax.subject(
    about="toy:geocoder", real=lambda: Geo("faithful"), unreachable=lambda: Geo("down")
)


@nmax.stand_in(GEO)
def faithful_geo() -> Geo:
    return Geo("faithful")


@nmax.stand_in(GEO)
def always_zero_geo() -> Geo:
    return Geo("always_zero")


@nmax.claim(
    GEO,
    statement="a known address returns OK",
    scope="a toy subject in this test process: no real subject",
    version="any",
    control=None,
    faithful=[faithful_geo],
    fails_if=[always_zero_geo],
)
def known_address(g: Geo, t: nmax.Run) -> None:
    status = g.geocode("1600 Amphitheatre Parkway")
    with t.asserting():
        assert status == "OK"
```

The claim's test must pass on `faithful_geo` and fail on `always_zero_geo`. `pytest` runs its
`nmax_fast` item. `NMAX_REAL=1 pytest` adds its `nmax_real` item, which also runs the test on the
subject's `real` value.

## More

Everything else is in the repository's README: https://github.com/techycorp/nullius-maximus#readme.
The Python guide covers the gate's console scripts, strict mode on `responses` and the supported
Pythons: https://github.com/techycorp/nullius-maximus/blob/master/docs/python.md.

## License

MIT, copyright 2026 TechyCorp: https://github.com/techycorp/nullius-maximus/blob/master/LICENSE.
