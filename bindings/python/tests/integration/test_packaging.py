"""What a consumer's install builds (writer's call 4): `[tool.maturin]` in HEAD's pyproject.toml.

The install route's claim (clause D) installs HEAD's pyproject.toml only in the real tier; this
test checks the same setting in every gate.
"""

import importlib.metadata
import sys
from pathlib import Path
from typing import cast

import pytest

# tomllib is 3.11+ and the checkers target 3.10, so they see its uses as unreachable; the suite
# runs on 3.13.11 (test_build.py).
if sys.version_info >= (3, 11):
    import tomllib  # pyright: ignore[reportUnreachable]

CRATE = Path(__file__).resolve().parents[2]


def pyproject() -> dict[str, dict[str, object]]:
    if sys.version_info >= (3, 11):
        with (CRATE / "pyproject.toml").open("rb") as file:  # pyright: ignore[reportUnreachable]
            return tomllib.load(file)
    pytest.fail("reading pyproject.toml needs tomllib (Python 3.11+)")


def maturin_settings() -> dict[str, object]:
    settings = cast("dict[str, object]", pyproject()["tool"]["maturin"])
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
