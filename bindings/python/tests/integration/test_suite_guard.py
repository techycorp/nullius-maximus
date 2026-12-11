"""The gate's guard against skips (tests/conftest.py; PY5's review fix B1) beside nmax's own
assumption skip (PY7): under a copy of the gate's conftest, an `nmax_assumption` item's report of
its assumption stays skipped, and every other skip fails, an nmax item's included: one a hook
raises in its setup or its call, on a claim's item or an assumption's. Only the skip the plugin
raised for that item, by identity, passes (`nmax.plugin.assumption_reported`)."""

import os
import subprocess
import sys
from pathlib import Path

import pytest

pytestmark = pytest.mark.child

GATE_CONFTEST = Path(__file__).parent.parent / "conftest.py"

# The gate's addopts (pyproject.toml): autoload off, the plugins its conftest needs by name.
GATE_PLUGINS = ["--disable-plugin-autoload", "-p", "hypothesispytest"]

ASSUMES = """\
import nmax

quota_error = nmax.assumption(
    "quota_error", about="toy:geocoder", statement="quota exhaustion returns OVER_QUERY_LIMIT",
    context="seen in the toy's logs",
)
"""

CLAIMS = """\
import nmax

GEO = nmax.subject(about="toy:geo", real=lambda: "OK", unreachable=lambda: "DOWN")


@nmax.stand_in(GEO)
def always_zero():
    return "ZERO"


@nmax.claim(GEO, statement="a known address returns OK", scope="a toy in this process",
            version="any", control=None, fails_if=[always_zero])
def known(g, t):
    with t.asserting():
        assert g == "OK"
"""

PLAIN_SKIP = """\
import pytest


def test_skips():
    pytest.skip("not today")
"""


def hook(phase: str, item: str) -> str:
    """A conftest whose `pytest_runtest_<phase>` skips the items named `item`."""
    return f"""\
import pytest


@pytest.hookimpl(tryfirst=True)
def pytest_runtest_{phase}(item):
    if item.name == "{item}":
        pytest.skip("from a hook")
"""


def session(root: Path, files: dict[str, str]) -> subprocess.CompletedProcess[str]:
    for name, text in {"tests/conftest.py": GATE_CONFTEST.read_text(), **files}.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        _ = path.write_text(text)
    return subprocess.run(
        [sys.executable, "-m", "pytest", "-p", "no:cacheprovider", "-rA", *GATE_PLUGINS, "tests"],
        cwd=root,
        env={k: v for k, v in os.environ.items() if not k.startswith("PYTEST_")},
        capture_output=True,
        text=True,
        timeout=60,
    )


def test_an_assumption_s_own_report_must_stay_skipped_under_the_gate_s_guard(
    tmp_path: Path,
) -> None:
    child = session(tmp_path, {"tests/test_a.py": ASSUMES})
    assert child.returncode == 0, child.stdout + child.stderr
    assert "1 skipped" in child.stdout
    assert "SKIPPED [1] " in child.stdout
    assert "nmax: assumption (a report, not a check)" in child.stdout


OTHER_SKIPS = [
    pytest.param({"tests/test_a.py": PLAIN_SKIP}, "tests/test_a.py::test_skips", id="a-plain-test"),
    pytest.param(
        {"tests/h/conftest.py": hook("setup", "nmax_fast"), "tests/h/test_b.py": CLAIMS},
        "ERROR tests/h/test_b.py::known::nmax_fast",
        id="a-claim-in-setup",
    ),
    pytest.param(
        {"tests/h/conftest.py": hook("call", "nmax_fast"), "tests/h/test_b.py": CLAIMS},
        "FAILED tests/h/test_b.py::known::nmax_fast",
        id="a-claim-in-call",
    ),
    pytest.param(
        {"tests/h/conftest.py": hook("setup", "nmax_assumption"), "tests/h/test_b.py": ASSUMES},
        "ERROR tests/h/test_b.py::quota_error::nmax_assumption",
        id="an-assumption-in-setup",
    ),
    pytest.param(
        {"tests/h/conftest.py": hook("call", "nmax_assumption"), "tests/h/test_b.py": ASSUMES},
        "FAILED tests/h/test_b.py::quota_error::nmax_assumption",
        id="an-assumption-in-call",
    ),
]


# A skip in setup fails the setup, which pytest reports as an error.
@pytest.mark.parametrize(("files", "shown"), OTHER_SKIPS)
def test_any_other_skip_must_fail_under_the_gate_s_guard(
    tmp_path: Path, files: dict[str, str], shown: str
) -> None:
    child = session(tmp_path, files)
    assert child.returncode == 1, child.stdout + child.stderr
    assert shown in child.stdout
    assert "nmax's suite: no test here skips or xfails (tests/conftest.py)" in child.stdout
    assert " skipped" not in child.stdout.splitlines()[-1]
