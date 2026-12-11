"""The bins' I/O (the plan's "Ratchet and real-tier guard"; TS's `vitest-cli.ts`): finding the
consumer's project, running pytest in this interpreter, temp files and the count file. The logic
is in `_listing`."""

from __future__ import annotations

import signal
import subprocess
import sys
import tempfile
from collections.abc import Callable, Generator, Sequence
from contextlib import contextmanager
from dataclasses import dataclass
from pathlib import Path
from types import FrameType

import pytest

from nmax import _config
from nmax._listing import Refused, exited, read_listing, tail


@dataclass(frozen=True)
class Exit:
    code: int
    output: str
    """stdout and stderr together, when captured."""


def project_root(cwd: Path) -> Path | Refused:
    """The nearest directory from `cwd` up holding a pyproject.toml: the consumer's project."""
    for d in (cwd, *cwd.parents):
        if (d / "pyproject.toml").is_file():
            return d
    return Refused(f"no pyproject.toml in {cwd} or above")


STOP_SIGNALS = (signal.SIGINT, signal.SIGTERM)


class Stopped(Exception):
    """A bin stopped by SIGINT or SIGTERM: raised from the signal's handler, so the pytest it
    runs is passed the signal and waited for, and its temp dir removed, as the stack unwinds."""

    def __init__(self, sig: signal.Signals) -> None:
        super().__init__(sig.name)
        self.sig: signal.Signals = sig


def _stop(signum: int, frame: FrameType | None) -> None:
    _ = frame
    # A second signal gets Python's default: the bin ends at once, as TS's bins do.
    for s in STOP_SIGNALS:
        _ = signal.signal(s, signal.SIG_DFL)
    raise Stopped(signal.Signals(signum))


def stoppable(bin_: str, run: Callable[[], int]) -> int:
    """`run`'s exit code, under the bins' SIGINT and SIGTERM handler (TS's `cleanUpOnSignals`):
    stopped, the bin says so and exits 128 + the signal's number, as a shell reports a process
    the signal ended."""
    for s in STOP_SIGNALS:
        _ = signal.signal(s, _stop)
    try:
        return run()
    except Stopped as stopped:
        _ = sys.stderr.write(f"{bin_}: stopped by {stopped.sig.name}\n")
        return 128 + stopped.sig.value


def run_pytest(args: Sequence[str], cwd: Path, *, capture: bool, **env: str) -> Exit:
    """`python -m pytest <args>` under this interpreter (the consumer's, where nmax is installed)
    in `cwd`, its environment ours plus `env`: captured, or shown as it comes. Stopped, the bin
    passes the signal on to pytest and waits for it before going on stopping."""
    child = subprocess.Popen(
        [sys.executable, "-m", "pytest", *args],
        cwd=cwd,
        env=_config.child_environment(**env),
        stdout=subprocess.PIPE if capture else None,
        stderr=subprocess.STDOUT if capture else None,
        text=True,
    )
    try:
        output, _ = child.communicate()
    except Stopped as stopped:
        child.send_signal(stopped.sig)
        # Read on as it ends: a pytest writing more than a pipe holds would block on a bare wait.
        _ = child.communicate()
        raise
    return Exit(child.returncode, output or "")


@contextmanager
def temp_file(name: str) -> Generator[Path]:
    """A path named `name` in a fresh temp directory, removed after."""
    with tempfile.TemporaryDirectory(prefix="nmax-") as d:
        yield Path(d) / name


def read_if_there(path: Path) -> str | Refused | None:
    """The text at `path`; `None` when there is no file there."""
    try:
        return path.read_text(encoding="utf-8")
    except FileNotFoundError:
        return None
    except OSError as e:
        return Refused(f"{path}: {e}")


def list_tests(args: Sequence[str], cwd: Path, **env: str) -> list[str] | Refused:
    """The node IDs `pytest --collect-only <args>` collects in `cwd`, from nmax's `--nmax-list`
    (its option last, so a positional can't take its place); pytest-randomly off, as the
    listing's order doesn't matter."""
    with temp_file("list.json") as out:
        listed = ["--collect-only", "-q", "-p", "no:randomly", *args, f"--nmax-list={out}"]
        run = run_pytest(listed, cwd, capture=True, **env)
        # No test collected is a listing too, an empty one, which the core or the guard refuses
        # in its own words.
        if run.code not in (pytest.ExitCode.OK, pytest.ExitCode.NO_TESTS_COLLECTED):
            return Refused(
                f"pytest --collect-only {exited(run.code)}; its last lines:\n"
                + tail(run.output, 20)
            )
        text = read_if_there(out)
        if text is None:
            return Refused(f"pytest wrote no listing to {out}: is nmax's plugin loaded?")
        return text if isinstance(text, Refused) else read_listing(text)
