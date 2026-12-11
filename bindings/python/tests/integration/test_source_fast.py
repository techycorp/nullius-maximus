"""A source claim's `nmax_fast` (PY10; the counterpart of
bindings/node/ts/tests/integration/source-fast.test.ts), through child pytests on fixture projects:
it refuses a source into the own repo of the git repository holding the declaring module, with no
network. git runs as nmax runs it, its global and system config replaced (as the Rust suite's
tempgit does), so the user's `insteadOf` rules can't change the answer."""

import json
import os
import subprocess
import sys
import tempfile
from collections.abc import Mapping
from pathlib import Path
from typing import cast

import pytest

pytestmark = pytest.mark.child

SHA = "d64421a1fcd56d17b6a6347935246fbd22052b74"

GIT = {
    "GIT_CONFIG_GLOBAL": "/dev/null",
    "GIT_CONFIG_NOSYSTEM": "1",
    "GIT_CEILING_DIRECTORIES": os.path.realpath(tempfile.gettempdir()),
}


def git(root: Path, *args: str) -> None:
    """Isolated git in `root`, which must succeed."""
    _ = subprocess.run(
        ["git", *args],
        cwd=root,
        env=os.environ | GIT,
        capture_output=True,
        text=True,
        timeout=60,
        check=True,
    )


def write(root: Path, files: Mapping[str, str]) -> None:
    for name, text in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        _ = path.write_text(text)


def pytest_child(root: Path, *args: str) -> subprocess.CompletedProcess[str]:
    """pytest in `root` with nmax's plugin, without the gate's pytest environment or
    `NMAX_REAL`, git isolated."""
    clean = {
        k: v for k, v in os.environ.items() if not k.startswith("PYTEST_") and k != "NMAX_REAL"
    }
    return subprocess.run(
        [sys.executable, "-m", "pytest", "-p", "nmax", "-p", "no:cacheprovider", *args],
        cwd=root,
        env=clean | GIT | {"PYTEST_DISABLE_PLUGIN_AUTOLOAD": "1"},
        capture_output=True,
        text=True,
        timeout=60,
    )


# Each call report's node ID, outcome and failure text, one JSON object a line.
REPORTS = """\
import json


def pytest_runtest_logreport(report):
    if report.when == "call":
        with open("reports.jsonl", "a") as f:
            f.write(json.dumps({"nodeid": report.nodeid, "outcome": report.outcome,
                                "text": report.longreprtext}) + "\\n")
"""


def reports(root: Path) -> dict[str, dict[str, str]]:
    path = root / "reports.jsonl"
    assert path.exists()
    found = [cast(dict[str, str], json.loads(line)) for line in path.read_text().splitlines()]
    return {r["nodeid"]: r for r in found}


def sources(*names: tuple[str, str]) -> str:
    """A module declaring a source claim per (name, repo), each quoting a file in that repo."""
    claims = "".join(
        f"""

{name} = nmax.source(
    "{name}",
    about="github:{repo}",
    statement="the file says so",
    scope="a fixture",
    version=nmax.exact("{SHA}"),
    sources=[{{"url": "https://github.com/{repo}/blob/{SHA}/x.rs", "quote": "the words"}}],
)
"""
        for name, repo in names
    )
    return "import nmax\n" + claims


# The core's header, as TS's and Ruby's: an exact version reads `exact("<sha>")`.
HEADER = f'the file says so\n  scope: a fixture\n  version: exact("{SHA}")'


def test_nmax_fast_must_refuse_a_source_into_the_own_repo_and_pass_one_elsewhere(
    tmp_path: Path,
) -> None:
    write(
        tmp_path,
        {
            "conftest.py": REPORTS,
            "tests/test_sources.py": sources(("into_own", "o/r"), ("elsewhere", "o/r2")),
        },
    )
    git(tmp_path, "init", "-q")
    git(tmp_path, "remote", "add", "origin", "git@github.com:o/r.git")
    child = pytest_child(tmp_path)
    found = reports(tmp_path)
    assert sorted(found) == [
        "tests/test_sources.py::elsewhere::nmax_fast",
        "tests/test_sources.py::into_own::nmax_fast",
    ], child.stdout + child.stderr
    assert found["tests/test_sources.py::elsewhere::nmax_fast"]["outcome"] == "passed"
    own = found["tests/test_sources.py::into_own::nmax_fast"]
    assert own["outcome"] == "failed"
    assert own["text"] == (
        f"{HEADER}\nthe claim's sources break a rule:\n  source 1 points into this claim's own "
        "repo (github.com/o/r): evidence we wrote ourselves is circular; write a test, or "
        "declare an assumption"
    )


def test_nmax_fast_must_refuse_nothing_where_the_declaring_module_is_in_no_repository(
    tmp_path: Path,
) -> None:
    write(
        tmp_path,
        {
            "conftest.py": REPORTS,
            "tests/test_sources.py": sources(("into_own", "o/r"), ("elsewhere", "o/r2")),
        },
    )
    child = pytest_child(tmp_path)
    found = reports(tmp_path)
    assert len(found) == 2, child.stdout + child.stderr
    assert [r["outcome"] for r in found.values()] == ["passed", "passed"]


def test_nmax_fast_must_ask_git_in_the_declaring_modules_directory_not_pytests(
    tmp_path: Path,
) -> None:
    """The declaring module sits in sub/, its own repository (origin o/sub), inside the
    project's repository (origin o/root), where pytest runs."""
    write(
        tmp_path,
        {
            "conftest.py": REPORTS,
            "sub/tests/test_s.py": sources(("into_sub", "o/sub"), ("into_root", "o/root")),
        },
    )
    git(tmp_path, "init", "-q")
    git(tmp_path, "remote", "add", "origin", "git@github.com:o/root.git")
    git(tmp_path / "sub", "init", "-q")
    git(tmp_path / "sub", "remote", "add", "origin", "git@github.com:o/sub.git")
    child = pytest_child(tmp_path, "sub/tests")
    found = reports(tmp_path)
    assert len(found) == 2, child.stdout + child.stderr
    assert found["sub/tests/test_s.py::into_root::nmax_fast"]["outcome"] == "passed"
    sub = found["sub/tests/test_s.py::into_sub::nmax_fast"]
    assert sub["outcome"] == "failed"
    assert "source 1 points into this claim's own repo (github.com/o/sub)" in sub["text"]
