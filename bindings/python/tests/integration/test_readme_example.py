"""The Python example in the repository's README.md and in this package's README.md: each one's
```python block is exactly this file's text between the two `readme example` marker lines, its
imports included, blank lines around it aside. So the claim it declares registers its `nmax_fast`
item here; the last test runs it in both tiers."""

import re
from pathlib import Path

import pytest

# isort: split
# readme example: start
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


# readme example: end


PACKAGE = Path(__file__).parents[2]
READMES = [
    pytest.param(PACKAGE.parents[1] / "README.md", id="repository"),
    pytest.param(PACKAGE / "README.md", id="package"),
]


def python_blocks(markdown: str) -> list[str]:
    return re.findall(r"\n```python\n(.*?\n)```\n", markdown, re.DOTALL)


def marked_region(source: str) -> str:
    """The text between `source`'s `readme example` marker lines, blank lines around it dropped."""
    found = re.search(r"# readme example: start\n(.*?)# readme example: end\n", source, re.DOTALL)
    assert found is not None, "this file has no readme example markers"
    return found.group(1).strip("\n")


@pytest.mark.parametrize("readme", READMES)
def test_the_readme_must_show_this_files_example_verbatim(readme: Path) -> None:
    blocks = python_blocks(readme.read_text())
    assert len(blocks) == 1, f"{readme} must have one ```python block"
    assert blocks[0].strip("\n") == marked_region(Path(__file__).read_text()), (
        f"{readme}'s block isn't this file's marked example"
    )


@pytest.mark.parametrize("tier", [pytest.param("fast", id="fast"), pytest.param("real", id="real")])
def test_known_address_must_be_green(tier: nmax.Tier) -> None:
    report = nmax.run_claim(known_address, tier)
    assert report.green, report.message
