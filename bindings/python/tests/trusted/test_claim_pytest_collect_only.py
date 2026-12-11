# Claim:    pytest 9's `--collect-only` imports each test module and lists its tests, and runs
#           no fixture and no test body.
# Scope:    pytest 9.2.0, CPython 3.13.11; a fixture project with one function-scoped fixture,
#           run as the bins run it (`python -m pytest --collect-only -q`), the gate venv's
#           plugins autoloaded, the cache provider off.
# Relied on by: nmax-ratchet and nmax-real-guard (src/nmax/_pytest_cli.py's `list_tests`), which
#           list a session's tests with `--collect-only`, the guard with `NMAX_REAL=1`: a
#           listing that ran tests would run the consumer's real tier (network, credentials)
#           before the guarded run, and the ratchet would run the whole suite.
# Fails if: (body) `--collect-only` runs the tests it collects: red with the flag dropped, the
#           body's file exists (its assertion); (fixture) it sets up their fixtures without
#           running the bodies: red under `--setup-only`, which does exactly that, the
#           fixture's file exists while the body's doesn't (its assertion). Not modelled: a
#           teardown-only world (a teardown needs its setup, the fixture clause's world).
# Control:  the module's top level ran (its file exists) and the listing names the test, so
#           collection happened in the run whose bodies and fixtures didn't.

from pathlib import Path

import pytest
from children import pytest_child, write  # pyright: ignore[reportImplicitRelativeImport]

pytestmark = pytest.mark.child

TEST_MODULE = """\
from pathlib import Path

import pytest

Path("imported").touch()


@pytest.fixture
def made():
    Path("fixture-ran").touch()


def test_writes(made):
    Path("body-ran").touch()
"""


def listing(root: Path, *flags: str) -> tuple[int, str]:
    write(root, {"pytest.ini": "", "test_a.py": TEST_MODULE})
    child = pytest_child(root, *flags, "-q")
    return child.returncode, child.stdout + child.stderr


def test_collect_only_must_list_the_tests_and_run_no_fixture_or_body(tmp_path: Path) -> None:
    code, out = listing(tmp_path, "--collect-only")
    assert code == 0, out
    assert (tmp_path / "imported").exists(), out
    assert not (tmp_path / "body-ran").exists(), out
    assert not (tmp_path / "fixture-ran").exists(), out
    assert "test_a.py::test_writes" in out.splitlines()
