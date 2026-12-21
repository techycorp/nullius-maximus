"""The gate's build of nmax (the archive's python-wrapper plan, "Gate", step 5), as the weekly
slow-python rebuilds it: a `child` module, so `just py-check` deselects it."""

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


def test_core_must_carry_the_commit_it_was_built_from() -> None:
    head = git_head()
    assert re.fullmatch(r"[0-9a-f]{40}", head), head
    assert _core.version()["commit"] == head


def test_the_gate_must_import_its_own_abi3_build_and_no_other() -> None:
    """A per-version extension from an older build (`_core.cpython-*.so`) would shadow it.

    Python tries that suffix before `.abi3.so`. Checkouts built before nmax-py went abi3 hold one;
    the fix is to remove it once.
    """
    built = sorted(path.name for path in (CRATE / "src" / "nmax").glob("_core*.so"))
    stale = [name for name in built if name != "_core.abi3.so"]
    assert not stale, f"remove {stale} from bindings/python/src/nmax: they shadow _core.abi3.so"
    assert built == ["_core.abi3.so"], built
    assert Path(_core.__file__) == CRATE / "src" / "nmax" / "_core.abi3.so"


def test_the_gate_build_must_have_the_local_network_feature() -> None:
    assert "local-network" in _core.version()["features"]


def first_version(manifest: Path) -> str | None:
    found = re.search(r'^version = "([^"]+)"$', manifest.read_text(), re.MULTILINE)
    return found.group(1) if found else None


def crate_version() -> str:
    """nmax-py's version: its own, or else the workspace's (the root Cargo.toml's first
    `version = ` line is [workspace.package]'s)."""
    version = first_version(CRATE / "Cargo.toml") or first_version(CRATE.parents[1] / "Cargo.toml")
    assert version is not None, "neither nmax-py's nor the root Cargo.toml has a version"
    return version


def test_nmax_version_must_be_the_crates() -> None:
    assert nmax.__version__ == crate_version()


def test_the_stub_must_name_exactly_the_modules_exports() -> None:
    stub = (CRATE / "src" / "nmax" / "_core.pyi").read_text()
    exported = public(set(dir(_core)))
    assert exported, "_core exports nothing"
    assert public(declared_in_stub(stub)) == exported
