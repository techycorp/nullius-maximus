"""A stand-in's value outside a claim (writer's call 15): `with s.use() as v:` and
`nmax.fixture(s)`, each running the factory, and its teardown after (writer's call 11)."""

import os
import subprocess
import sys
from collections.abc import Iterator
from pathlib import Path

import pytest

import nmax

pytestmark = pytest.mark.child

GEO = nmax.subject(about="toy:geocoder", real=lambda: "OK", unreachable=lambda: "down")

EVENTS: list[str] = []


@nmax.stand_in(GEO)
def plain_geo() -> str:
    return "OK"


@nmax.stand_in(GEO)
def torn_down_geo() -> Iterator[str]:
    EVENTS.append("made")
    yield "OK"
    EVENTS.append("torn down")


@nmax.stand_in(GEO)
def twice_geo() -> Iterator[str]:
    yield "OK"
    yield "again"


@nmax.stand_in(GEO)
def never_geo() -> Iterator[str]:
    yield from ()


@nmax.own_code_stand_in
def own_geo() -> Iterator[str]:
    EVENTS.append("own made")
    yield "own"
    EVENTS.append("own torn down")


def test_use_must_give_a_plain_factory_s_value() -> None:
    with plain_geo.use() as value:
        assert value == "OK"


def test_use_must_run_the_teardown_after_the_block() -> None:
    EVENTS.clear()
    with torn_down_geo.use() as value:
        EVENTS.append(f"used {value}")
    assert EVENTS == ["made", "used OK", "torn down"]


def test_use_must_run_the_teardown_when_the_block_raises() -> None:
    EVENTS.clear()
    with pytest.raises(KeyError), torn_down_geo.use():
        raise KeyError("in the block")
    assert EVENTS == ["made", "torn down"]


def test_use_must_run_an_own_code_stand_in_s_factory_and_teardown() -> None:
    EVENTS.clear()
    with own_geo.use() as value:
        EVENTS.append(f"used {value}")
    assert EVENTS == ["own made", "used own", "own torn down"]


def test_use_must_refuse_a_factory_that_yields_twice() -> None:
    with pytest.raises(Exception) as raised, twice_geo.use():
        pass
    assert type(raised.value) is RuntimeError
    assert str(raised.value) == (
        "nmax: the factory `twice_geo` yielded twice: a factory yields its value once"
    )


def test_use_must_refuse_a_generator_factory_that_never_yields() -> None:
    with pytest.raises(Exception) as raised, never_geo.use():
        pass
    assert type(raised.value) is RuntimeError
    assert str(raised.value) == (
        "nmax: the factory `never_geo` returned without yielding: a generator factory yields "
        "its value once"
    )


FIXTURE_PROJECT = """
import os
from collections.abc import Iterator

import nmax

GEO = nmax.subject(about="toy:geocoder", real=lambda: "OK", unreachable=lambda: "down")


@nmax.stand_in(GEO)
def faithful_geo() -> Iterator[str]:
    yield "OK"
    with open(os.environ["TORN_DOWN"], "w") as f:
        f.write("torn down")


geo = nmax.fixture(faithful_geo)


def test_uses_the_stand_in(geo: str) -> None:
    assert geo == "OK"
    assert not os.path.exists(os.environ["TORN_DOWN"])
"""


def test_fixture_must_give_the_value_to_a_test_and_tear_it_down_after(tmp_path: Path) -> None:
    _ = (tmp_path / "test_fixture.py").write_text(FIXTURE_PROJECT)
    torn_down = tmp_path / "torn_down"
    child = subprocess.run(
        [sys.executable, "-m", "pytest", "-q", "-p", "no:cacheprovider", "-p", "nmax"],
        cwd=tmp_path,
        # Without the gate's `PYTEST_*` variables, as the other children.
        env={k: v for k, v in os.environ.items() if not k.startswith("PYTEST_")}
        | {"TORN_DOWN": str(torn_down), "PYTEST_DISABLE_PLUGIN_AUTOLOAD": "1"},
        capture_output=True,
        text=True,
        timeout=60,
    )
    assert child.returncode == 0, child.stdout + child.stderr
    assert "1 passed" in child.stdout
    assert torn_down.read_text() == "torn down"


def test_importing_nmax_must_not_import_pytest() -> None:
    child = subprocess.run(
        [sys.executable, "-c", "import sys, nmax; print('pytest' in sys.modules)"],
        capture_output=True,
        text=True,
        timeout=60,
    )
    assert child.returncode == 0, child.stderr
    assert child.stdout.strip() == "False"
