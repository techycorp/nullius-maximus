"""What a consumer's install builds (writer's call 4): `[tool.maturin]` in HEAD's pyproject.toml.

The install route's claim (clause D) installs HEAD's pyproject.toml only in the real tier; this
test checks the same setting in every gate.
"""

import importlib.metadata
import json
import subprocess
import sys
from pathlib import Path
from typing import cast

import pytest

pytestmark = pytest.mark.child

CRATE = Path(__file__).resolve().parents[2]

# tomllib is 3.11+ and the checkers target 3.10, so a child Python (the gate's 3.13.11) parses
# the file and prints the table as JSON.
READ_MATURIN = """
import json, sys, tomllib
with open(sys.argv[1], "rb") as file:
    print(json.dumps(tomllib.load(file)["tool"]["maturin"]))
"""


def maturin_settings() -> dict[str, object]:
    result = subprocess.run(
        [sys.executable, "-c", READ_MATURIN, str(CRATE / "pyproject.toml")],
        capture_output=True,
        text=True,
        timeout=60,
        check=True,
    )
    settings = cast("dict[str, object]", json.loads(result.stdout))
    assert settings, "pyproject.toml's [tool.maturin] is empty"
    return settings


def test_a_consumers_install_must_build_with_the_committed_cargo_lock() -> None:
    assert maturin_settings().get("locked") is True


def test_a_consumers_install_must_build_no_cargo_feature() -> None:
    settings = maturin_settings()
    assert "features" not in settings, settings


def test_the_installed_distribution_is_mit_by_techycorp() -> None:
    """The metadata the gate's `maturin develop` wrote, from pyproject.toml's `[project]`.

    Relies on that `maturin develop` running first: this reads the installed distribution.
    """
    metadata = importlib.metadata.metadata("nmax")
    assert metadata.get_all("License-Expression") == ["MIT"]
    assert metadata.get_all("Author") == ["TechyCorp"]
