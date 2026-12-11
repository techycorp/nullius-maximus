"""Child pytests for the trusted claims about pytest, run outside the gate's pytest environment."""

import os
import subprocess
import sys
from pathlib import Path


def clean_env(**env: str) -> dict[str, str]:
    """This process's environment without the gate's `PYTEST_*` variables, plus `env`."""
    return {k: v for k, v in os.environ.items() if not k.startswith("PYTEST_")} | env


def pytest_child(root: Path, *args: str, **env: str) -> subprocess.CompletedProcess[str]:
    """`python -m pytest` in `root`, as a consumer runs it."""
    return subprocess.run(
        [sys.executable, "-m", "pytest", "-p", "no:cacheprovider", *args],
        cwd=root,
        env=clean_env(**env),
        capture_output=True,
        text=True,
        timeout=60,
    )


def write(root: Path, files: dict[str, str]) -> None:
    for name, text in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        _ = path.write_text(text)
