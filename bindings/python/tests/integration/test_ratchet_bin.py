"""The `nmax-ratchet` console script end to end (the plan's "Ratchet and real-tier guard"; the
counterpart of bindings/node/ts/tests/integration/ratchet-bin.test.ts): it lists the session's tests
through `pytest --collect-only` and nmax's `--nmax-list`, counts each `::nmax_assumption` node ID
once through the core, and judges the count against the count file. Through the installed script on
fixture projects, with pytest's plugin autoload on (a consumer's default)."""

import os
import subprocess
import sys
from collections.abc import Mapping
from pathlib import Path

import pytest

pytestmark = pytest.mark.child

BIN = Path(sys.executable).parent / "nmax-ratchet"


def write(root: Path, files: Mapping[str, str]) -> None:
    for name, text in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        _ = path.write_text(text)


def ratchet(cwd: Path, *args: str) -> subprocess.CompletedProcess[str]:
    """The installed `nmax-ratchet` in `cwd`, without the gate's pytest environment."""
    assert BIN.exists(), BIN
    clean = {
        k: v for k, v in os.environ.items() if not k.startswith("PYTEST_") and k != "NMAX_REAL"
    }
    return subprocess.run(
        [str(BIN), *args], cwd=cwd, env=clean, capture_output=True, text=True, timeout=60
    )


def last_line(text: str) -> str:
    return text.rstrip().split("\n")[-1]


ASSUMES = """\
import nmax

quota_error = nmax.assumption("quota_error", about="toy:geo", statement="quota", context="seen")
retry_after = nmax.assumption("retry_after", about="toy:geo", statement="429", context="seen")


def test_plain():
    pass
"""

ONE_MORE = """\
import nmax

cache = nmax.assumption("cache", about="toy:geo", statement="no cache", context="seen")
"""

PLAIN = """\
def test_plain():
    pass
"""

PYPROJECT = "[tool.pytest.ini_options]\n"


def project(root: Path, count: str | None, **files: str) -> Path:
    write(root, {"pyproject.toml": PYPROJECT, **{f"tests/{n}.py": t for n, t in files.items()}})
    if count is not None:
        _ = (root / "nmax-assumptions").write_text(count)
    return root


def test_the_ratchet_must_pass_from_a_subdirectory_when_the_count_file_beside_pyproject_matches(
    tmp_path: Path,
) -> None:
    root = project(tmp_path, "2\n", test_a=ASSUMES)
    child = ratchet(root / "tests")
    assert child.returncode == 0, child.stdout + child.stderr
    assert child.stdout == "nmax-ratchet: ok (2 assumptions)\n"


def test_the_ratchet_must_read_the_file_given_and_pass_the_rest_to_pytest(tmp_path: Path) -> None:
    root = project(tmp_path, None, test_a=ASSUMES, test_b=ONE_MORE)
    write(root, {"counts/b": "1\n"})
    child = ratchet(root, "--file", "counts/b", "--", "tests/test_b.py")
    assert child.returncode == 0, child.stdout + child.stderr
    assert child.stdout == "nmax-ratchet: ok (1 assumption)\n"


def test_the_ratchet_must_count_each_node_id_once(tmp_path: Path) -> None:
    root = project(tmp_path, "2\n", test_a=ASSUMES)
    child = ratchet(root, "--keep-duplicates", "tests/test_a.py", "tests/test_a.py")
    assert child.returncode == 0, child.stdout + child.stderr
    assert child.stdout == "nmax-ratchet: ok (2 assumptions)\n"


def test_the_ratchet_must_fail_when_there_is_no_count_file_and_assumptions_are_declared(
    tmp_path: Path,
) -> None:
    root = project(tmp_path, None, test_a=ASSUMES)
    child = ratchet(root)
    assert child.returncode == 1, child.stdout + child.stderr
    assert last_line(child.stderr) == (
        "nmax-ratchet: 2 assumptions declared, nmax-assumptions says 0: set it to 2 in this "
        "change (each assumption added raises it, each removed lowers it)"
    )


def test_the_ratchet_must_count_a_missing_count_file_as_zero(tmp_path: Path) -> None:
    root = project(tmp_path, None, test_a=PLAIN)
    child = ratchet(root)
    assert child.returncode == 0, child.stdout + child.stderr
    assert child.stdout == "nmax-ratchet: ok (0 assumptions)\n"


def test_the_ratchet_must_fail_when_pytest_lists_no_test_at_all(tmp_path: Path) -> None:
    root = project(tmp_path, "0\n", test_a=PLAIN)
    child = ratchet(root, "-k", "nothing_matches")
    assert child.returncode == 1, child.stdout + child.stderr
    assert last_line(child.stderr) == "nmax-ratchet: pytest listed no test at all"


def test_the_ratchet_must_fail_naming_pytest_s_last_lines_when_the_listing_fails(
    tmp_path: Path,
) -> None:
    root = project(tmp_path, "2\n", test_a=ASSUMES, test_b="def broken(:\n")
    child = ratchet(root)
    assert child.returncode == 1, child.stdout + child.stderr
    assert "nmax-ratchet: pytest --collect-only exited 2; its last lines:\n" in child.stderr
    assert "1 error" in last_line(child.stderr)


def test_the_ratchet_must_fail_on_pytest_s_unknown_option_refusal_when_nmax_is_disabled(
    tmp_path: Path,
) -> None:
    root = project(tmp_path, "0\n", test_a=PLAIN)
    child = ratchet(root, "-p", "no:nmax")
    assert child.returncode == 1, child.stdout + child.stderr
    assert "nmax-ratchet: pytest --collect-only exited 4; its last lines:\n" in child.stderr
    assert "unrecognized arguments: --nmax-list=" in child.stderr


ADDS_OPTION = """\
def pytest_addoption(parser):
    parser.addoption("--nmax-list")
"""


def test_the_ratchet_must_fail_when_pytest_writes_no_listing(tmp_path: Path) -> None:
    root = project(tmp_path, "0\n", test_a=PLAIN)
    write(root, {"conftest.py": ADDS_OPTION})
    child = ratchet(root, "-p", "no:nmax")
    assert child.returncode == 1, child.stdout + child.stderr
    assert last_line(child.stderr).startswith("nmax-ratchet: pytest wrote no listing to ")
    assert last_line(child.stderr).endswith(": is nmax's plugin loaded?")


def test_the_ratchet_must_fail_without_a_pyproject_toml_and_no_file_given(tmp_path: Path) -> None:
    write(tmp_path, {"tests/test_a.py": PLAIN})
    child = ratchet(tmp_path)
    assert child.returncode == 1, child.stdout + child.stderr
    assert last_line(child.stderr) == f"nmax-ratchet: no pyproject.toml in {tmp_path} or above"


def test_the_ratchet_must_refuse_a_file_option_without_a_path(tmp_path: Path) -> None:
    root = project(tmp_path, "0\n", test_a=PLAIN)
    child = ratchet(root, "--file")
    assert child.returncode == 1, child.stdout + child.stderr
    assert child.stderr == "nmax-ratchet: --file needs a path\n"


KILLS_ITS_LISTING = """\
import os
import signal


def pytest_collection_finish(session):
    os.kill(os.getpid(), signal.SIGKILL)
"""


def test_the_ratchet_must_name_the_signal_when_pytest_is_killed(tmp_path: Path) -> None:
    root = project(tmp_path, "0\n", test_a=PLAIN)
    write(root, {"conftest.py": KILLS_ITS_LISTING})
    child = ratchet(root)
    assert child.returncode == 1, child.stdout + child.stderr
    assert "nmax-ratchet: pytest --collect-only exited on SIGKILL; its last lines:" in child.stderr


def test_the_ratchet_must_list_the_whole_project_from_a_subdirectory(tmp_path: Path) -> None:
    # N2: the count file is the project's, so the listing is too: pytest runs at the project's
    # root, not in the directory the ratchet was started from.
    root = project(tmp_path, "3\n", test_a=ASSUMES)
    write(root, {"tests/b/test_b.py": ONE_MORE})
    child = ratchet(root / "tests" / "b")
    assert child.returncode == 0, child.stdout + child.stderr
    assert child.stdout == "nmax-ratchet: ok (3 assumptions)\n"
