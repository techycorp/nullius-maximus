"""nmax refuses at import on a Python above 3.14 (writer's call 3), in a child Python, before
its extension loads."""

import subprocess
import sys

import pytest

pytestmark = pytest.mark.child

REFUSAL = "nmax supports Python 3.10 to 3.14 (pyo3 0.28.2); this is 3.15.2"

# Prints the refusal and whether the extension was loaded, then exits 1; exits 0 on import.
CHILD = """
import sys
sys.version_info = {version!r}
try:
    import nmax
except ImportError as refused:
    print(refused)
    print("nmax._core" in sys.modules)
    raise SystemExit(1)
"""


def import_nmax_as(version: tuple[int, int, int]) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, "-c", CHILD.format(version=(*version, "final", 0))],
        capture_output=True,
        text=True,
        timeout=60,
        check=False,
    )


def test_import_must_refuse_python_3_15_before_loading_the_extension_and_accept_3_14() -> None:
    accepted = import_nmax_as((3, 14, 8))
    assert accepted.returncode == 0, accepted.stdout + accepted.stderr
    refused = import_nmax_as((3, 15, 2))
    assert refused.returncode == 1, refused.stdout + refused.stderr
    assert refused.stdout.splitlines() == [REFUSAL, "False"]
