"""Registration (the plan's "Registration: pytest's collection"), through child pytests on
fixture projects written to a temp dir, in each of pytest's import modes: a claim and an
assumption imported into another test module are collected once, in their own module; subjects
and stand-ins may be declared anywhere; declarations that can't register are refused, each with
its message. The children load the plugin with `-p nmax`, autoload off, except where autoload
is the case."""

import os
import subprocess
import sys
from collections.abc import Mapping
from pathlib import Path

import pytest

pytestmark = pytest.mark.child

MODES = [pytest.param(m, id=m) for m in ("prepend", "append", "importlib")]

GEO = """\
import nmax

GEO = nmax.subject(about="toy:geocoder", real=lambda: "OK", unreachable=lambda: "down")


@nmax.stand_in(GEO)
def faithful_geo() -> str:
    return "OK"


@nmax.stand_in(GEO)
def always_zero() -> str:
    return "ZERO_RESULTS"
"""

CONFTEST = """\
import nmax

CLOCK = nmax.subject(about="toy:clock", real=lambda: 0, unreachable=lambda: -1)


@nmax.stand_in(CLOCK)
def frozen_clock() -> int:
    return 0
"""

TEST_A = """\
import nmax
from tests.fakes.geo import GEO, always_zero, faithful_geo

a_stateless = nmax.assumption(
    "a_stateless", about="toy:geocoder", statement="answers don't change", context="a fixture"
)


@nmax.claim(
    GEO,
    statement="a known address returns OK",
    scope="a fixture",
    version="any",
    control=None,
    faithful=[faithful_geo],
    fails_if=[always_zero],
    depends_on=[a_stateless],
)
def a_claim(g, t):
    pass
"""

TEST_B = """\
import nmax
from tests.conftest import CLOCK, frozen_clock
from tests.fakes.geo import GEO, always_zero
from tests.test_a import a_claim, a_stateless

alias = a_claim


@nmax.claim(
    GEO,
    statement="a known address returns OK, again",
    scope="a fixture",
    version="any",
    control=a_claim,
    fails_if=[always_zero],
    depends_on=[a_stateless],
)
def b_claim(g, t):
    pass


@nmax.claim(CLOCK, statement="it is 0", scope="a fixture", version="any", control=None,
            fails_if=[frozen_clock])
def b_clock(c, t):
    pass
"""

BASE = {
    "tests/__init__.py": "",
    "tests/fakes/__init__.py": "",
    "tests/fakes/geo.py": GEO,
    "tests/conftest.py": CONFTEST,
}

ACCEPTED = BASE | {"tests/test_a.py": TEST_A, "tests/test_b.py": TEST_B}

ASSUMPTION = 'nmax.assumption("{name}", about="toy:geocoder", statement="s", context="a fixture")'


def write(root: Path, files: Mapping[str, str]) -> None:
    for name, text in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        _ = path.write_text(text)


def pytest_child(
    root: Path,
    *args: str,
    mode: str = "prepend",
    plugin: str = "-p nmax",
    cache: bool = False,
    **env: str,
) -> subprocess.CompletedProcess[str]:
    """pytest in `root`, without the gate's pytest environment; `plugin` is how nmax's plugin
    loads (`-p nmax` with autoload off, or `""` with autoload on); `cache` keeps pytest's cache
    provider (`--lf` and its kin), off otherwise."""
    clean = {k: v for k, v in os.environ.items() if not k.startswith("PYTEST_")}
    autoload = {"PYTEST_DISABLE_PLUGIN_AUTOLOAD": "1"} if plugin else {}
    no_cache = [] if cache else ["-p", "no:cacheprovider"]
    return subprocess.run(
        [
            sys.executable,
            "-m",
            "pytest",
            *no_cache,
            f"--import-mode={mode}",
            *plugin.split(),
            *args,
        ],
        cwd=root,
        env=clean | autoload | env,
        capture_output=True,
        text=True,
        timeout=60,
    )


def collected(child: subprocess.CompletedProcess[str]) -> list[str]:
    """The node IDs a `--collect-only -q` run listed."""
    return [line for line in child.stdout.splitlines() if "::" in line]


def line_of(text: str, marker: str) -> int:
    """The 1-based line of `marker` in `text`, found exactly once."""
    lines = [i for i, line in enumerate(text.splitlines(), 1) if marker in line]
    assert len(lines) == 1, (marker, lines)
    return lines[0]


@pytest.mark.parametrize("mode", MODES)
def test_a_claim_and_an_assumption_must_be_collected_once_in_their_own_module(
    tmp_path: Path, mode: str
) -> None:
    write(tmp_path, ACCEPTED)
    child = pytest_child(tmp_path, "--collect-only", "-q", mode=mode)
    assert child.returncode == 0, child.stdout + child.stderr
    assert collected(child) == [
        "tests/test_a.py::a_stateless::nmax_assumption",
        "tests/test_a.py::a_claim::nmax_fast",
        "tests/test_b.py::b_claim::nmax_fast",
        "tests/test_b.py::b_clock::nmax_fast",
    ]


@pytest.mark.parametrize("mode", MODES)
def test_a_module_whose_imported_claims_are_in_an_uncollected_module_must_be_accepted(
    tmp_path: Path, mode: str
) -> None:
    write(tmp_path, ACCEPTED)
    child = pytest_child(tmp_path, "--collect-only", "-q", "tests/test_b.py", mode=mode)
    assert child.returncode == 0, child.stdout + child.stderr
    assert collected(child) == [
        "tests/test_b.py::b_claim::nmax_fast",
        "tests/test_b.py::b_clock::nmax_fast",
    ]


def test_the_real_tier_must_add_nmax_real_items_to_claims(tmp_path: Path) -> None:
    write(tmp_path, ACCEPTED)
    child = pytest_child(tmp_path, "--collect-only", "-q", "tests/test_a.py", NMAX_REAL="1")
    assert child.returncode == 0, child.stdout + child.stderr
    assert collected(child) == [
        "tests/test_a.py::a_stateless::nmax_assumption",
        "tests/test_a.py::a_claim::nmax_fast",
        "tests/test_a.py::a_claim::nmax_real",
    ]


def test_the_generated_items_must_carry_the_nmax_marker(tmp_path: Path) -> None:
    write(tmp_path, ACCEPTED)
    child = pytest_child(tmp_path, "--collect-only", "-q", "-m", "nmax", "tests/test_a.py")
    assert child.returncode == 0, child.stdout + child.stderr
    assert len(collected(child)) == 2


# Refused at declaration: the module that declares it fails to import, a collection error.

MAKE_IN_B = f"""\
import nmax


def make():
    return {ASSUMPTION.format(name="made")}
"""

CLASS_BODY = """\
import nmax
from tests.fakes.geo import GEO, always_zero


class TestGeo:
    @nmax.claim(GEO, statement="s", scope="a fixture", version="any", control=None,
                fails_if=[always_zero])
    def in_class(self, g, t):
        pass
"""

NO_PLUGIN = """\
import nmax
from tests.fakes.geo import GEO, always_zero


@nmax.claim(GEO, statement="s", scope="a fixture", version="any", control=None,
            fails_if=[always_zero])
def unloaded(g, t):
    pass
"""


def refused(who: str, name: str, frame: str, path: Path, line: int) -> str:
    return (
        f"{who}: `{name}` is declared in `{frame}` at {path}:{line}, not in a module's top-level "
        "code: declare it at a test module's top level"
    )


@pytest.mark.parametrize("mode", MODES)
def test_a_declaration_in_a_function_another_module_exports_must_be_refused(
    tmp_path: Path, mode: str
) -> None:
    write(tmp_path, BASE | {"tests/test_b.py": MAKE_IN_B, "tests/test_a.py": TEST_A_MAKES})
    child = pytest_child(tmp_path, "--collect-only", "-q", "tests/test_a.py", mode=mode)
    message = refused(
        "nmax.assumption", "made", "make", tmp_path / "tests/test_b.py", line_of(MAKE_IN_B, "made")
    )
    assert child.returncode == 2, child.stdout + child.stderr
    assert message in child.stdout, child.stdout


TEST_A_MAKES = """\
from tests.test_b import make

made = make()
"""


@pytest.mark.parametrize("mode", MODES)
def test_a_declaration_in_a_class_body_must_be_refused(tmp_path: Path, mode: str) -> None:
    write(tmp_path, BASE | {"tests/test_a.py": CLASS_BODY})
    child = pytest_child(tmp_path, "--collect-only", "-q", mode=mode)
    message = refused(
        "nmax.claim",
        "in_class",
        "TestGeo",
        tmp_path / "tests/test_a.py",
        # A decorator's call is at its own line, not the `def`'s.
        line_of(CLASS_BODY, "@nmax.claim"),
    )
    assert child.returncode == 2, child.stdout + child.stderr
    assert message in child.stdout, child.stdout


IN_FIXTURE = f"""\
import nmax
import pytest


@pytest.fixture
def made():
    return {ASSUMPTION.format(name="in_fixture")}


def test_uses(made):
    pass
"""


@pytest.mark.parametrize("mode", MODES)
def test_a_declaration_in_a_fixture_must_be_refused(tmp_path: Path, mode: str) -> None:
    write(tmp_path, BASE | {"tests/test_a.py": IN_FIXTURE})
    child = pytest_child(tmp_path, "-q", mode=mode)
    message = refused(
        "nmax.assumption",
        "in_fixture",
        "made",
        tmp_path / "tests/test_a.py",
        line_of(IN_FIXTURE, "in_fixture"),
    )
    assert child.returncode == 1, child.stdout + child.stderr
    assert message in child.stdout, child.stdout
    assert "1 error" in child.stdout


@pytest.mark.parametrize("mode", MODES)
def test_a_declaration_without_the_plugin_must_be_refused(tmp_path: Path, mode: str) -> None:
    write(tmp_path, BASE | {"tests/test_a.py": NO_PLUGIN})
    child = pytest_child(tmp_path, "--collect-only", "-q", mode=mode, plugin="-p no:nmax")
    message = (
        "nmax.claim: `unloaded`: nmax's pytest plugin isn't loaded: plugin autoload is off or "
        "`-p no:nmax` is set; add `-p nmax`"
    )
    assert child.returncode == 2, child.stdout + child.stderr
    assert message in child.stdout, child.stdout


# Refused at collection's end: pytest exits with a usage error naming each.

IN_CONFTEST = (
    CONFTEST
    + """

@nmax.claim(CLOCK, statement="s", scope="a fixture", version="any", control=None,
            fails_if=[frozen_clock])
def in_conftest(c, t):
    pass
"""
)

HELPER = f"""\
import nmax

helped = {ASSUMPTION.format(name="helped")}
"""

USES_HELPER = """\
from tests.helper import helped
"""

LOOP = f"""\
import nmax

for _ in range(1):
    {ASSUMPTION.format(name="looped")}
"""

TWICE = """\
import nmax
from tests.fakes.geo import GEO, always_zero


@nmax.claim(GEO, statement="first", scope="a fixture", version="any", control=None,
            fails_if=[always_zero])
def twice(g, t):
    pass


@nmax.claim(GEO, statement="second", scope="a fixture", version="any", control=None,
            fails_if=[always_zero])
def twice(g, t):  # noqa: F811
    pass
"""

PYTHON_FILES = "python_files: test_*.py, *_test.py"


def not_a_test_module(who: str, name: str, path: Path) -> str:
    return (
        f"{who}: `{name}` is declared in {path}, which isn't a test module ({PYTHON_FILES}), so "
        "pytest never collects it: declare it at a test module's top level"
    )


def not_bound(who: str, name: str, path: Path, line: int) -> str:
    return (
        f"{who}: `{name}` (declared at {path}:{line}) wasn't collected: it isn't bound to its own "
        "name in its module (rebound, two of one name, bound under another name, or made in a "
        "loop or a comprehension): declare each once, at its module's top level, bound to its "
        "own name"
    )


@pytest.mark.parametrize("mode", MODES)
def test_a_claim_in_conftest_must_fail_the_session(tmp_path: Path, mode: str) -> None:
    write(tmp_path, BASE | {"tests/conftest.py": IN_CONFTEST, "tests/test_a.py": TEST_A})
    child = pytest_child(tmp_path, "--collect-only", "-q", mode=mode)
    message = not_a_test_module("nmax.claim", "in_conftest", tmp_path / "tests/conftest.py")
    assert child.returncode == 4, child.stdout + child.stderr
    assert f"ERROR: {message}\n" in child.stderr


@pytest.mark.parametrize("mode", MODES)
def test_an_assumption_in_a_helper_module_must_fail_the_session(tmp_path: Path, mode: str) -> None:
    write(tmp_path, BASE | {"tests/helper.py": HELPER, "tests/test_a.py": USES_HELPER})
    child = pytest_child(tmp_path, "--collect-only", "-q", mode=mode)
    message = not_a_test_module("nmax.assumption", "helped", tmp_path / "tests/helper.py")
    assert child.returncode == 4, child.stdout + child.stderr
    assert f"ERROR: {message}\n" in child.stderr


@pytest.mark.parametrize("mode", MODES)
def test_an_assumption_left_unbound_in_a_loop_must_fail_the_session(
    tmp_path: Path, mode: str
) -> None:
    write(tmp_path, BASE | {"tests/test_a.py": LOOP})
    child = pytest_child(tmp_path, "--collect-only", "-q", mode=mode)
    message = not_bound(
        "nmax.assumption", "looped", tmp_path / "tests/test_a.py", line_of(LOOP, "looped")
    )
    assert child.returncode == 4, child.stdout + child.stderr
    assert f"ERROR: {message}\n" in child.stderr


@pytest.mark.parametrize("mode", MODES)
def test_the_first_of_two_claims_of_one_name_must_fail_the_session(
    tmp_path: Path, mode: str
) -> None:
    write(tmp_path, BASE | {"tests/test_a.py": TWICE})
    child = pytest_child(tmp_path, "--collect-only", "-q", mode=mode)
    first = line_of(TWICE, 'statement="first"')
    message = not_bound("nmax.claim", "twice", tmp_path / "tests/test_a.py", first)
    assert child.returncode == 4, child.stdout + child.stderr
    assert f"ERROR: {message}\n" in child.stderr


# Refused after collection: a test module imported by a running test.

LAZY = f"""\
import nmax

lazy = {ASSUMPTION.format(name="lazy")}
"""

IMPORTS_LAZILY = """\
def test_imports_a_test_module():
    import tests.test_lazy  # noqa: F401
"""


@pytest.mark.parametrize("mode", MODES)
def test_a_declaration_after_collection_must_be_refused(tmp_path: Path, mode: str) -> None:
    write(tmp_path, BASE | {"tests/test_a.py": IMPORTS_LAZILY, "tests/test_lazy.py": LAZY})
    child = pytest_child(tmp_path, "-q", "tests/test_a.py", mode=mode)
    path = tmp_path / "tests/test_lazy.py"
    message = (
        f"nmax.assumption: `lazy` is declared after collection ended, at {path}:"
        f"{line_of(LAZY, 'lazy')} (a module imported while tests run): declare it at a test "
        "module's top level"
    )
    assert child.returncode == 1, child.stdout + child.stderr
    assert message in child.stdout, child.stdout
    assert "1 failed" in child.stdout


# A rerun that skips modules: pytest's `--lf` gives a module it doesn't import an empty report,
# so that module's declarations are never made in the session.

FAILING = """\
def test_fails():
    assert False
"""

# Each rerun's exit: a failure (1), or `--sw`'s stop at the first failure (2, interrupted); and
# whether it skips importing test_a.py, which only `--lf` does.
RERUNS = [
    pytest.param(["--lf"], 1, True, id="lf"),
    pytest.param(["--ff"], 1, False, id="ff"),
    pytest.param(["--sw"], 2, False, id="sw"),
    pytest.param(["--deselect", "tests/test_x.py::test_fails"], 1, False, id="deselect"),
]


@pytest.mark.parametrize(("rerun", "exit_code", "skips_a_file"), RERUNS)
def test_a_rerun_after_a_failure_must_not_refuse_the_declarations_it_skips(
    tmp_path: Path, rerun: list[str], exit_code: int, skips_a_file: bool
) -> None:
    write(tmp_path, BASE | {"tests/test_a.py": TEST_A, "tests/test_x.py": FAILING})
    first = pytest_child(tmp_path, "-q", "tests/test_x.py", cache=True)
    assert first.returncode == 1, first.stdout + first.stderr
    # Not `-q`: pytest prints `--lf`'s "run-last-failure:" line only at verbosity 0 or more.
    child = pytest_child(tmp_path, *rerun, "tests", cache=True)
    path = tmp_path / "tests/test_a.py"
    line = line_of(TEST_A, "a_stateless = nmax.assumption(")
    unbound = not_bound("nmax.assumption", "a_stateless", path, line)
    assert unbound not in child.stderr
    assert child.returncode == exit_code, child.stdout + child.stderr
    assert "failed" in child.stdout
    assert ("(skipped 1 file)" in child.stdout) == skips_a_file, child.stdout


# Rule 2's own-name half, in the declaring module itself.

ALIASED_AT_HOME = f"""\
import nmax

stateless = {ASSUMPTION.format(name="stateless")}
same = stateless
"""

MISNAMED = f"""\
import nmax

x = {ASSUMPTION.format(name="y")}
"""


@pytest.mark.parametrize("mode", MODES)
def test_an_alias_in_the_declaring_module_must_not_be_collected_again(
    tmp_path: Path, mode: str
) -> None:
    write(tmp_path, BASE | {"tests/test_a.py": ALIASED_AT_HOME})
    child = pytest_child(tmp_path, "--collect-only", "-q", mode=mode)
    assert child.returncode == 0, child.stdout + child.stderr
    assert collected(child) == ["tests/test_a.py::stateless::nmax_assumption"]


@pytest.mark.parametrize("mode", MODES)
def test_a_declaration_bound_under_another_name_must_fail_the_session(
    tmp_path: Path, mode: str
) -> None:
    write(tmp_path, BASE | {"tests/test_a.py": MISNAMED})
    child = pytest_child(tmp_path, "--collect-only", "-q", mode=mode)
    message = not_bound("nmax.assumption", "y", tmp_path / "tests/test_a.py", 3)
    assert child.returncode == 4, child.stdout + child.stderr
    assert f"ERROR: {message}\n" in child.stderr


# A source claim registers as a claim does.

SOURCED = """\
import nmax

BLOB = "https://github.com/tokio-rs/tokio/blob/" + "a" * 40 + "/README.md"

tokio_threads = nmax.source(
    "tokio_threads",
    about="tokio",
    statement="tokio's runtime is multi-threaded by default",
    scope="the README at that commit",
    version=nmax.exact("a" * 40),
    sources=[{"url": BLOB, "quote": "multi-threaded"}],
)
"""


def test_a_source_claim_must_be_collected_in_its_own_module(tmp_path: Path) -> None:
    write(tmp_path, BASE | {"tests/test_s.py": SOURCED})
    child = pytest_child(tmp_path, "--collect-only", "-q")
    assert child.returncode == 0, child.stdout + child.stderr
    assert collected(child) == ["tests/test_s.py::tokio_threads::nmax_fast"]


# Outside pytest (`nmax.run_claim`'s harness, Decision 34): only the module-level rule applies.

OUTSIDE = f"""\
import nmax

kept = {ASSUMPTION.format(name="kept")}


def inner():
    return {ASSUMPTION.format(name="inner")}
"""

RUNS_OUTSIDE = """\
import nmax
import outside

print(outside.kept.id)
try:
    outside.inner()
except nmax.DeclarationError as refusal:
    print(refusal)
"""


def test_a_declaration_outside_pytest_must_be_accepted_at_a_module_s_top_level(
    tmp_path: Path,
) -> None:
    write(tmp_path, {"outside.py": OUTSIDE, "run.py": RUNS_OUTSIDE})
    clean = {k: v for k, v in os.environ.items() if not k.startswith("PYTEST_")}
    child = subprocess.run(
        [sys.executable, "run.py"],
        cwd=tmp_path,
        env=clean,
        capture_output=True,
        text=True,
        timeout=60,
    )
    assert child.returncode == 0, child.stdout + child.stderr
    assert child.stdout.splitlines() == [
        "outside::kept",
        refused("nmax.assumption", "inner", "inner", tmp_path / "outside.py", 7),
    ]


# With plugin autoload on, as consumers run: the entry point loads the plugin, with the venv's
# other plugins (pytest-randomly's shuffle among them, so the IDs are compared sorted).


@pytest.mark.parametrize("mode", MODES)
def test_registration_must_hold_with_plugin_autoload_on(tmp_path: Path, mode: str) -> None:
    write(tmp_path, ACCEPTED)
    child = pytest_child(tmp_path, "--collect-only", "-q", mode=mode, plugin="")
    assert child.returncode == 0, child.stdout + child.stderr
    assert sorted(collected(child)) == [
        "tests/test_a.py::a_claim::nmax_fast",
        "tests/test_a.py::a_stateless::nmax_assumption",
        "tests/test_b.py::b_claim::nmax_fast",
        "tests/test_b.py::b_clock::nmax_fast",
    ]


def test_an_unbound_declaration_must_fail_the_session_with_plugin_autoload_on(
    tmp_path: Path,
) -> None:
    write(tmp_path, BASE | {"tests/test_a.py": LOOP})
    child = pytest_child(tmp_path, "--collect-only", "-q", plugin="")
    message = not_bound(
        "nmax.assumption", "looped", tmp_path / "tests/test_a.py", line_of(LOOP, "looped")
    )
    assert child.returncode == 4, child.stdout + child.stderr
    assert f"ERROR: {message}\n" in child.stderr
