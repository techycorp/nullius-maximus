"""The `nmax-real-guard` console script end to end (the plan's "Ratchet and real-tier guard"; the
counterpart of bindings/node/ts/tests/integration/real-guard.test.ts): with `NMAX_REAL=1`, `pytest
--collect-only` with the run's own arguments must list a `::nmax_real` item; after the run,
each listed one must have passed or failed, as nmax's plugin records them (`--nmax-outcomes`). A
listing alone is fooled by an item a hook skips: listed, skipped, and the run exits 0. Through
the installed script on fixture projects, with pytest's plugin autoload on (a consumer's
default) and pytest-randomly off, so the files' order is the run's."""

import os
import subprocess
import sys
from collections.abc import Mapping
from pathlib import Path

import pytest

pytestmark = pytest.mark.child

BIN = Path(sys.executable).parent / "nmax-real-guard"


def write(root: Path, files: Mapping[str, str]) -> None:
    for name, text in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        _ = path.write_text(text)


def guard(root: Path, files: Mapping[str, str], *args: str) -> subprocess.CompletedProcess[str]:
    """The installed `nmax-real-guard` in a project of `files`, without the gate's pytest
    environment or `NMAX_REAL`."""
    write(root, {"pyproject.toml": "[tool.pytest.ini_options]\n", **files})
    assert BIN.exists(), BIN
    clean = {
        k: v for k, v in os.environ.items() if not k.startswith("PYTEST_") and k != "NMAX_REAL"
    }
    return subprocess.run(
        [str(BIN), *args, "-p", "no:randomly"],
        cwd=root,
        env=clean,
        capture_output=True,
        text=True,
        timeout=60,
    )


def last_line(text: str) -> str:
    return text.rstrip().split("\n")[-1]


HEAD = """\
import pytest

import nmax

SVC = nmax.subject(about="toy:svc", real=lambda: 200, unreachable=lambda: 503)


@nmax.stand_in(SVC)
def ok():
    return 200


@nmax.perturbation(SVC)
def status_500(real):
    return 500


@nmax.perturbation(SVC)
def same(real):
    return real
"""


def claim_of(name: str, red: bool = False) -> str:
    """A claim named `name`; `red` makes its no-op perturbation the wrong world."""
    world = "same" if red else "status_500"
    return f"""

@nmax.claim(SVC, statement="the status is 200", scope="a toy service in this process",
            version="any", control=None, faithful=[ok], fails_if=[{world}])
def {name}(status, t):
    with t.asserting():
        assert status == 200
"""


GREEN = HEAD + claim_of("status_ok")
OK = "nmax-real-guard: ok (1 real-tier test ran)"
STATUS_OK = "tests/test_a.py::status_ok::nmax_real"


def test_the_guard_must_pass_a_real_tier_whose_nmax_real_items_ran_counting_each(
    tmp_path: Path,
) -> None:
    files = {"tests/test_a.py": GREEN, "tests/test_b.py": HEAD + claim_of("also_ok")}
    child = guard(tmp_path, files)
    assert child.returncode == 0, child.stdout + child.stderr
    assert child.stdout.rstrip().endswith("nmax-real-guard: ok (2 real-tier tests ran)")
    assert "4 passed" in child.stdout


# A review's repro (S1): a module skipped at collection is left out of the listing and the
# run alike, so only the run's collection reports show it.
SKIPPED_AT_COLLECTION = (
    'import pytest\n\npytest.importorskip("no_such_sdk_xyz")\n' + HEAD + claim_of("needs_sdk")
)


def test_the_guard_must_fail_naming_a_module_skipped_at_collection(tmp_path: Path) -> None:
    files = {"tests/test_a.py": GREEN, "tests/test_b.py": SKIPPED_AT_COLLECTION}
    child = guard(tmp_path, files)
    assert child.returncode == 1, child.stdout + child.stderr
    assert last_line(child.stderr) == (
        "nmax-real-guard: 1 module was skipped at collection, so no real-tier test in it can "
        "be listed or run: tests/test_b.py (Skipped: could not import 'no_such_sdk_xyz': No "
        "module named 'no_such_sdk_xyz')"
    )


NONE_LISTED = (
    "nmax-real-guard: pytest lists no real-tier test (`<file>::<claim>::nmax_real`) with these "
    "arguments"
)


@pytest.mark.parametrize(
    ("files", "args"),
    [
        pytest.param({"tests/test_a.py": "def test_plain():\n    pass\n"}, (), id="no-claim"),
        pytest.param({"tests/test_a.py": GREEN}, ("-k", "not status_ok"), id="deselected"),
    ],
)
def test_the_guard_must_fail_before_running_anything_when_no_nmax_real_is_listed(
    tmp_path: Path, files: dict[str, str], args: tuple[str, ...]
) -> None:
    child = guard(tmp_path, files, *args)
    assert child.returncode == 1, child.stdout + child.stderr
    assert last_line(child.stderr) == NONE_LISTED
    assert child.stdout == ""


SKIPS_REAL = """\
import pytest


def pytest_runtest_setup(item):
    if item.name == "nmax_real":
        pytest.skip("not today")
"""

# Drops the real-tier items in the run, not in the guard's `--collect-only` listing.
DROPS_REAL_IN_THE_RUN = """\
def pytest_collection_modifyitems(config, items):
    if not config.option.collectonly:
        items[:] = [i for i in items if i.name != "nmax_real"]
"""

STOPS_FIRST = """\
import pytest


def test_stops():
    pytest.exit("enough", returncode=0)
"""


@pytest.mark.parametrize(
    "files",
    [
        pytest.param(
            {"tests/conftest.py": DROPS_REAL_IN_THE_RUN, "tests/test_a.py": GREEN},
            id="a-hook-drops-it",
        ),
        pytest.param(
            {"tests/test_0.py": STOPS_FIRST, "tests/test_a.py": GREEN}, id="the-session-stops"
        ),
    ],
)
def test_the_guard_must_fail_after_a_run_that_exits_0_leaving_a_listed_nmax_real_unrun(
    tmp_path: Path, files: dict[str, str]
) -> None:
    child = guard(tmp_path, files)
    assert child.returncode == 1, child.stdout + child.stderr
    assert last_line(child.stderr) == (
        "nmax-real-guard: 1 of 1 listed real-tier tests didn't run (deselected during the run, "
        f"or left out when the session stopped early): {STATUS_OK}"
    )


FAILS_FIRST = """\
def test_fails():
    assert False
"""


@pytest.mark.parametrize(
    ("files", "args"),
    [
        pytest.param({"tests/test_a.py": HEAD + claim_of("status_ok", red=True)}, (), id="red"),
        pytest.param(
            {"tests/test_0.py": FAILS_FIRST, "tests/test_a.py": GREEN}, ("-x",), id="x-stops"
        ),
        # nmax's plugin fails a real-tier item a hook skips, so the run is red.
        pytest.param(
            {"tests/conftest.py": SKIPS_REAL, "tests/test_a.py": GREEN}, (), id="a-hook-skips"
        ),
    ],
)
def test_the_guard_must_exit_with_pytest_s_own_code_when_the_real_tier_is_red(
    tmp_path: Path, files: dict[str, str], args: tuple[str, ...]
) -> None:
    child = guard(tmp_path, files, *args)
    assert child.returncode == 1, child.stdout + child.stderr
    assert last_line(child.stderr) == "nmax-real-guard: the real tier is red (pytest exited 1)"


def test_the_guard_must_pass_arguments_after_dashes_to_pytest(tmp_path: Path) -> None:
    files = {"tests/test_a.py": GREEN, "tests/test_b.py": HEAD + claim_of("red_one", red=True)}
    child = guard(tmp_path, files, "--", "tests/test_a.py")
    assert child.returncode == 0, child.stdout + child.stderr
    assert child.stdout.rstrip().endswith(OK)


def test_the_guard_must_fail_before_running_anything_when_the_listing_fails(
    tmp_path: Path,
) -> None:
    child = guard(tmp_path, {"tests/test_a.py": GREEN, "tests/test_b.py": "def broken(:\n"})
    assert child.returncode == 1, child.stdout + child.stderr
    assert "nmax-real-guard: pytest --collect-only exited 2; its last lines:\n" in child.stderr
    assert "1 error" in last_line(child.stderr)
    assert child.stdout == ""


# The run's pytest killed by a signal (N3): no exit code of its own, so the guard names the signal
# and exits 1, as TS's does.
KILLS_ITS_RUN = """\
import os
import signal


def pytest_runtest_setup(item):
    if item.name == "nmax_real":
        os.kill(os.getpid(), signal.SIGKILL)
"""


def test_the_guard_must_name_the_signal_and_exit_1_when_pytest_is_killed(tmp_path: Path) -> None:
    child = guard(tmp_path, {"tests/conftest.py": KILLS_ITS_RUN, "tests/test_a.py": GREEN})
    assert child.returncode == 1, child.stdout + child.stderr
    assert (
        last_line(child.stderr)
        == "nmax-real-guard: the real tier is red (pytest exited on SIGKILL)"
    )
