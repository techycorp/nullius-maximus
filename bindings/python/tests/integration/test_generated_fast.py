"""The generated `nmax_fast` item (writer's calls 10 and 14), through child pytests on fixture
projects: a red claim fails with exactly the core's text and its run names on stderr; a passing
claim's notes go to the summary section `nmax`; pytest's skip inside a run fails the item;
skip and xfail marks, a second run of an item, and xdist are refused. The children load the
plugin with `-p nmax`, autoload off, and keep pytest's cache provider on (a consumer's
default)."""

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


def line_of(text: str, marker: str) -> int:
    """The 1-based line of `marker` in `text`, found exactly once."""
    lines = [i for i, line in enumerate(text.splitlines(), 1) if marker in line]
    assert len(lines) == 1, (marker, lines)
    return lines[0]


# Each call report's node ID, outcome and failure text, one JSON object a line.
REPORTS = """\
import json


def pytest_runtest_logreport(report):
    if report.when == "call":
        with open("reports.jsonl", "a") as f:
            f.write(json.dumps({"nodeid": report.nodeid, "outcome": report.outcome,
                                "text": report.longreprtext}) + "\\n")
"""


def reports(root: Path) -> list[dict[str, str]]:
    path = root / "reports.jsonl"
    assert path.exists()
    return [cast(dict[str, str], json.loads(line)) for line in path.read_text().splitlines()]


PRELUDE = """\
import pytest

import nmax

GEO = nmax.subject(about="toy:geo", real=lambda: "OK", unreachable=lambda: "DOWN")


@nmax.stand_in(GEO)
def faithful_geo():
    return "OK"


@nmax.stand_in(GEO)
def always_ok():
    return "OK"


@nmax.stand_in(GEO)
def always_zero():
    return "ZERO"
"""

CARELESS = (
    PRELUDE
    + """

@nmax.claim(
    GEO,
    statement="a known address returns OK",
    scope="a toy in this process",
    version="any",
    control=None,
    faithful=[faithful_geo],
    fails_if=[always_ok],
)
def careless(g, t):
    with t.asserting():
        if g != "OK":
            raise AssertionError(f"expected OK, got {g}")
"""
)

GREEN = CARELESS.replace("fails_if=[always_ok]", "fails_if=[always_zero]")

NOTED = (
    PRELUDE
    + """

@nmax.perturbation(GEO)
def answers_nope(real):
    return "NOPE"


@nmax.claim(
    GEO,
    clauses={"KNOWN": "a known address returns OK", "OTHER": "checked only in the real tier"},
    scope="a toy in this process",
    version="any",
    control=None,
    faithful=[faithful_geo],
    fails_if={"KNOWN": [always_zero], "OTHER": [answers_nope]},
)
def noted(g, t):
    with t.clause("KNOWN"):
        assert g == "OK"
    with t.clause("KNOWN"):
        assert isinstance(g, str)
    with t.clause("OTHER"):
        assert g != "NOPE"
"""
)


def test_a_red_claim_must_fail_with_exactly_the_core_s_text_and_print_its_run_names(
    tmp_path: Path,
) -> None:
    write(tmp_path, {"conftest.py": REPORTS, "test_a.py": CARELESS})
    child = pytest_child(tmp_path)
    assert child.returncode == 1, child.stdout + child.stderr
    place = line_of(CARELESS, 'raise AssertionError(f"expected OK, got {g}")')
    assert reports(tmp_path) == [
        {
            "nodeid": "test_a.py::careless::nmax_fast",
            "outcome": "failed",
            "text": "\n".join(
                [
                    "a known address returns OK",
                    "  scope: a toy in this process",
                    "  version: any",
                    "the claim's evidence doesn't hold:",
                    (
                        "  wrong-world stand-in test_a::always_ok: needs an assertion failure, "
                        "got a pass"
                    ),
                    "nmax: test_a::careless: runs",
                    "  faithful stand-in test_a::faithful_geo: a pass",
                    "  wrong-world stand-in test_a::always_ok: a pass",
                    f"  unreachable stand-in of toy:geo: an assertion failure at test_a.py:{place}",
                    "    AssertionError: expected OK, got DOWN",
                ]
            ),
        }
    ]
    names = (
        "nmax: test_a::careless: faithful stand-in test_a::faithful_geo\n"
        "nmax: test_a::careless: wrong-world stand-in test_a::always_ok\n"
        "nmax: test_a::careless: unreachable stand-in of toy:geo\n"
    )
    section = child.stdout.find("Captured stderr call -")
    assert section != -1, child.stdout
    assert child.stdout.find(names, section) != -1, child.stdout


def test_a_passing_claim_s_notes_must_show_in_the_summary_section(tmp_path: Path) -> None:
    write(tmp_path, {"test_a.py": NOTED})
    child = pytest_child(tmp_path)
    assert child.returncode == 0, child.stdout + child.stderr
    lines = child.stdout.splitlines()
    sections = [i for i, line in enumerate(lines) if line.startswith("=") and " nmax " in line]
    assert len(sections) == 1, child.stdout
    site = line_of(NOTED, "assert isinstance(g, str)") - 1
    # The section's lines: up to the stats line, pytest's blank lines left out.
    shown = [line for line in lines[sections[0] + 1 : -1] if line]
    assert shown == [
        "nmax: test_a::noted: clause OTHER: wrong world only in the real tier",
        (
            f"nmax: test_a::noted: clause KNOWN: the assertion at test_a.py:{site} failed in no "
            "wrong world of this tier"
        ),
    ]


def test_a_green_claim_without_notes_must_add_no_summary_section(tmp_path: Path) -> None:
    write(tmp_path, {"test_a.py": GREEN})
    child = pytest_child(tmp_path)
    assert child.returncode == 0, child.stdout + child.stderr
    assert "1 passed" in child.stdout
    assert " nmax " not in child.stdout


SKIPS = GREEN.replace(
    "    with t.asserting():", '    pytest.skip("not today")\n    with t.asserting():'
)


def test_pytest_skip_in_a_body_must_fail_the_item_not_skip_it(tmp_path: Path) -> None:
    assert SKIPS != GREEN
    write(tmp_path, {"conftest.py": REPORTS, "test_a.py": SKIPS})
    child = pytest_child(tmp_path)
    assert child.returncode == 1, child.stdout + child.stderr
    [report] = reports(tmp_path)
    assert report["outcome"] == "failed"
    assert (
        "    pytest.skip inside a run: nmax runs can't be skipped (Skipped: not today)"
        in report["text"]
    )


# Marks (writer's call 10): refused at collection, naming the item.

MODIFY_ITEMS = """\
import pytest


def pytest_collection_modifyitems(items):
    for item in items:
        item.add_marker(pytest.mark.skip(reason="from a hook"))
"""

MARKED = [
    pytest.param({"test_a.py": GREEN + "\npytestmark = pytest.mark.skip\n"}, "skip", id="module"),
    pytest.param(
        {
            "test_a.py": GREEN.replace(
                "def careless", "@pytest.mark.skipif(True, reason='x')\ndef careless"
            )
        },
        "skipif",
        id="function-skipif",
    ),
    pytest.param(
        {"test_a.py": GREEN.replace("def careless", "@pytest.mark.xfail\ndef careless")},
        "xfail",
        id="function-xfail",
    ),
    pytest.param({"conftest.py": MODIFY_ITEMS, "test_a.py": GREEN}, "skip", id="a-hook"),
]


@pytest.mark.parametrize(("files", "mark"), MARKED)
def test_a_skip_or_xfail_mark_on_an_nmax_item_must_fail_collection(
    tmp_path: Path, files: dict[str, str], mark: str
) -> None:
    write(tmp_path, files)
    child = pytest_child(tmp_path)
    assert child.returncode == 4, child.stdout + child.stderr
    assert (
        f"nmax: test_a.py::careless::nmax_fast carries pytest's `{mark}` mark: nmax items are "
        "never skipped or xfailed; remove the mark"
    ) in child.stderr


def test_an_unmarked_nmax_item_must_run(tmp_path: Path) -> None:
    write(tmp_path, {"test_a.py": GREEN})
    child = pytest_child(tmp_path)
    assert child.returncode == 0, child.stdout + child.stderr
    assert "1 passed" in child.stdout


# A second run of one item (writer's call 10): refused, repeating the first run's outcome.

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

RERUNS = [
    pytest.param(GREEN, "passed", "the first run passed", id="green"),
    pytest.param(
        CARELESS, "failed", "the first run was red:\na known address returns OK", id="red"
    ),
]


@pytest.mark.parametrize(("module", "first", "said"), RERUNS)
def test_an_nmax_item_run_a_second_time_must_fail_repeating_the_first_outcome(
    tmp_path: Path, module: str, first: str, said: str
) -> None:
    write(tmp_path, {"conftest.py": TWICE, "test_a.py": module})
    child = pytest_child(tmp_path)
    assert child.returncode == 1, child.stdout + child.stderr
    [one, two] = reports(tmp_path)
    assert (one["outcome"], two["outcome"]) == (first, "failed")
    rerun = "nmax: test_a.py::careless::nmax_fast ran a second time: nmax items are never rerun"
    assert two["text"].startswith(f"{rerun}; {said}")


# pytest's cache-driven reruns, each a new session: an nmax item is run again by them, not
# refused as a second run, and its red text is the claim's own.

AND_A_PASSING_TEST = (
    CARELESS
    + """

def test_passes():
    pass
"""
)

CACHE_FLAGS = [
    pytest.param("--lf", ["careless::nmax_fast"], 1, id="last-failed"),
    pytest.param("--ff", ["careless::nmax_fast", "test_passes"], 1, id="failed-first"),
    # Stepwise stops the session at the first failure: pytest's "interrupted", exit 2.
    pytest.param("--sw", ["careless::nmax_fast"], 2, id="stepwise"),
]


@pytest.mark.parametrize(("flag", "ran", "code"), CACHE_FLAGS)
def test_a_red_nmax_item_must_run_again_under_pytest_s_cache_flags(
    tmp_path: Path, flag: str, ran: list[str], code: int
) -> None:
    write(tmp_path, {"conftest.py": REPORTS, "test_a.py": AND_A_PASSING_TEST})
    first = pytest_child(tmp_path, flag)
    assert first.returncode == code, first.stdout + first.stderr
    (tmp_path / "reports.jsonl").unlink()
    again = pytest_child(tmp_path, flag)
    assert again.returncode == code, again.stdout + again.stderr
    found = reports(tmp_path)
    assert [r["nodeid"].removeprefix("test_a.py::") for r in found] == ran
    assert found[0]["outcome"] == "failed"
    assert found[0]["text"].startswith("a known address returns OK\n"), found[0]["text"]
    assert [r["outcome"] for r in found[1:]] == ["passed"] * (len(ran) - 1)


# xdist (writer's call 10): refused at configure. xdist isn't a dependency: its option and its
# worker's attribute are stood in for by a plugin and a conftest (a source claim, the plan's PY5).

XDIST_OPTION = """\
def pytest_addoption(parser):
    # xdist's own call: pytest reserves lowercase short options, `_addoption` bypasses that.
    parser.getgroup("xdist")._addoption(
        "-n", "--numprocesses", dest="numprocesses", type=int, default=None
    )
"""

WORKER = """\
import pytest


@pytest.hookimpl(tryfirst=True)
def pytest_configure(config):
    config.workerinput = {"workerid": "gw0"}
"""


def test_xdist_s_numprocesses_above_zero_must_be_refused_and_zero_accepted(
    tmp_path: Path,
) -> None:
    write(tmp_path, {"xdist_option.py": XDIST_OPTION, "test_a.py": GREEN})
    refused = pytest_child(tmp_path, "-p", "xdist_option", "-n", "2")
    assert refused.returncode == 4, refused.stdout + refused.stderr
    assert (
        "nmax: pytest-xdist's `-n 2` runs tests in worker processes, which nmax doesn't support: "
        "run without `-n`, or with `-n 0`"
    ) in refused.stderr
    accepted = pytest_child(tmp_path, "-p", "xdist_option", "-n", "0")
    assert accepted.returncode == 0, accepted.stdout + accepted.stderr
    assert "1 passed" in accepted.stdout


def test_a_session_inside_an_xdist_worker_must_be_refused(tmp_path: Path) -> None:
    write(tmp_path, {"conftest.py": WORKER, "test_a.py": GREEN})
    child = pytest_child(tmp_path)
    assert child.returncode == 4, child.stdout + child.stderr
    assert (
        "nmax: this session is a pytest-xdist worker (`config.workerinput` is set), which nmax "
        "doesn't support: run without `-n`, or with `-n 0`"
    ) in child.stderr
