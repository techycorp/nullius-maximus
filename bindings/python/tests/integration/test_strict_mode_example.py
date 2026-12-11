"""docs/python.md's strict-mode example (strict mode on `responses`, PY9): its block is exactly
this file's text between its two `guide example` marker lines, and both ways it names of using the
stand-in serve the stub it registers."""

# The doc's block, verbatim, doesn't bind `mock.get`'s result.
# pyright: reportUnusedCallResult=false

import re
from collections.abc import Iterator
from pathlib import Path

import requests
import responses

import nmax

GUIDE = Path(__file__).parents[4] / "docs" / "python.md"
URL = "https://geo.example/geocode?address=nowhere"


def real_geo() -> str:
    return URL


def geo_down() -> str:
    return "http://127.0.0.1:9/geocode"


# guide example: start
GEO = nmax.subject(about="geocoder over HTTP", real=real_geo, unreachable=geo_down)


@nmax.stand_in(GEO)
def faithful_geo() -> Iterator[str]:
    with responses.RequestsMock() as mock:
        mock.get(URL, json={"status": "OK"})
        yield URL


geo = nmax.fixture(faithful_geo)  # or: with faithful_geo.use() as url: ...
# guide example: end


def python_blocks(markdown: str) -> list[str]:
    return re.findall(r"\n```python\n(.*?\n)```\n", markdown, re.DOTALL)


def test_the_python_guide_must_show_this_files_example_verbatim() -> None:
    blocks = python_blocks(GUIDE.read_text())
    assert len(blocks) == 1
    found = re.search(
        r"# guide example: start\n(.*?)# guide example: end\n",
        Path(__file__).read_text(),
        re.DOTALL,
    )
    assert found is not None, "this file has no guide example markers"
    assert blocks[0].strip("\n") == found.group(1).strip("\n"), (
        "the guide's block isn't this file's"
    )


def test_the_fixture_must_serve_the_stub_its_factory_registered(geo: str) -> None:
    assert requests.get(geo, timeout=5).json() == {"status": "OK"}


def test_use_must_serve_the_stub_its_factory_registered() -> None:
    with faithful_geo.use() as url:
        assert requests.get(url, timeout=5).json() == {"status": "OK"}
