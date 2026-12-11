# Claim:    pytest 9's `--collect-only` exits `pytest.ExitCode.NO_TESTS_COLLECTED` (5) when `-k`
#           deselects every test.
# Scope:    pytest 9.2.0, CPython 3.13.11; one test module, run as the bins run it
#           (`python -m pytest --collect-only -q -k …`), the gate venv's plugins autoloaded, the
#           cache provider off.
# Relied on by: nmax-ratchet and nmax-real-guard (src/nmax/_pytest_cli.py's `list_tests`), which
#           read a listing after exit `OK` or `NO_TESTS_COLLECTED` and refuse any other exit: a
#           selection of no test reaches the core's "pytest listed no test at all" and the
#           guard's "lists no real-tier test", not a failed listing.
# Fails if: pytest exits `OK` for an empty selection, or another code such as `USAGE_ERROR`,
#           which the bins would read as a failed listing: each red on the exit-code assertion
#           against a stand-in for that world, a root conftest whose `pytest_sessionfinish`
#           turns the empty selection's exit into `OK` (`EMPTY_EXITS[...]`), then into
#           `USAGE_ERROR`, in the deselecting run only.
# Control:  the test is collected: the same session's `--collect-only` without `-k` lists it.

from pathlib import Path

import pytest
from children import pytest_child, write  # pyright: ignore[reportImplicitRelativeImport]

pytestmark = pytest.mark.child

TEST_MODULE = """\
def test_nothing():
    pass
"""


# Stand-ins for the wrong worlds, each a root conftest rewriting an empty selection's exit.
EMPTY_EXITS = {
    name: f"""\
import pytest


def pytest_sessionfinish(session, exitstatus):
    if exitstatus == pytest.ExitCode.NO_TESTS_COLLECTED:
        session.exitstatus = pytest.ExitCode.{name}
"""
    for name in ("OK", "USAGE_ERROR")
}


def listing(root: Path, *flags: str, conftest: str = "") -> tuple[int, str]:
    write(root, {"pytest.ini": "", "conftest.py": conftest, "test_a.py": TEST_MODULE})
    child = pytest_child(root, "--collect-only", "-q", *flags)
    return child.returncode, child.stdout + child.stderr


def test_collect_only_must_exit_no_tests_collected_when_every_test_is_deselected(
    tmp_path: Path,
) -> None:
    code, out = listing(tmp_path)
    assert code == 0, out
    assert "test_a.py::test_nothing" in out.splitlines()
    code, out = listing(tmp_path, "-k", "nothing_matches")
    assert code == pytest.ExitCode.NO_TESTS_COLLECTED, out
    assert int(pytest.ExitCode.NO_TESTS_COLLECTED) == 5
