"""Child processes for the suite's `child` modules, run outside the gate's environment: one
environment scrub, a child pytest, and the fixture projects' files."""

import os
import subprocess
import sys
from collections.abc import Mapping, Sequence
from pathlib import Path

# Never inherited by a child: `NMAX_REAL` picks the tier, a CI runner's `CI` and `BUILD_NUMBER`
# turn on pytest's CI mode (the short summary's messages printed whole), and `PY_COLORS`,
# `FORCE_COLOR` and `NO_COLOR` decide whether pytest colours its output. A test that needs one
# passes it.
DROPPED = frozenset({"NMAX_REAL", "CI", "BUILD_NUMBER", "PY_COLORS", "FORCE_COLOR", "NO_COLOR"})


def clean_env(**env: str) -> dict[str, str]:
    """This process's environment without the gate's `PYTEST_*` variables or `DROPPED`, plus
    `env`."""
    return {
        k: v for k, v in os.environ.items() if not k.startswith("PYTEST_") and k not in DROPPED
    } | env


def run_child(argv: Sequence[str], cwd: Path, **env: str) -> subprocess.CompletedProcess[str]:
    """`argv` in `cwd` under `clean_env(**env)`, its output captured as text, within 60 s."""
    return subprocess.run(
        argv, cwd=cwd, env=clean_env(**env), capture_output=True, text=True, timeout=60
    )


def pytest_child(root: Path, *args: str, **env: str) -> subprocess.CompletedProcess[str]:
    """`python -m pytest` in `root`, as a consumer runs it."""
    return run_child([sys.executable, "-m", "pytest", "-p", "no:cacheprovider", *args], root, **env)


def write(root: Path, files: Mapping[str, str]) -> None:
    for name, text in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        _ = path.write_text(text)
