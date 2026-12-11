# Claim:    pytest 9 accepts `-p no:<name>` for a name no installed plugin has, and runs the
#           session.
# Scope:    pytest 9.2.0, CPython 3.13.11; `-p no:nmax_absent_plugin` (a name nothing in the gate
#           venv registers), the gate venv's plugins autoloaded, the cache provider off. The
#           consumers' case, `-p no:randomly` without pytest-randomly installed, is this one
#           with another name: the gate venv has pytest-randomly, so it can't be absent here.
# Relied on by: nmax-ratchet and nmax-real-guard (src/nmax/_pytest_cli.py's `list_tests`), which
#           pass `-p no:randomly` to every consumer's pytest, whether or not it has
#           pytest-randomly; were it refused, the bins would fail for every consumer without it.
# Fails if: pytest validates the name after `no:` and refuses one it can't find, as it refuses
#           `-p <name>` for a plugin it can't import: red with the flag flipped to load it
#           (`-p nmax_absent_plugin`), the exit-code assertion (pytest exits 4, "Error importing
#           plugin").
# Control:  the session's test runs and passes ("1 passed").

from pathlib import Path

import pytest
from children import pytest_child, write  # pyright: ignore[reportImplicitRelativeImport]

pytestmark = pytest.mark.child

TEST_MODULE = """\
def test_nothing():
    pass
"""


def session(root: Path, flag: str) -> tuple[int, str]:
    write(root, {"pytest.ini": "", "test_a.py": TEST_MODULE})
    child = pytest_child(root, "-q", "-p", flag)
    return child.returncode, child.stdout + child.stderr


def test_blocking_a_plugin_no_one_installed_must_be_accepted(tmp_path: Path) -> None:
    code, out = session(tmp_path, "no:nmax_absent_plugin")
    assert code == 0, out
    assert "1 passed" in out
