"""A skip of an `nmax_fast` or `nmax_real` item outside nmax's own run (decided
on PY7's fix round, as RB4 and RB5 do for Ruby): a hook's `pytest.skip`, or a skip, `skipif` or
`xfail` mark a hook adds after collection's mark refusal, fails the item instead, naming it and
saying its claim never ran. Inside a run, writer's call 10 already errors the run. Controls: an
ordinary test the same hook skips still skips, and an assumption's item still shows skipped.
`--collect-only`, deselection and `-k` aren't skips. nmax items take no fixtures, so no fixture
can skip one. Through child pytests on fixture projects, the plugin loaded with `-p nmax`,
autoload off."""

import json
import os
import subprocess
import sys
from collections.abc import Mapping
from pathlib import Path
from typing import cast

import pytest

pytestmark = pytest.mark.child


def write(root: Path, files: Mapping[str, str]) -> None:
    for name, text in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        _ = path.write_text(text)


def pytest_child(root: Path, *, real: bool) -> subprocess.CompletedProcess[str]:
    """pytest in `root` with nmax's plugin, without the gate's pytest environment, under
    `NMAX_REAL=1` when `real`."""
    clean = {
        k: v for k, v in os.environ.items() if not k.startswith("PYTEST_") and k != "NMAX_REAL"
    }
    tier = {"NMAX_REAL": "1"} if real else {}
    return subprocess.run(
        [sys.executable, "-m", "pytest", "-p", "nmax", "-p", "no:cacheprovider"],
        cwd=root,
        env=clean | {"PYTEST_DISABLE_PLUGIN_AUTOLOAD": "1"} | tier,
        capture_output=True,
        text=True,
        timeout=60,
    )


# A claim red in both tiers (a wrong world passes in each), an assumption, and an ordinary test
# that fails if it runs, so the hook's skip or xfail shows on it.
MODULE = """\
import nmax

SVC = nmax.subject(about="toy:svc", real=lambda: 200, unreachable=lambda: 503)


@nmax.stand_in(SVC)
def ok():
    return 200


@nmax.stand_in(SVC)
def also_200():
    return 200


@nmax.perturbation(SVC)
def same(real):
    return real


@nmax.claim(SVC, statement="the status is 200", scope="a toy", version="any", control=None,
            faithful=[ok], fails_if=[also_200, same])
def red_claim(status, t):
    with t.asserting():
        assert status == 200


quota = nmax.assumption("quota", about="toy:svc", statement="quota", context="seen")


def test_plain():
    assert False, "the hook let an ordinary test run"
"""

# Each item's final outcome by node ID, its last report's text; written as reports come.
REPORTS = """\
import json


def pytest_runtest_logreport(report):
    if report.when == "call" or report.outcome != "passed":
        with open("reports.jsonl", "a") as f:
            f.write(json.dumps({"nodeid": report.nodeid, "outcome": report.outcome,
                                "text": report.longreprtext}) + "\\n")
"""


def hook(action: str) -> str:
    """A conftest whose `pytest_runtest_setup` runs `action` on every item."""
    return f"""\
import pytest

{REPORTS}

@pytest.hookimpl(tryfirst=True)
def pytest_runtest_setup(item):
    {action}
"""


NEVER_RAN = "its claim never ran: something skipped it outside nmax's run (Skipped: from a hook)"
# An xfail mark lets the claim run, then hides its red as an xfail: the red text is kept.
XFAILED = "pytest xfailed it outside nmax's run (reason: ); nmax items are never xfailed"

SKIPPERS = [
    pytest.param('pytest.skip("from a hook")', NEVER_RAN, id="pytest-skip"),
    pytest.param('item.add_marker(pytest.mark.skip(reason="from a hook"))', NEVER_RAN, id="mark"),
    pytest.param(
        'item.add_marker(pytest.mark.skipif(True, reason="from a hook"))', NEVER_RAN, id="skipif"
    ),
    pytest.param("item.add_marker(pytest.mark.xfail)", XFAILED, id="xfail"),
]


def outcomes(root: Path) -> dict[str, tuple[str, str]]:
    """Each node ID's last reported outcome and text."""
    path = root / "reports.jsonl"
    assert path.exists()
    found = [cast(dict[str, str], json.loads(line)) for line in path.read_text().splitlines()]
    return {r["nodeid"]: (r["outcome"], r["text"]) for r in found}


@pytest.mark.parametrize("tier", [pytest.param("fast", id="fast"), pytest.param("real", id="real")])
@pytest.mark.parametrize(("action", "said"), SKIPPERS)
def test_a_skip_of_a_claim_s_item_outside_nmax_s_run_must_fail_it(
    tmp_path: Path, tier: str, action: str, said: str
) -> None:
    write(tmp_path, {"conftest.py": hook(action), "test_a.py": MODULE})
    child = pytest_child(tmp_path, real=tier == "real")
    assert child.returncode == 1, child.stdout + child.stderr
    found = outcomes(tmp_path)
    item = f"test_a.py::red_claim::nmax_{tier}"
    assert item in found, found
    outcome, text = found[item]
    assert outcome == "failed", found
    assert text.startswith(f"nmax: {item}: {said}"), text
    if said == XFAILED:
        assert "the claim's evidence doesn't hold" in text
    # Controls: the same hook still skips an ordinary test, and an assumption's item.
    assert found["test_a.py::test_plain"][0] == "skipped"
    assert found["test_a.py::quota::nmax_assumption"][0] == "skipped"
