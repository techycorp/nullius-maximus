"""The gate's beartype claw and registration (the plan's registration rule 1): every nmax module
that reads the stack stays out of the claw, so a claim declared under the gate's own
tests/conftest.py is accepted. Left in, the claw's `<@beartype(…)>` wrapper frames sit between
the declaration and the stack reader; registration skips them only while beartype runs them with
the wrapped module's globals (observed on beartype 0.23.1, not relied on: the skip stands)."""

import os
import subprocess
import sys
from pathlib import Path

import pytest

pytestmark = pytest.mark.child

GATE_CONFTEST = Path(__file__).parent.parent / "conftest.py"

TEST_A = """\
import nmax

GEO = nmax.subject(about="toy:geocoder", real=lambda: "OK", unreachable=lambda: "down")


@nmax.stand_in(GEO)
def always_zero() -> str:
    return "ZERO_RESULTS"


@nmax.claim(GEO, statement="s", scope="a fixture", version="any", control=None,
            fails_if=[always_zero])
def clawed(g, t):
    pass
"""

# The gate's addopts (pyproject.toml): autoload off, the plugins it needs by name.
GATE_PLUGINS = ["--disable-plugin-autoload", "-p", "hypothesispytest"]


def test_a_claim_declared_under_the_gate_s_conftest_must_be_accepted(tmp_path: Path) -> None:
    (tmp_path / "tests").mkdir()
    _ = (tmp_path / "tests/conftest.py").write_text(GATE_CONFTEST.read_text())
    _ = (tmp_path / "tests/test_a.py").write_text(TEST_A)
    child = subprocess.run(
        [
            sys.executable,
            "-m",
            "pytest",
            "--collect-only",
            "-q",
            "-p",
            "no:cacheprovider",
            *GATE_PLUGINS,
            "tests",
        ],
        cwd=tmp_path,
        env={k: v for k, v in os.environ.items() if not k.startswith("PYTEST_")},
        capture_output=True,
        text=True,
        timeout=60,
    )
    assert child.returncode == 0, child.stdout + child.stderr
    assert child.stdout.splitlines()[0] == "tests/test_a.py::clawed::nmax_fast"
