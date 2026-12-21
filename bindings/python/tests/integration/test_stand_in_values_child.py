"""A stand-in's value outside a claim, through child processes (writer's call 15):
`nmax.fixture(s)` in a child pytest, and `import nmax` in a child Python. The in-process cases
are in test_stand_in_values.py."""

import os
import subprocess
import sys
from pathlib import Path

import pytest

pytestmark = pytest.mark.child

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
