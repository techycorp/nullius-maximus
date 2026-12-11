# Claim:    under pytest 9's default capture, a passing test's stderr isn't shown, under the
#           default reporter or `-q`; a failing test's is, under "Captured stderr call".
# Scope:    pytest 9.2.0, CPython 3.13.11; a child pytest on a fixture project, no `-r` or `-s`
#           flags, as a consumer's gate runs.
# Relied on by: the plugin (bindings/python/src/nmax/plugin.py, writer's call 14): a red claim's
#           run names are written to stderr, which pytest shows with its failure; a passing
#           claim's notes go to the summary section instead (test_claim_pytest_summary_section.py),
#           since stderr would hide them.
# Fails if: pytest shows a passing test's stderr (the `passing` assertion; then the notes would
#           show twice), or hides a failing test's (the `failing` assertion; then the run names
#           would be lost).
# Control:  the failing test's stderr is shown in the same run, under its section header.
#           Seen red (2026-12-09): `-rP`, which shows passing tests' output: the `passing`
#           assertion failed under both reporters; `-s`, capture off: the failing test's stderr
#           printed live, not under "Captured stderr call", and the `failing` assertion failed.

from pathlib import Path

import pytest
from children import pytest_child, write  # pyright: ignore[reportImplicitRelativeImport]

pytestmark = pytest.mark.child

TEST_MODULE = """\
import sys


def test_passes():
    sys.stderr.write("written-by-the-passing-test\\n")


def test_fails():
    sys.stderr.write("written-by-the-failing-test\\n")
    assert False
"""

REPORTERS = [pytest.param([], id="default"), pytest.param(["-q"], id="quiet")]


@pytest.mark.parametrize("args", REPORTERS)
def test_a_passing_test_s_stderr_must_be_hidden_and_a_failing_test_s_shown(
    tmp_path: Path, args: list[str]
) -> None:
    write(tmp_path, {"pytest.ini": "", "test_x.py": TEST_MODULE})
    child = pytest_child(tmp_path, "-p", "no:randomly", *args)
    assert child.returncode == 1, child.stdout + child.stderr
    out = child.stdout + child.stderr
    section = out.find("Captured stderr call -")
    failing = section != -1 and out.find("written-by-the-failing-test", section) != -1
    assert failing, out
    passing = "written-by-the-passing-test" in out
    assert not passing, out
