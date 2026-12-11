"""The generated `nmax_assumption` item (the plan's PY7; Q61 a; the counterpart of
bindings/node/ts/tests/integration/generated-assumption.test.ts), through child pytests on fixture
projects: listed as `<file>::<name>::nmax_assumption`, reported skipped, never passed or failed,
with the assumption's report as the skip's reason and in the summary section `nmax` (pytest shows
skip reasons only under `-rs`). Its skip is nmax's own, so the mark refusal (writer's call 10) still
refuses a skip mark on it. The children load the plugin with `-p nmax`, autoload off, and keep
pytest's cache provider on (a consumer's default)."""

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


def pytest_child(root: Path, *args: str) -> subprocess.CompletedProcess[str]:
    """pytest in `root` with nmax's plugin, without the gate's pytest environment."""
    clean = {k: v for k, v in os.environ.items() if not k.startswith("PYTEST_")}
    return subprocess.run(
        [sys.executable, "-m", "pytest", "-p", "nmax", *args],
        cwd=root,
        env=clean | {"PYTEST_DISABLE_PLUGIN_AUTOLOAD": "1"},
        capture_output=True,
        text=True,
        timeout=60,
    )


# Each report's phase, node ID, outcome and text (a skip's reason), one JSON object a line.
REPORTS = """\
import json


def pytest_runtest_logreport(report):
    skip = isinstance(report.longrepr, tuple)
    text = report.longrepr[2] if skip else report.longreprtext
    with open("reports.jsonl", "a") as f:
        f.write(json.dumps({"when": report.when, "nodeid": report.nodeid,
                            "outcome": report.outcome, "text": text}) + "\\n")
"""


def reports(root: Path) -> list[dict[str, str]]:
    path = root / "reports.jsonl"
    assert path.exists()
    return [cast(dict[str, str], json.loads(line)) for line in path.read_text().splitlines()]


ASSUMES = """\
import nmax

quota_error = nmax.assumption(
    "quota_error",
    about="toy:geocoder",
    statement="quota exhaustion returns OVER_QUERY_LIMIT",
    context="seen in the toy's logs, toy API v3\\nno test or page states it",
)
"""

REPORT = """\
nmax: assumption (a report, not a check)
  about:     toy:geocoder
  statement: quota exhaustion returns OVER_QUERY_LIMIT
  context:   seen in the toy's logs, toy API v3
             no test or page states it"""

ITEM = "test_a.py::quota_error::nmax_assumption"


def test_an_assumption_must_be_listed_as_its_nmax_assumption_item(tmp_path: Path) -> None:
    write(tmp_path, {"test_a.py": ASSUMES})
    child = pytest_child(tmp_path, "--collect-only", "-q")
    assert child.returncode == 0, child.stdout + child.stderr
    assert [line for line in child.stdout.splitlines() if "::" in line] == [ITEM]


def test_nmax_assumption_must_be_reported_skipped_with_its_report_and_the_run_exit_0(
    tmp_path: Path,
) -> None:
    write(tmp_path, {"conftest.py": REPORTS, "test_a.py": ASSUMES})
    child = pytest_child(tmp_path)
    assert child.returncode == 0, child.stdout + child.stderr
    found = reports(tmp_path)
    assert [(r["when"], r["outcome"]) for r in found] == [
        ("setup", "passed"),
        ("call", "skipped"),
        ("teardown", "passed"),
    ]
    assert {r["nodeid"] for r in found} == {ITEM}
    assert found[1]["text"] == f"Skipped: {REPORT}"
    assert "1 skipped" in child.stdout


def test_the_summary_section_must_show_the_assumption_s_report(tmp_path: Path) -> None:
    write(tmp_path, {"test_a.py": ASSUMES})
    child = pytest_child(tmp_path)
    assert child.returncode == 0, child.stdout + child.stderr
    lines = child.stdout.splitlines()
    sections = [i for i, line in enumerate(lines) if line.startswith("=") and " nmax " in line]
    assert len(sections) == 1, child.stdout
    shown = [line for line in lines[sections[0] + 1 : -1] if line]
    assert shown == REPORT.splitlines()


def test_a_skip_mark_on_an_assumption_must_still_fail_collection(tmp_path: Path) -> None:
    write(
        tmp_path, {"test_a.py": "import pytest\n" + ASSUMES + "\npytestmark = pytest.mark.skip\n"}
    )
    child = pytest_child(tmp_path)
    assert child.returncode == 4, child.stdout + child.stderr
    assert (
        f"nmax: {ITEM} carries pytest's `skip` mark: nmax items are never skipped or xfailed; "
        "remove the mark"
    ) in child.stderr


TWICE = (
    REPORTS
    + """
import pytest
from _pytest.runner import runtestprotocol


@pytest.hookimpl(tryfirst=True)
def pytest_runtest_protocol(item, nextitem):
    item.ihook.pytest_runtest_logstart(nodeid=item.nodeid, location=item.location)
    runtestprotocol(item, nextitem=item)
    runtestprotocol(item, nextitem=nextitem)
    item.ihook.pytest_runtest_logfinish(nodeid=item.nodeid, location=item.location)
    return True
"""
)


def test_an_assumption_run_a_second_time_must_report_it_again(tmp_path: Path) -> None:
    # No red to repeat: a second run of an assumption skips again with its report.
    write(tmp_path, {"conftest.py": TWICE, "test_a.py": ASSUMES})
    child = pytest_child(tmp_path)
    assert child.returncode == 0, child.stdout + child.stderr
    calls = [r for r in reports(tmp_path) if r["when"] == "call"]
    assert [r["outcome"] for r in calls] == ["skipped", "skipped"]
    assert [r["text"] for r in calls] == [f"Skipped: {REPORT}"] * 2


# N1: a skip mark a hook adds at setup, after collection's mark refusal, is placed by pytest at
# the item's own location, which needs a line (it crashed pytest, exit 3, while nmax items had
# none). The item is placed at its declaration's line.
MARKS_AT_SETUP = """\
import json

import pytest


@pytest.hookimpl(tryfirst=True)
def pytest_runtest_setup(item):
    item.add_marker(pytest.mark.skip(reason="from a hook"))


def pytest_runtest_logreport(report):
    if report.when == "setup":
        with open("placed.json", "w") as f:
            json.dump(list(report.longrepr), f)
"""


def test_a_skip_mark_added_at_setup_must_place_the_item_at_its_declaration(tmp_path: Path) -> None:
    write(tmp_path, {"conftest.py": MARKS_AT_SETUP, "test_a.py": ASSUMES})
    child = pytest_child(tmp_path)
    assert child.returncode == 0, child.stdout + child.stderr
    placed = tmp_path / "placed.json"
    assert placed.exists(), child.stdout
    declared = 1 + ASSUMES.splitlines().index("quota_error = nmax.assumption(")
    assert json.loads(placed.read_text()) == [
        str(tmp_path / "test_a.py"),
        declared,
        "Skipped: from a hook",
    ]
