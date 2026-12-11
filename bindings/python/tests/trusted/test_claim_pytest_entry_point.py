# Claim:    pytest 9 loads nmax's `pytest11` entry point (`nmax = nmax.plugin`) unless plugin
#           autoload is off (`PYTEST_DISABLE_PLUGIN_AUTOLOAD=1` or `--disable-plugin-autoload`),
#           and `-p nmax` loads it with autoload off.
# Scope:    real use: nmax installed in the gate's venv by `maturin develop`, pytest 9.2.0,
#           CPython 3.13.11; a project with an empty `pytest.ini` and no conftest.
# Relied on by: the plugin's loading (bindings/python/pyproject.toml's
#           `[project.entry-points.pytest11]`), so declarations register in a consumer's
#           session with no setup; and the refusal "nmax's pytest plugin isn't loaded: plugin
#           autoload is off or `-p no:nmax` is set; add `-p nmax`" (`_registration.place`),
#           whose cause and advice are these clauses.
# Fails if: the entry point isn't loaded with autoload on (the `autoload on` assertion); it is
#           loaded with autoload off (the `autoload off` assertion, per way of turning it off);
#           `-p nmax` doesn't load the entry point with autoload off, e.g. imports the package
#           `nmax`, which registers no hook (the `-p nmax` assertion). The observable is the
#           `nmax` marker line, which only `nmax.plugin`'s `pytest_configure` adds.
# Control:  every run lists pytest's own `skip` marker, so a run that printed nothing can't
#           pass the `autoload off` assertion.
#           Seen red (2026-12-09) against the real pytest with its setup flipped, on each
#           clause's own assertion: autoload turned off in the `autoload on` run; autoload left
#           on in each `autoload off` run; `-p nmax` dropped from the `-p nmax` run.

from pathlib import Path

import pytest
from children import pytest_child, write  # pyright: ignore[reportImplicitRelativeImport]

pytestmark = pytest.mark.child

NMAX_MARKER = "@pytest.mark.nmax: a test nmax generates for a declaration"
SKIP_MARKER = "@pytest.mark.skip(reason=None):"

AUTOLOAD_OFF = [
    pytest.param({"PYTEST_DISABLE_PLUGIN_AUTOLOAD": "1"}, [], id="env"),
    pytest.param({}, ["--disable-plugin-autoload"], id="flag"),
]


def markers(root: Path, *args: str, **env: str) -> list[str]:
    """The marker lines `pytest --markers` prints in `root`, starting with pytest's own."""
    write(root, {"pytest.ini": ""})
    child = pytest_child(root, "--markers", *args, **env)
    assert child.returncode == 0, child.stdout + child.stderr
    lines = child.stdout.splitlines()
    assert any(line.startswith(SKIP_MARKER) for line in lines), child.stdout
    return lines


def test_the_entry_point_must_load_with_autoload_on(tmp_path: Path) -> None:
    assert NMAX_MARKER in markers(tmp_path), "autoload on"


@pytest.mark.parametrize(("env", "args"), AUTOLOAD_OFF)
def test_the_entry_point_must_not_load_with_autoload_off(
    tmp_path: Path, env: dict[str, str], args: list[str]
) -> None:
    assert NMAX_MARKER not in markers(tmp_path, *args, **env), "autoload off"


@pytest.mark.parametrize(("env", "args"), AUTOLOAD_OFF)
def test_dash_p_nmax_must_load_the_entry_point_with_autoload_off(
    tmp_path: Path, env: dict[str, str], args: list[str]
) -> None:
    assert NMAX_MARKER in markers(tmp_path, *args, "-p", "nmax", **env), "-p nmax"
