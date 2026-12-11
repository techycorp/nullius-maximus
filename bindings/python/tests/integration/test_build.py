"""The gate's build of nmax (the archive's python-wrapper plan, "Gate", step 5)."""

import ast
import os
import re
import subprocess
import sys
import sysconfig
from pathlib import Path
from typing import cast

import pytest

import nmax
from nmax import _core

pytestmark = pytest.mark.child

CRATE = Path(__file__).resolve().parents[2]


def public(names: set[str]) -> set[str]:
    return {name for name in names if not name.startswith("_")}


def declared_in_stub(stub: str) -> set[str]:
    tree = ast.parse(stub)
    defined = {node.name for node in tree.body if isinstance(node, (ast.FunctionDef, ast.ClassDef))}
    assigned = {
        target.id
        for node in tree.body
        if isinstance(node, (ast.Assign, ast.AnnAssign))
        for target in (node.targets if isinstance(node, ast.Assign) else [node.target])
        if isinstance(target, ast.Name)
    }
    return defined | assigned


def git_head() -> str:
    env = {name: value for name, value in os.environ.items() if not name.startswith("GIT_")}
    result = subprocess.run(
        ["git", "rev-parse", "HEAD"],
        cwd=CRATE,
        env=env,
        capture_output=True,
        text=True,
        timeout=30,
        check=True,
    )
    return result.stdout.strip()


def test_the_suite_must_run_on_the_pinned_interpreter_from_the_crates_venv() -> None:
    running = tuple(sys.version_info[:3])
    assert running == (3, 13, 11), f"expected (3, 13, 11), got {running}"
    assert Path(sys.executable).is_relative_to(CRATE / ".venv"), sys.executable
    suffix = cast(object, sysconfig.get_config_var("EXT_SUFFIX"))
    assert (
        isinstance(suffix, str) and suffix.startswith(".cpython-313") and suffix.endswith(".so")
    ), suffix
    assert Path(_core.__file__).name.endswith(suffix), (_core.__file__, suffix)


def test_core_must_carry_the_commit_it_was_built_from() -> None:
    head = git_head()
    assert re.fullmatch(r"[0-9a-f]{40}", head), head
    assert _core.version()["commit"] == head


def test_the_gate_build_must_have_the_local_network_feature() -> None:
    assert "local-network" in _core.version()["features"]


def test_nmax_version_must_be_the_crates() -> None:
    manifest = (CRATE / "Cargo.toml").read_text()
    crate = re.search(r'^version = "([^"]+)"$', manifest, re.MULTILINE)
    assert crate is not None, "nmax-py's Cargo.toml has no version"
    assert nmax.__version__ == crate.group(1)


def test_the_stub_must_name_exactly_the_modules_exports() -> None:
    stub = (CRATE / "src" / "nmax" / "_core.pyi").read_text()
    exported = public(set(dir(_core)))
    assert exported, "_core exports nothing"
    assert public(declared_in_stub(stub)) == exported
