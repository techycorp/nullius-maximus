"""`scripts/py-smoke.py`'s `run` (PY12): a child past its time limit is ended with everything it
started, so nothing (cargo, rustc, ssh under `uv add`) outlives the temp dir the smoke deletes."""

import importlib.util
import os
import signal
import subprocess
import sys
import time
from collections.abc import Callable, Mapping, Sequence
from concurrent.futures import Future, ThreadPoolExecutor
from concurrent.futures import TimeoutError as FutureTimeout
from pathlib import Path
from typing import Protocol, cast

import pytest

pytestmark = pytest.mark.child

SCRIPT = Path(__file__).resolve().parents[2] / "scripts" / "py-smoke.py"
# Polls of `kill -0` (50 ms apart) before the grandchild counts as alive: the group has been
# signalled by then, so it ends at once or not at all.
POLLS = 200
# Each child starts its grandchild this many seconds late, past `run`'s 2 s limit, as a loaded
# machine (load average 16 in a gate) can delay an interpreter's start: the tests must not depend
# on the child starting within the limit.
SLOW_START = 3
# Polls (50 ms apart) for the child's pid file before its time limit expires anyway: a bound,
# so a child that never writes it fails on the pid file's assertion instead of hanging.
START_POLLS = 1200


class Outcome(Protocol):
    @property
    def code(self) -> int: ...
    @property
    def out(self) -> str: ...


class Smoke(Protocol):
    def run(
        self,
        args: Sequence[str],
        cwd: Path,
        env: Mapping[str, str],
        limit: int,
        grace: int,
        wait: Callable[[subprocess.Popen[str], int], tuple[str, str]],
        /,
    ) -> Outcome: ...


def load() -> Smoke:
    spec = importlib.util.spec_from_file_location("py_smoke_run", SCRIPT)
    assert spec is not None
    assert spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules["py_smoke_run"] = module
    spec.loader.exec_module(module)
    return cast(Smoke, cast(object, module))


def expires_once_started(
    pid_file: Path,
) -> Callable[[subprocess.Popen[str], int], tuple[str, str]]:
    """A `wait` for `run` whose time limit expires once the child has written its grandchild's
    pid, however long its start took, so the test never races the child's start."""

    def wait(child: subprocess.Popen[str], limit: int) -> tuple[str, str]:
        for _ in range(START_POLLS):
            if pid_file.exists() and pid_file.read_text().strip():
                break
            time.sleep(0.05)
        raise subprocess.TimeoutExpired(child.args, limit)

    return wait


def ends(pid: int) -> bool:
    """Whether `pid` ends within POLLS polls, waiting on its state, not a fixed time."""
    wait = f"for i in $(seq {POLLS}); do kill -0 {pid} 2>/dev/null || exit 0; sleep 0.05; done"
    done = subprocess.run(["/bin/sh", "-c", f"{wait}; exit 1"], timeout=60, check=False)
    return done.returncode == 0


def test_run_must_end_a_timed_out_childs_grandchildren(tmp_path: Path) -> None:
    pid_file = tmp_path / "grandchild.pid"
    # The child starts a grandchild that would outlive it, writes its pid, then waits on it. The
    # grandchild's output goes to /dev/null: holding the child's pipe, it would keep `run` reading
    # until it ended, and the test would pass, slowly, with no group ended.
    child = [
        "/bin/sh",
        "-c",
        f"sleep {SLOW_START}; sleep 300 >/dev/null 2>&1 & echo $! > {pid_file}; wait",
    ]
    ran = load().run(child, tmp_path, dict(os.environ), 2, 1, expires_once_started(pid_file))
    assert ran.code != 0, ran.out
    assert "stopped after 2 s" in ran.out
    assert pid_file.exists(), "the child never started its grandchild"
    grandchild = int(pid_file.read_text())
    gone = ends(grandchild)
    if not gone:
        os.kill(grandchild, 9)
    assert gone, f"the grandchild {grandchild} outlived its timed-out parent"


# A child that starts a grandchild in a session of its own (out of the child's group, as sccache's
# server or ssh's ControlPersist master), holding the child's stdout, then sleeps.
ESCAPES = f"""\
import pathlib, subprocess, sys, time
time.sleep({SLOW_START})
escaped = subprocess.Popen(["sleep", "300"], start_new_session=True)
pathlib.Path(sys.argv[1]).write_text(str(escaped.pid))
time.sleep(300)
"""
RETURNS_WITHIN = 60


def test_run_must_return_when_a_descendant_outside_the_group_holds_the_pipe(
    tmp_path: Path,
) -> None:
    pid_file = tmp_path / "escaped.pid"
    child = [sys.executable, "-c", ESCAPES, str(pid_file)]
    pool = ThreadPoolExecutor(max_workers=1)
    expiry = expires_once_started(pid_file)
    called: Future[Outcome] = pool.submit(
        load().run, child, tmp_path, dict(os.environ), 2, 1, expiry
    )
    pool.shutdown(wait=False)
    try:
        ran = called.result(timeout=RETURNS_WITHIN)
    # concurrent.futures' own name: on 3.10 it isn't the builtin TimeoutError.
    except FutureTimeout:
        ran = None
    finally:
        # Ends the escaped grandchild either way, so a `run` still reading returns.
        assert pid_file.exists(), "the child never started its grandchild"
        os.kill(int(pid_file.read_text()), signal.SIGKILL)
    assert ran is not None, f"run didn't return within {RETURNS_WITHIN} s of its 2 s limit"
    assert "stopped after 2 s" in ran.out
    _ = called.result(timeout=RETURNS_WITHIN)
