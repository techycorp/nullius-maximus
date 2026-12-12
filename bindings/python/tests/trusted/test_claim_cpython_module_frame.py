# Claim:    under pytest 9's assertion-rewriting import, in the `prepend`, `append` and
#           `importlib` import modes, CPython runs a test module's top-level code in a frame
#           whose code is named `<module>` and whose globals are the `__dict__` of the module
#           object pytest collects.
# Scope:    real use: CPython 3.13.11, pytest 9.2.0, darwin-arm64 (macOS 15), and linux-x64 and
#           linux-arm64 (ubuntu-24.04, glibc 2.39) on a green CI run, reds seen on darwin-arm64
#           (Q110 a); a test module under `tests/` beside a `conftest.py`, as a consumer's.
#           3.10's frame shapes are PY12's.
# Relied on by: registration's rules 1 and 2 (bindings/python/src/nmax/_registration.py's
#           `place` and `collectable`): a declaration at a module's top level is told apart by
#           its first frame outside nmax being named `<module>`, and is collected only where
#           its frame's globals are the collected module's `__dict__`.
# Fails if: the module body runs under a code object named otherwise (the `top` assertion), or
#           pytest collects a module object other than the one whose body ran, such as a copy
#           (the `same` assertion). Not modelled: the rewriter's own frames (registration
#           classifies no loader frame); other import modes (pytest 9 has these three).
# Control:  the setup is the rewriting import (the collected module holds the rewriter's
#           `@py_builtins`), and a frame recorded the same way inside a `def` is named after it.
#           Seen red (2026-12-09), in each mode, each clause against a conftest standing in for
#           its world, on its own assertion: the body run under a code object renamed `<body>`
#           (`top`); pytest handed a copy of the module (`same`).

import json
from pathlib import Path
from typing import cast

import pytest
from children import pytest_child, write  # pyright: ignore[reportImplicitRelativeImport]

pytestmark = pytest.mark.child

TEST_MODULE = """\
import sys

TOP = sys._getframe()


def inner():
    return sys._getframe()


INNER = inner()


def test_nothing():
    pass
"""

CONFTEST = """\
import json
import pathlib


def pytest_collection_finish(session):
    module = session.items[0].module
    seen = {
        "top": module.TOP.f_code.co_name,
        "inner": module.INNER.f_code.co_name,
        "same": module.TOP.f_globals is module.__dict__,
        "rewritten": "@py_builtins" in module.__dict__,
    }
    pathlib.Path("seen.json").write_text(json.dumps(seen))
"""

MODES = [pytest.param(m, id=m) for m in ("prepend", "append", "importlib")]


@pytest.mark.parametrize("mode", MODES)
def test_a_test_module_s_body_must_run_in_a_module_frame_over_the_collected_dict(
    tmp_path: Path, mode: str
) -> None:
    write(
        tmp_path,
        {"pytest.ini": "", "tests/conftest.py": CONFTEST, "tests/test_frames.py": TEST_MODULE},
    )
    child = pytest_child(tmp_path, "--collect-only", "-q", f"--import-mode={mode}", "tests")
    assert child.returncode == 0, child.stdout + child.stderr
    seen = cast(dict[str, object], json.loads((tmp_path / "seen.json").read_text()))
    assert seen["rewritten"] is True
    assert seen["inner"] == "inner"
    assert seen["top"] == "<module>"
    assert seen["same"] is True
