# Claim:    under pytest 9, a `pytest_runtest_makereport` wrapper declared `wrapper=True,
#           tryfirst=True` in a plugin loaded with `-p` sees each report after pytest's skipping
#           plugin has made it: the call report of a test whose `xfail` mark (added by a setup
#           hook) xfails its failing body (A) has outcome "skipped" and (B) a `wasxfail`
#           attribute, and (C) is not the body's raw failure; (D) the setup report of a test a
#           setup hook skips, by `pytest.skip` or by adding a skip mark, has outcome "skipped".
# Scope:    pytest 9.2.0, CPython 3.13.11; a probe plugin with nmax's wrapper's declaration,
#           loaded with `-p` (nmax loads through its entry point; both load before conftests),
#           recording what it sees; the marks and skips come from a conftest
#           `pytest_runtest_setup`, as in tests/integration/test_skips_outside_runs.py; the gate
#           venv's plugins autoloaded, the cache provider off.
# Relied on by: the plugin's outermost `pytest_runtest_makereport` (src/nmax/plugin.py,
#           `_outside_run`), which fails an `nmax_fast` or `nmax_real` item's report that is
#           skipped, or skipped with `wasxfail`. In wrong worlds A and D, a hook's skip or
#           xfail of a claim's item would pass with exit 0; in B's it still fails, with the
#           wrong text ("its claim never ran").
# Fails if: (A) an xfail is reported with outcome "passed" and `wasxfail`, as an xpass is: red
#           against the stand-in `XFAIL_PASSED`, a conftest wrapper between the probe and the
#           skipping plugin that rewrites the report so, on the outcome assertion; (B) an xfail
#           is a plain skip with no `wasxfail`: red against the stand-in `XFAIL_PLAIN_SKIP`, on
#           the `wasxfail` assertion; (C) the wrapper sits inside the skipping plugin's, so it
#           sees the body's failure: red with the probe declared `trylast=True` (the real
#           subject, the setup flipped), on the raw-failure assertion; (D) a setup skip is
#           reported "passed": red against the stand-in `SETUP_SKIP_PASSED`, on the setup
#           assertions. Not modelled: a skip or xfail reported "failed" (nmax fails the item
#           then anyway).
# Control:  the probe sees what ran: a plain test's call report "passed" and a failing test's
#           "failed", neither with `wasxfail`, and no call report for the two skipped tests.
#           Seen red (2026-12-10), each on its own assertion, green on the real subject in the
#           same session: (A) `XFAIL_PASSED`, the outcome assertion ("passed"); (B)
#           `XFAIL_PLAIN_SKIP`, the `wasxfail` assertion; (C) `trylast=True`, the raw-failure
#           assertion; (D) `SETUP_SKIP_PASSED`, the hook-skip assertion, and the same stand-in
#           limited to the mark-skipped test, the mark-skip assertion.

import json
from pathlib import Path
from typing import cast

import pytest
from children import pytest_child, write  # pyright: ignore[reportImplicitRelativeImport]

pytestmark = pytest.mark.child

PROBE = """\
import json

import pytest

SEEN = {{}}


@pytest.hookimpl(wrapper=True, {order}=True)
def pytest_runtest_makereport(item, call):
    report = yield
    SEEN[f"{{item.name}} {{report.when}}"] = {{
        "outcome": report.outcome,
        "wasxfail": hasattr(report, "wasxfail"),
    }}
    return report


def pytest_sessionfinish(session):
    with open("seen.json", "w") as f:
        json.dump(SEEN, f)
"""

TESTS = """\
def test_plain():
    pass


def test_failing():
    assert False


def test_xfailed():
    assert False


def test_hook_skips():
    pass


def test_mark_skips():
    pass
"""

HOOKS = """\
import pytest


@pytest.hookimpl(tryfirst=True)
def pytest_runtest_setup(item):
    if item.name == "test_xfailed":
        item.add_marker(pytest.mark.xfail(reason="a hook's"))
    if item.name == "test_hook_skips":
        pytest.skip("a hook's")
    if item.name == "test_mark_skips":
        item.add_marker(pytest.mark.skip(reason="a hook's"))
"""


def between(rewrite: str) -> str:
    """A stand-in for a wrong world: a conftest wrapper, inside the probe's and outside the
    skipping plugin's, that runs `rewrite` on each report."""
    return f"""

@pytest.hookimpl(wrapper=True)
def pytest_runtest_makereport(item, call):
    report = yield
{rewrite}    return report
"""


XFAIL_PASSED = between("""\
    if hasattr(report, "wasxfail") and report.skipped:
        report.outcome = "passed"
""")

XFAIL_PLAIN_SKIP = between("""\
    if hasattr(report, "wasxfail") and report.skipped:
        del report.wasxfail
""")

SETUP_SKIP_PASSED = between("""\
    if report.when == "setup" and report.skipped:
        report.outcome = "passed"
""")


def seen(root: Path, *, order: str = "tryfirst", world: str = "") -> dict[str, dict[str, object]]:
    """What the probe saw of each test's reports, keyed `<test> <phase>`."""
    write(
        root,
        {
            "pytest.ini": "",
            "probe.py": PROBE.format(order=order),
            "conftest.py": HOOKS + world,
            "test_a.py": TESTS,
        },
    )
    child = pytest_child(root, "-p", "probe")
    path = root / "seen.json"
    assert path.exists(), child.stdout + child.stderr
    return cast(dict[str, dict[str, object]], json.loads(path.read_text()))


def test_a_tryfirst_makereport_wrapper_must_see_skips_and_xfails_as_skipped_reports(
    tmp_path: Path,
) -> None:
    found = seen(tmp_path)
    assert pytest.__version__ == "9.2.0"
    # Control.
    assert found.get("test_plain call") == {"outcome": "passed", "wasxfail": False}, found
    assert found.get("test_failing call") == {"outcome": "failed", "wasxfail": False}, found
    xfailed = found.get("test_xfailed call")
    assert xfailed is not None, found
    # (C) not the body's raw failure.
    assert xfailed != {"outcome": "failed", "wasxfail": False}, xfailed
    # (A) outcome "skipped".
    assert xfailed["outcome"] == "skipped", xfailed
    # (B) with `wasxfail`.
    assert xfailed["wasxfail"] is True, xfailed
    # (D) a setup hook's skip, both ways.
    hook_skip = found.get("test_hook_skips setup")
    mark_skip = found.get("test_mark_skips setup")
    assert hook_skip is not None, found
    assert mark_skip is not None, found
    assert hook_skip["outcome"] == "skipped", hook_skip
    assert mark_skip["outcome"] == "skipped", mark_skip
    # Control: neither skipped test ran.
    assert "test_hook_skips call" not in found
    assert "test_mark_skips call" not in found
