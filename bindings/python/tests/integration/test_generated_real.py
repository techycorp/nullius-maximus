"""The generated `nmax_real` item (writer's calls 12 and 14; the counterpart of
bindings/node/ts/tests/integration/generated-real.test.ts), through child pytests on fixture
projects: made only under `NMAX_REAL=1`, one per claim; any other value refused before collection;
run, it judges the real tier, fails a red claim with exactly the core's text, and puts a green one's
version note and block of runs in the summary section `nmax`. The children load the plugin with `-p
nmax`, autoload off, and keep pytest's cache provider on (a consumer's default), so `--lf` after a
red is exercised too."""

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


DROPPED = frozenset({"NMAX_REAL", "CI", "BUILD_NUMBER"})


def pytest_child(
    root: Path, *args: str, nmax_real: str | None = None, ci: bool = False
) -> subprocess.CompletedProcess[str]:
    """pytest in `root` with nmax's plugin, without the gate's pytest environment,
    `NMAX_REAL` or a CI runner's `CI` and `BUILD_NUMBER` (pytest's CI mode prints
    the short summary's messages whole), then with `NMAX_REAL` as given, and with
    `CI=true` (pytest's CI mode) when `ci`."""
    clean = {
        k: v for k, v in os.environ.items() if not k.startswith("PYTEST_") and k not in DROPPED
    }
    real = {} if nmax_real is None else {"NMAX_REAL": nmax_real}
    mode = {"CI": "true"} if ci else {}
    return subprocess.run(
        [sys.executable, "-m", "pytest", "-p", "nmax", *args],
        cwd=root,
        env=clean | {"PYTEST_DISABLE_PLUGIN_AUTOLOAD": "1"} | real | mode,
        capture_output=True,
        text=True,
        timeout=60,
    )


def line_of(text: str, marker: str) -> int:
    """The 1-based line of `marker` in `text`, found exactly once."""
    lines = [i for i, line in enumerate(text.splitlines(), 1) if marker in line]
    assert len(lines) == 1, (marker, lines)
    return lines[0]


def collected(child: subprocess.CompletedProcess[str]) -> list[str]:
    return sorted(line for line in child.stdout.splitlines() if "::" in line)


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
    found = [cast(dict[str, str], json.loads(line)) for line in path.read_text().splitlines()]
    path.unlink()
    return found


CLAIMS = """\
import nmax

SVC = nmax.subject(
    about="toy:svc",
    real=lambda: {"status": 200},
    unreachable=lambda: {"status": 503},
    version_probe=lambda v: "2.1.340",
)


@nmax.stand_in(SVC)
def ok():
    return {"status": 200}


@nmax.perturbation(SVC)
def status_500(real):
    return {"status": 500}


@nmax.perturbation(SVC)
def same(real):
    return dict(real)


def check(v, t):
    with t.asserting():
        if v["status"] != 200:
            raise AssertionError(f"expected 200, got {v['status']}")


@nmax.claim(
    SVC,
    statement="the status is 200",
    scope="a toy in this process",
    version=">=2.1.339",
    control=None,
    faithful=[ok],
    fails_if=[status_500],
)
def isolated(v, t):
    check(v, t)


@nmax.claim(
    SVC,
    statement="the status is 200",
    scope="a toy in this process",
    version=">=2.1.339",
    control=None,
    faithful=[ok],
    fails_if=[same],
)
def no_op(v, t):
    check(v, t)
"""


def test_a_fast_session_must_make_no_nmax_real_item_and_nmax_real_1_one_per_claim(
    tmp_path: Path,
) -> None:
    write(tmp_path, {"test_a.py": CLAIMS})
    fast = ["test_a.py::isolated::nmax_fast", "test_a.py::no_op::nmax_fast"]
    unset = pytest_child(tmp_path, "--collect-only", "-q")
    assert unset.returncode == 0, unset.stdout + unset.stderr
    assert collected(unset) == fast
    empty = pytest_child(tmp_path, "--collect-only", "-q", nmax_real="")
    assert empty.returncode == 0, empty.stdout + empty.stderr
    assert collected(empty) == fast
    real = pytest_child(tmp_path, "--collect-only", "-q", nmax_real="1")
    assert real.returncode == 0, real.stdout + real.stderr
    assert collected(real) == sorted(
        [*fast, "test_a.py::isolated::nmax_real", "test_a.py::no_op::nmax_real"]
    )


def test_a_bad_nmax_real_must_be_refused_before_collection(tmp_path: Path) -> None:
    # A module that records being imported: collection imports it.
    write(tmp_path, {"test_a.py": CLAIMS + '\nopen("imported", "w").close()\n'})
    child = pytest_child(tmp_path, "--collect-only", "-q", nmax_real="yes")
    assert child.returncode == 4, child.stdout + child.stderr
    assert (
        'nmax: NMAX_REAL is "yes"; it must be unset, "" (the fast tier only) or "1" (the real '
        "tier too)"
    ) in child.stderr
    assert not (tmp_path / "imported").exists()


def test_nmax_real_must_pass_a_real_green_claim_and_fail_a_red_one_with_the_core_s_text(
    tmp_path: Path,
) -> None:
    write(tmp_path, {"conftest.py": REPORTS, "test_a.py": CLAIMS})
    child = pytest_child(tmp_path, "-k", "nmax_real", "-p", "no:randomly", nmax_real="1")
    assert child.returncode == 1, child.stdout + child.stderr
    red_text = "\n".join(
        [
            "the status is 200",
            "  scope: a toy in this process",
            "  version: >=2.1.339 (toy:svc is 2.1.340)",
            "the claim's evidence doesn't hold:",
            (
                "  perturbation test_a::same in the claim's process: needs an assertion failure, "
                "got a pass"
            ),
            "nmax: test_a::no_op: runs",
            "  the real system: a pass",
            "  perturbation test_a::same in the claim's process: a pass",
        ]
    )
    assert reports(tmp_path) == [
        {"nodeid": "test_a.py::isolated::nmax_real", "outcome": "passed", "text": ""},
        {"nodeid": "test_a.py::no_op::nmax_real", "outcome": "failed", "text": red_text},
    ]
    names = (
        "nmax: test_a::no_op: the real system\n"
        "nmax: test_a::no_op: perturbation test_a::same in the claim's process\n"
    )
    captured = child.stdout.find("Captured stderr call -")
    assert captured != -1, child.stdout
    assert child.stdout.find(names, captured) != -1, child.stdout
    # The green claim's version note, then its block of runs, in the summary section.
    lines = child.stdout.splitlines()
    sections = [i for i, line in enumerate(lines) if line.startswith("=") and " nmax " in line]
    assert len(sections) == 1, child.stdout
    shown = [line for line in lines[sections[0] + 1 :] if line and not line.startswith("=")]
    assert shown[:4] == [
        "nmax: test_a::isolated: version: toy:svc is 2.1.340; the claim says >=2.1.339",
        "nmax: test_a::isolated: runs",
        "  the real system: a pass",
        (
            "  perturbation test_a::status_500 in the claim's process: an assertion failure at "
            f"test_a.py:{line_of(CLAIMS, 'raise AssertionError')}"
        ),
    ]
    assert "nmax: test_a::no_op: runs" not in "\n".join(shown)

    # The cache provider's `--lf` reruns only the red item, with the same text.
    again = pytest_child(tmp_path, "--lf", "-p", "no:randomly", nmax_real="1")
    assert again.returncode == 1, again.stdout + again.stderr
    assert reports(tmp_path) == [
        {"nodeid": "test_a.py::no_op::nmax_real", "outcome": "failed", "text": red_text},
    ]


def nmax_section(stdout: str) -> list[str]:
    """The lines of the summary section `nmax`, up to the next section's rule."""
    lines = stdout.splitlines()
    starts = [i for i, line in enumerate(lines) if line.startswith("=") and " nmax " in line]
    assert len(starts) == 1, stdout
    after = lines[starts[0] + 1 :]
    ends = [i for i, line in enumerate(after) if line.startswith("=")]
    return after[: ends[0]] if ends else after


def short_summary(stdout: str) -> str:
    """pytest's short test summary: what follows its rule."""
    _, rule, rest = stdout.partition(" short test summary info ")
    assert rule, stdout
    return rest


def test_pytest_s_ci_mode_must_leave_the_nmax_section_and_the_red_claim_s_text_as_they_are(
    tmp_path: Path,
) -> None:
    write(tmp_path, {"conftest.py": REPORTS, "test_a.py": CLAIMS})
    args = ("-k", "nmax_real", "-p", "no:randomly")
    plain = pytest_child(tmp_path, *args, nmax_real="1")
    plain_reports = reports(tmp_path)
    ci = pytest_child(tmp_path, *args, nmax_real="1", ci=True)
    ci_reports = reports(tmp_path)
    assert (plain.returncode, ci.returncode) == (1, 1), plain.stdout + ci.stdout
    # CI mode reached the child: its short summary carries the red's text past its first line.
    block = "nmax: test_a::no_op: runs"
    shown = (block in short_summary(plain.stdout), block in short_summary(ci.stdout))
    assert shown == (False, True), ci.stdout
    section = nmax_section(plain.stdout)
    assert section[:2] == [
        "nmax: test_a::isolated: version: toy:svc is 2.1.340; the claim says >=2.1.339",
        "nmax: test_a::isolated: runs",
    ], plain.stdout
    assert nmax_section(ci.stdout) == section, ci.stdout
    assert len(plain_reports) == 2
    assert ci_reports == plain_reports


def test_a_green_nmax_fast_must_put_no_block_in_the_summary_section(tmp_path: Path) -> None:
    write(tmp_path, {"test_a.py": CLAIMS})
    child = pytest_child(tmp_path, "-k", "isolated", nmax_real="1")
    assert child.returncode == 0, child.stdout + child.stderr
    assert "2 passed" in child.stdout
    assert child.stdout.count("nmax: test_a::isolated: runs") == 1


# pytest's outcomes inside a real-tier run (writer's call 10): a skip or xfail in the control, the
# real run, a perturbation or the version probe errors that step, so a red `nmax_real` fails; it
# never becomes a skip or an xfail.

OUTCOMES = """\
import pytest

import nmax


def probe(v):
    return "1.0.0"


def skipping_probe(v):
    pytest.skip("probe skipped")


def make(about, version_probe):
    return nmax.subject(
        about=about,
        real=lambda: {"status": 200},
        unreachable=lambda: {"status": 503},
        version_probe=version_probe,
    )


SVC = make("toy:svc", probe)
PROBED = make("toy:probed", skipping_probe)


@nmax.stand_in(SVC)
def ok():
    return {"status": 200}


@nmax.perturbation(SVC)
def status_500(real):
    return {"status": 500}


@nmax.perturbation(SVC)
def xfailing(real):
    pytest.xfail("perturbation xfailed")


@nmax.stand_in(PROBED)
def probed_ok():
    return {"status": 200}


@nmax.perturbation(PROBED)
def probed_500(real):
    return {"status": 500}


def check(v, t):
    with t.asserting():
        assert v["status"] == 200


COMMON = {"statement": "the status is 200", "scope": "a toy in this process", "version": "any"}


@nmax.claim(SVC, **COMMON, control=None, faithful=[ok], fails_if=[status_500])
def skipping_control(v, t):
    pytest.skip("control skipped")


@nmax.claim(SVC, **COMMON, control=skipping_control, faithful=[ok], fails_if=[status_500])
def controlled(v, t):
    check(v, t)


@nmax.claim(SVC, **COMMON, control=None, faithful=[ok], fails_if=[status_500])
def xfails_in_real(v, t):
    pytest.xfail("real xfailed")


@nmax.claim(SVC, **COMMON, control=None, faithful=[ok], fails_if=[xfailing])
def xfailing_perturbation(v, t):
    check(v, t)


@nmax.claim(PROBED, **COMMON, control=None, faithful=[probed_ok], fails_if=[probed_500])
def skipping_probe_claim(v, t):
    check(v, t)
"""

SKIPPED = "pytest.skip inside a run: nmax runs can't be skipped (Skipped: {})"
XFAILED = "pytest.xfail inside a run: nmax runs can't be xfailed (XFailed: {})"

OUTCOME_CASES = {
    "test_a.py::skipping_control::nmax_real": SKIPPED.format("control skipped"),
    "test_a.py::controlled::nmax_real": SKIPPED.format("control skipped"),
    "test_a.py::xfails_in_real::nmax_real": XFAILED.format("real xfailed"),
    "test_a.py::xfailing_perturbation::nmax_real": XFAILED.format("perturbation xfailed"),
    "test_a.py::skipping_probe_claim::nmax_real": SKIPPED.format("probe skipped"),
}


def test_a_skip_or_xfail_in_any_real_tier_run_must_fail_nmax_real_not_skip_or_xfail_it(
    tmp_path: Path,
) -> None:
    write(tmp_path, {"conftest.py": REPORTS, "test_a.py": OUTCOMES})
    child = pytest_child(tmp_path, "-k", "nmax_real", "-p", "no:randomly", nmax_real="1")
    got = {r["nodeid"]: r for r in reports(tmp_path)}
    # Every item's outcome at once, before the exit code, so each step's red shows.
    assert {k: r["outcome"] for k, r in got.items()} == dict.fromkeys(OUTCOME_CASES, "failed")
    assert {k: OUTCOME_CASES[k] in r["text"] for k, r in got.items()} == dict.fromkeys(
        OUTCOME_CASES, True
    )
    assert child.returncode == 1, child.stdout + child.stderr
    stats = child.stdout.splitlines()[-1]
    assert "5 failed" in stats, stats
    assert "skipped" not in stats, stats
    assert "xfailed" not in stats, stats
