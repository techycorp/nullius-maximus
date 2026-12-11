# Claim:    pytest 9 calls `pytest_pycollect_makeitem` for every non-dunder attribute of a
#           collected test module, whatever its name.
# Scope:    real use: pytest 9.2.0, CPython 3.13.11, the default `python_functions` and
#           `python_classes`; module attributes named outside them (`a_claim`, `_private`,
#           `CamelCase`, `x`), as well as within (`test_nothing`).
# Relied on by: registration's rules 2 and 3 (bindings/python/src/nmax/plugin.py's
#           `pytest_pycollect_makeitem`, `_registration.collectable` and `unfinished`): a
#           declaration bound to its own name, whatever the name, reaches the hook and is
#           collected; one that never reaches it is refused as uncollected.
# Fails if: pytest calls the hook only for names matching `python_functions` or
#           `python_classes` (the `set(called)` assertion, which lists the names it missed).
#           Not modelled: dunder names (pytest's `IGNORED_ATTRIBUTES` skips them; registration
#           never binds a declaration to one).
# Control:  the module's non-dunder attributes, read from `sys.modules` after collection,
#           include each name the module defines, so the comparison is over a known, non-empty
#           set.
#           Seen red (2026-12-09) against a conftest standing in for that world (pytest handed
#           a module holding only its `test`-prefixed and dunder names), on the `set(called)`
#           assertion.

import json
from pathlib import Path
from typing import cast

import pytest
from children import pytest_child, write  # pyright: ignore[reportImplicitRelativeImport]

pytestmark = pytest.mark.child

TEST_MODULE = """\
a_claim = object()
_private = object()
CamelCase = object()
x = 1


def test_nothing():
    pass
"""

CONFTEST = """\
import json
import pathlib
import sys

CALLED = []


def pytest_pycollect_makeitem(collector, name, obj):
    CALLED.append(name)


def pytest_collection_finish(session):
    module = sys.modules[session.items[0].module.__name__]
    attributes = [k for k in module.__dict__ if not (k.startswith("__") and k.endswith("__"))]
    seen = {"called": CALLED, "attributes": attributes}
    pathlib.Path("seen.json").write_text(json.dumps(seen))
"""

DEFINED = {"a_claim", "_private", "CamelCase", "x", "test_nothing"}


def test_makeitem_must_be_called_for_every_non_dunder_module_attribute(tmp_path: Path) -> None:
    write(
        tmp_path,
        {"pytest.ini": "", "tests/conftest.py": CONFTEST, "tests/test_names.py": TEST_MODULE},
    )
    child = pytest_child(tmp_path, "--collect-only", "-q", "tests")
    assert child.returncode == 0, child.stdout + child.stderr
    seen = cast(dict[str, list[str]], json.loads((tmp_path / "seen.json").read_text()))
    attributes = set(seen["attributes"])
    assert attributes >= DEFINED
    called = seen["called"]
    assert set(called) >= attributes, sorted(attributes - set(called))
