# Claim:    pytest 9 sets `PYTEST_VERSION` to its version during a session, and unsets it after
#           the session when it was unset before.
# Scope:    pytest 9.2.0, CPython 3.13.11; the session started by `pytest.main` in a child
#           Python with no `PYTEST_*` variables (the `pytest` command calls the same `main`).
# Relied on by: registration's rule 5 (bindings/python/src/nmax/_config.py's `under_pytest`,
#           read by `_registration.place`): a declaration made during a session without nmax's
#           plugin is refused, and one made in the same process after the session (e.g. for
#           `nmax.run_claim`, Decision 34) is accepted.
# Fails if: pytest doesn't set it during a session, as before pytest 8.2 (the `during`
#           assertion); or leaves it set after (the `after` assertion). Not modelled: a session
#           started with it already set (registration reads only whether it is set).
# Control:  the child had no `PYTEST_VERSION` before the session (the `before` assertion), and
#           the session ran its one test (exit 0, the file the test wrote exists).
#           Seen red (2026-12-09), each clause against a stand-in for its world, on its own
#           assertion: a conftest removing the variable at configure (`during`); `os.environ`'s
#           `pop` made to keep the variable, so pytest's restore leaves it set (`after`).

import json
import subprocess
import sys
from pathlib import Path
from typing import cast

import pytest
from children import clean_env, write  # pyright: ignore[reportImplicitRelativeImport]

pytestmark = pytest.mark.child

SCRIPT = """\
import json
import os

import pytest

before = os.environ.get("PYTEST_VERSION")
code = pytest.main(["-q", "-p", "no:cacheprovider", "tests"])
after = os.environ.get("PYTEST_VERSION")
print(json.dumps({"before": before, "code": int(code), "after": after}))
"""

TEST_MODULE = """\
import json
import os
import pathlib


def test_during():
    pathlib.Path("during.json").write_text(json.dumps(os.environ.get("PYTEST_VERSION")))
"""


def test_pytest_version_must_be_set_during_a_session_and_unset_after(tmp_path: Path) -> None:
    write(
        tmp_path,
        {
            "pytest.ini": "",
            "session.py": SCRIPT,
            "tests/test_env.py": TEST_MODULE,
        },
    )
    child = subprocess.run(
        [sys.executable, "session.py"],
        cwd=tmp_path,
        env=clean_env(),
        capture_output=True,
        text=True,
        timeout=60,
    )
    assert child.returncode == 0, child.stdout + child.stderr
    seen = cast(dict[str, object], json.loads(child.stdout.splitlines()[-1]))
    assert seen["before"] is None
    assert seen["code"] == 0, child.stdout
    during = cast(object, json.loads((tmp_path / "during.json").read_text()))
    assert during == pytest.__version__
    assert seen["after"] is None
