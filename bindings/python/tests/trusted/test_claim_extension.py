# Claim:    CPython 3.13.11, importing the package `nmax` from a directory holding its Python
#           files and the gate's build of bindings/python (the extension module `_core`, the
#           file the suite's own `nmax._core` loads, under its own name), loads `nmax._core`
#           from that file as a module whose public names are exactly the binding's
#           twenty-four `#[pyfunction]`s (`source_real_local` among them, the `local-network`
#           build's), each a builtin function, and `BindingError`, a class.
# Scope:    pyo3 0.28.2, maturin 1.16.0's `develop --release` build with `local-network`;
#           darwin-arm64 (macOS 15), where the file is `_core.cpython-313-darwin.so`, and
#           linux-x64 and linux-arm64 (ubuntu-24.04, glibc 2.39), where maturin built
#           cp313-cp313-linux_x86_64 and cp313-cp313-linux_aarch64 wheels and the file is
#           named by the interpreter's EXT_SUFFIX (by CPython's convention
#           `.cpython-313-<arch>-linux-gnu.so`;
#           the Linux file names weren't recorded); reds seen on each (Linux in CI run
#           48912661476, 2026-12-12). The import runs in a child Python (`-c`), the package
#           copied to a temp dir put first on `sys.path`, so the copy is the one loaded
#           (asserted).
# Relied on by: every call into the core from the Python package goes through `nmax._core`;
#           src/nmax/_core.pyi types exactly these names (tests/integration/test_build.py checks
#           the stub against the module).
# Fails if: the file isn't a loadable extension module: CPython's import raises ImportError
#           and the load assertion shows its message; or a name is missing or extra (a
#           `#[pyfunction]` not exported, a feature-gated one exported), and the exports
#           assertion shows the list.
# Control:  a positive claim. Seen red (2026-12-09): the same test with the copy's `_core` file
#           replaced by a non-extension dylib (pyo3-macros' proc-macro `.dylib`) failed on the
#           load assertion with CPython's "dynamic module does not define module export
#           function (PyInit__core)"; and with `table_of_runs` left out of the module, on the
#           exports assertion. On Linux, in CI run 48912661476, the same two: pyo3-macros'
#           proc-macro `.so` as the copy's `_core` failed on the load assertion with "dynamic
#           module does not define module export function (PyInit__core)".

import json
import shutil
import subprocess
import sys
from pathlib import Path
from typing import cast

import pytest

from nmax import _core

pytestmark = pytest.mark.child

CORE = Path(_core.__file__)

# Imports `nmax` from argv[1] and prints where `_core` came from and its public names' types,
# or the import's error.
CHILD = """
import json, sys
sys.path.insert(0, sys.argv[1])
try:
    from nmax import _core
except ImportError as e:
    print(json.dumps({"error": str(e)}))
    raise SystemExit(0)
names = sorted(n for n in dir(_core) if not n.startswith("_"))
print(json.dumps({
    "file": _core.__file__,
    "exports": [[n, type(getattr(_core, n)).__name__] for n in names],
}))
"""

FUNCTIONS = [
    "announce",
    "assumption_report",
    "check_assumption",
    "check_claim",
    "check_perturbation",
    "check_source",
    "check_stand_in",
    "check_subject",
    "judge",
    "judge_real",
    "plan",
    "ratchet_count",
    "ratchet_judge",
    "real_skip",
    "red_text",
    "source_fast",
    "source_real",
    "source_real_local",
    "strict_refusal",
    "table_of_runs",
    "validate",
    "validate_model",
    "verdict_table",
    "version",
]


def package_copy(into: Path, core: Path) -> Path:
    """`into`/nmax: the package's Python files, and `core` as its extension; its path."""
    package = into / "nmax"
    _ = shutil.copytree(
        CORE.parent, package, ignore=shutil.ignore_patterns("_core*.so", "__pycache__")
    )
    return Path(shutil.copyfile(core, package / CORE.name))


def loaded(root: Path) -> dict[str, object]:
    child = subprocess.run(
        [sys.executable, "-c", CHILD, str(root)],
        capture_output=True,
        text=True,
        timeout=60,
        check=True,
    )
    return cast(dict[str, object], json.loads(child.stdout))


def test_the_extension_must_load_through_nmax_exporting_exactly_the_bindings_names(
    tmp_path: Path,
) -> None:
    extension = package_copy(tmp_path, CORE)
    got = loaded(tmp_path)
    assert got.get("error", "loaded") == "loaded"
    assert got["file"] == str(extension)
    assert got["exports"] == sorted(
        [["BindingError", "type"], *([f, "builtin_function_or_method"] for f in FUNCTIONS)]
    )
