"""The bins on SIGINT or SIGTERM (the counterpart of
bindings/node/ts/tests/integration/bin-signals.test.ts): each passes the signal to the pytest it is
running, waits for it to end, removes its temp directory, says so, and exits 128 + the signal's
number. Through the installed scripts on fixture projects whose pytest blocks: the ratchet's while
collecting (a test module's top level), the guard's in its real run (a claim's `real`), each after
writing its pid, so the test signals the bin only once its pytest is running, and can then check
that pytest is gone."""

import os
import signal
import subprocess
import sys
import time
from collections.abc import Mapping
from pathlib import Path

import pytest

pytestmark = pytest.mark.child

BINS = Path(sys.executable).parent

# Waits for the child's pid file: the time it may take pytest to start, not a time the test
# relies on (it moves on as soon as the file is there).
STARTUP_LIMIT_S = 30
# How long a signalled bin may take to stop: a hang, not a time the test relies on.
STOP_LIMIT_S = 60


def write(root: Path, files: Mapping[str, str]) -> None:
    for name, text in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        _ = path.write_text(text)


BLOCKS_AT_IMPORT = """\
import os
import time
from pathlib import Path

Path("child.pid").write_text(str(os.getpid()))
time.sleep(60)
"""

# Writes more than a pipe holds on the signal before it exits: a bin that only waits for it,
# not reading its captured output, would hang. `-s` keeps pytest's capture off that output.
LOUD_ON_SIGNALS = """\
import os
import signal
import time
from pathlib import Path


def loud(sig, frame):
    os.write(1, b"x" * 1_000_000)
    os._exit(128 + sig)


for s in (signal.SIGINT, signal.SIGTERM):
    signal.signal(s, loud)
Path("child.pid").write_text(str(os.getpid()))
time.sleep(60)
"""

BLOCKS_IN_REAL = """\
import os
import time
from pathlib import Path

import nmax


def blocking_real():
    Path("child.pid").write_text(str(os.getpid()))
    time.sleep(60)
    return 200


SVC = nmax.subject(about="toy:svc", real=blocking_real, unreachable=lambda: 503)


@nmax.stand_in(SVC)
def broken():
    return 500


@nmax.claim(SVC, statement="the status is 200", scope="a toy", version="any", control=None,
            fails_if=[broken])
def status_ok(status, t):
    with t.asserting():
        assert status == 200
"""

CASES = [
    pytest.param(bin_, sig, files, args, id=f"{name}-{sig.name}")
    for name, bin_, files, args in [
        ("nmax-ratchet", "nmax-ratchet", {"tests/test_a.py": BLOCKS_AT_IMPORT}, ()),
        ("nmax-real-guard", "nmax-real-guard", {"tests/test_a.py": BLOCKS_IN_REAL}, ()),
        ("a-full-pipe", "nmax-ratchet", {"tests/test_a.py": LOUD_ON_SIGNALS}, ("-s",)),
    ]
    for sig in (signal.SIGINT, signal.SIGTERM)
]


def wait_for(path: Path, bin_: subprocess.Popen[str]) -> int:
    """The pid in `path`, once the bin's pytest has written it."""
    deadline = time.monotonic() + STARTUP_LIMIT_S
    while not path.exists() or not path.read_text():
        assert bin_.poll() is None, bin_.returncode
        assert time.monotonic() < deadline, f"{path} not written in {STARTUP_LIMIT_S} s"
        time.sleep(0.05)
    return int(path.read_text())


def ours(temp: Path) -> list[str]:
    """The bins' temp dirs in `temp` (other plugins, inline-snapshot's, make their own)."""
    return [p.name for p in temp.iterdir() if p.name.startswith("nmax-")]


def gone(pid: int) -> bool:
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return True
    return False


@pytest.mark.parametrize(("bin_", "sig", "files", "args"), CASES)
def test_a_bin_must_stop_its_pytest_remove_its_temp_dir_and_exit_128_plus_n(
    tmp_path: Path,
    bin_: str,
    sig: signal.Signals,
    files: dict[str, str],
    args: tuple[str, ...],
) -> None:
    root, temp = tmp_path / "project", tmp_path / "tmp"
    write(root, {"pyproject.toml": "[tool.pytest.ini_options]\n", "nmax-assumptions": "0\n"})
    write(root, files)
    temp.mkdir()
    clean = {
        k: v for k, v in os.environ.items() if not k.startswith("PYTEST_") and k != "NMAX_REAL"
    }
    # A file, not a pipe: a pytest the bin leaves running would hold a pipe open past the bin.
    err_path = tmp_path / "stderr"
    with err_path.open("w") as err_file:
        started = subprocess.Popen(
            [str(BINS / bin_), "-p", "no:randomly", "-p", "no:cacheprovider", *args],
            cwd=root,
            env=clean | {"TMPDIR": str(temp)},
            stdout=subprocess.DEVNULL,
            stderr=err_file,
            text=True,
        )
    child = None
    try:
        child = wait_for(root / "child.pid", started)
        # Control: the bin's temp dir exists while its pytest runs.
        assert len(ours(temp)) == 1, list(temp.iterdir())
        started.send_signal(sig)
        try:
            _ = started.wait(timeout=STOP_LIMIT_S)
        except subprocess.TimeoutExpired:
            pass
        err = err_path.read_text()
        assert started.returncode is not None, f"the bin hung after {sig.name}: {err}"
        assert started.returncode == 128 + sig.value, err
        assert err.rstrip().split("\n")[-1] == f"{bin_}: stopped by {sig.name}"
        assert gone(child)
        assert ours(temp) == []
    finally:
        # A red run leaves either process behind; never the next test's problem.
        for pid in (started.pid, child):
            if pid is not None and not gone(pid):
                os.kill(pid, signal.SIGKILL)
        _ = started.wait()
