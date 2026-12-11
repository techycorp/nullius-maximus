# Claim:    pytest 9 refuses an unknown `--nmax-list` option with its usage-error exit code, 4.
# Scope:    pytest 9.2.0, CPython 3.13.11; a session with nmax's plugin disabled (`-p no:nmax`)
#           and the gate venv's other plugins autoloaded, as a consumer who turned nmax off.
# Relied on by: the ratchet (the plan's `nmax-ratchet`, PY7), which passes `--nmax-list` so a
#           session without nmax's plugin fails it instead of counting no assumptions (the
#           plan's registration rule 5); the ratchet reads only that the exit isn't 0.
# Fails if: pytest accepts an option it doesn't know, or warns and goes on (the exit-code
#           assertion). Not claimed: pytest's text naming the option, and that no test runs
#           (neither was seen red on its own; the ratchet relies on neither).
# Control:  the same session with a root conftest that adds `--nmax-list` runs its test.
#           Seen red (2026-12-09) against a stand-in for that world, a root conftest adding the
#           option to the refused run too, on the exit-code assertion.

from pathlib import Path

import pytest
from children import pytest_child, write  # pyright: ignore[reportImplicitRelativeImport]

pytestmark = pytest.mark.child

TEST_MODULE = """\
def test_nothing():
    pass
"""

ADDS_OPTION = """\
def pytest_addoption(parser):
    parser.addoption("--nmax-list")
"""


def session(root: Path) -> tuple[int, str, str]:
    child = pytest_child(root, "-q", "-p", "no:nmax", "--nmax-list=listing.json", "tests")
    return child.returncode, child.stdout, child.stderr


def test_an_unknown_nmax_list_option_must_be_refused(tmp_path: Path) -> None:
    allowed = tmp_path / "allowed"
    write(allowed, {"pytest.ini": "", "conftest.py": ADDS_OPTION, "tests/test_a.py": TEST_MODULE})
    code, out, err = session(allowed)
    assert code == 0, out + err
    assert "1 passed" in out

    refused = tmp_path / "refused"
    write(refused, {"pytest.ini": "", "tests/test_a.py": TEST_MODULE})
    code, out, err = session(refused)
    assert code == 4, out + err
