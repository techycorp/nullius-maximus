"""scripts/py-red-check.py (PY9), on small corpora of its own in temp dirs: each case named by an
`expect:` line runs alone in a child pytest and must fail with every `expect:` line and no
`never:` line in its report; each `green:` case must pass. The plan's red: one `expect:` line
edited fails the script, naming it. The repo's own corpus, `red/`, runs in `just py-check`."""

import subprocess
import sys
from pathlib import Path

import pytest

pytestmark = pytest.mark.child

SCRIPT = Path(__file__).parents[2] / "scripts" / "py-red-check.py"

INI = """\
[pytest]
python_files = test_*.py
"""

TOY = """\
import nmax

GEO = nmax.subject(about="toy:geo", real=lambda: "OK", unreachable=lambda: "DOWN")


@nmax.stand_in(GEO)
def faithful():
    return "OK"


@nmax.stand_in(GEO)
def always_ok():
    return "OK"


@nmax.stand_in(GEO)
def always_zero():
    return "ZERO"


def answers_ok(g, t):
    with t.asserting():
        assert g == "OK"


@nmax.claim(
    GEO,
    statement="a known address returns OK",
    scope="a toy",
    version="any",
    control=None,
    faithful=[faithful],
    fails_if=[always_ok],
)
def careless(g, t):
    answers_ok(g, t)


@nmax.claim(
    GEO,
    statement="the same, with an honest wrong world",
    scope="a toy",
    version="any",
    control=None,
    faithful=[faithful],
    fails_if=[always_zero],
)
def honest(g, t):
    answers_ok(g, t)
"""

HEADER = "".join(
    f"{line}\n"
    for line in [
        "# expect: careless::nmax_fast | a known address returns OK",
        "# expect: careless::nmax_fast | wrong-world stand-in test_toy::always_ok: needs an "
        + "assertion failure, got a pass",
        "# never: careless::nmax_fast | the claim's evidence holds",
        "# green: honest::nmax_fast",
    ]
)


def corpus(root: Path, header: str = HEADER, body: str = TOY, conftest: str | None = None) -> Path:
    path = root / "corpus"
    path.mkdir()
    _ = (path / "pytest.ini").write_text(INI)
    _ = (path / "test_toy.py").write_text(header + body)
    if conftest is not None:
        _ = (path / "conftest.py").write_text(conftest)
    return path


def checked(path: Path, *args: str, limit: float = 120) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, str(SCRIPT), str(path), *args],
        capture_output=True,
        text=True,
        timeout=limit,
    )


def test_the_check_must_pass_a_corpus_that_says_what_its_cases_print(tmp_path: Path) -> None:
    child = checked(corpus(tmp_path))
    assert child.returncode == 0, child.stdout + child.stderr
    assert child.stdout.splitlines()[-1] == (
        "py-red: ok (1 red cases failed as expected, the green control passed)"
    )


FORGOTTEN = """

@nmax.claim(
    GEO,
    statement="a claim no line names",
    scope="a toy",
    version="any",
    control=None,
    faithful=[faithful],
    fails_if=[always_zero],
)
def forgotten(g, t):
    answers_ok(g, t)
"""

FORGOTTEN_VIA_A_NAME = """

a_claim = nmax.claim(
    GEO,
    statement="a claim no line names, declared by a name",
    scope="a toy",
    version="any",
    control=None,
    faithful=[faithful],
    fails_if=[always_zero],
)


@a_claim
def forgotten_too(g, t):
    answers_ok(g, t)
"""

ALIASED = """

from nmax import claim as declare_claim


@declare_claim(
    GEO,
    statement="a claim declared through another name for nmax.claim",
    scope="a toy",
    version="any",
    control=None,
    faithful=[faithful],
    fails_if=[always_zero],
)
def aliased(g, t):
    answers_ok(g, t)
"""

LOOPED = """

for _statement in ("a claim declared in a loop",):

    @nmax.claim(
        GEO,
        statement=_statement,
        scope="a toy",
        version="any",
        control=None,
        faithful=[faithful],
        fails_if=[always_zero],
    )
    def looped(g, t):
        answers_ok(g, t)
"""

BROKEN_CASES = [
    pytest.param(
        HEADER.replace("got a pass", "got a fail"),
        TOY,
        'careless::nmax_fast: lacks "wrong-world stand-in test_toy::always_ok: needs an '
        + 'assertion failure, got a fail"',
        id="expect-edited",
    ),
    pytest.param(
        HEADER + "# expect: careless::nmax_fast | collected 1 item\n",
        TOY,
        'careless::nmax_fast: lacks "collected 1 item"',
        id="expect-outside-the-report",
    ),
    pytest.param(
        HEADER.replace("the claim's evidence holds", "a known address returns OK"),
        TOY,
        'careless::nmax_fast: says "a known address returns OK"',
        id="never-printed",
    ),
    pytest.param(
        HEADER.replace("# green: honest::nmax_fast", "# green: careless::nmax_fast"),
        TOY,
        "careless::nmax_fast: green, with expect or never lines",
        id="green-with-expects",
    ),
    pytest.param(
        HEADER.replace("# green: honest::nmax_fast\n", "# green: honest::nmax_fast | text\n"),
        TOY,
        'test_toy.py:4: a green: line takes no text: "# green: honest::nmax_fast | text"',
        id="green-with-text",
    ),
    pytest.param(
        HEADER + "# never: careless::nmax_fast\n",
        TOY,
        'test_toy.py:5: a never: line needs " | <text>": "# never: careless::nmax_fast"',
        id="never-without-text",
    ),
    pytest.param(
        HEADER.replace("# green: honest::nmax_fast\n", ""),
        TOY,
        "corpus names no green case",
        id="no-green",
    ),
    pytest.param(
        HEADER + "# green: careless_too::nmax_fast\n",
        TOY,
        "careless_too::nmax_fast: 0 tests ran (), wanted it alone",
        id="no-such-test",
    ),
    pytest.param(
        HEADER.replace("# green: honest::nmax_fast", "# green: honest"),
        TOY,
        "honest: 2 tests ran (corpus/test_toy.py::honest::nmax_fast, "
        + "corpus/test_toy.py::honest::nmax_real), wanted it alone",
        id="names-a-claim-not-a-test",
    ),
    pytest.param(
        HEADER + "# never: honest_too::nmax_fast | anything\n",
        TOY,
        "honest_too::nmax_fast: never lines and no expect line",
        id="never-without-expect",
    ),
    pytest.param(
        "# green: honest::nmax_fast\n",
        TOY,
        "corpus names no red case",
        id="no-red",
    ),
    pytest.param(
        HEADER + "#expect: careless::nmax_fast | anything\n",
        TOY,
        "test_toy.py:5: looks like an expect:, never: or green: line, and is not one: "
        + '"#expect: careless::nmax_fast | anything"',
        id="marker-without-its-space",
    ),
    pytest.param(
        HEADER + "# expct: careless::nmax_fast | anything\n",
        TOY,
        "test_toy.py:5: looks like an expect:, never: or green: line, and is not one: "
        + '"# expct: careless::nmax_fast | anything"',
        id="marker-misspelt",
    ),
    pytest.param(
        HEADER,
        TOY + FORGOTTEN,
        "test_toy.py::forgotten: a claim no expect: or green: line checks",
        id="claim-unchecked",
    ),
    pytest.param(
        HEADER,
        TOY + FORGOTTEN_VIA_A_NAME,
        "test_toy.py::forgotten_too: a claim no expect: or green: line checks",
        id="claim-declared-by-a-name-unchecked",
    ),
    pytest.param(
        HEADER,
        TOY + ALIASED,
        "test_toy.py::aliased: a claim no expect: or green: line checks",
        id="claim-declared-through-an-alias-unchecked",
    ),
    pytest.param(
        HEADER,
        TOY + LOOPED,
        "test_toy.py::looped: a claim no expect: or green: line checks",
        id="claim-declared-in-a-loop-unchecked",
    ),
    pytest.param(
        HEADER + "# green: always_failing::nmax_fast\n",
        TOY.replace("fails_if=[always_zero]", "fails_if=[always_ok]")
        .replace("def honest", "def always_failing")
        .replace("the same, with an honest wrong world", "always failing"),
        "always_failing::nmax_fast: failed, wanted passed",
        id="green-fails",
    ),
]


@pytest.mark.parametrize(("header", "body", "problem"), BROKEN_CASES)
def test_the_check_must_fail_a_corpus_naming_each_problem(
    tmp_path: Path, header: str, body: str, problem: str
) -> None:
    child = checked(corpus(tmp_path, header, body))
    assert child.returncode == 1, child.stdout + child.stderr
    assert problem in child.stdout.splitlines(), child.stdout


TORN = """

import pytest


@pytest.fixture
def torn():
    yield
    raise RuntimeError("in teardown")


def test_torn(torn):
    pass
"""

CRASHES = [
    pytest.param(
        HEADER,
        TOY,
        "def pytest_sessionfinish(session):\n    raise RuntimeError('after the tests')\n",
        "honest::nmax_fast: pytest exited 1, wanted 0",
        id="green-then-sessionfinish-raises",
    ),
    pytest.param(
        HEADER.replace("# green: honest::nmax_fast", "# green: test_torn"),
        TOY + TORN,
        None,
        "test_torn: pytest exited 1, wanted 0",
        id="green-then-teardown-raises",
    ),
    pytest.param(
        HEADER,
        TOY,
        "def pytest_sessionfinish(session):\n    raise RuntimeError('after the tests')\n",
        "careless::nmax_fast: pytest crashed: a traceback or INTERNALERROR in its output",
        id="red-then-sessionfinish-raises",
    ),
    pytest.param(
        HEADER,
        TOY,
        "def pytest_runtest_logfinish(nodeid, location):\n    raise RuntimeError('internal')\n",
        "careless::nmax_fast: pytest exited 3, wanted 1",
        id="red-then-internal-error",
    ),
]


QUIETER = "def pytest_configure(config):\n    config.option.verbose -= 1\n"


def test_the_check_must_refuse_a_collection_that_lists_no_claim(tmp_path: Path) -> None:
    """A conftest one step quieter makes `--collect-only -q` print per-file counts, not node
    IDs: a listing format nothing parses must fail, not pass with no claim to name."""
    child = checked(corpus(tmp_path, conftest=QUIETER))
    assert child.returncode == 1, child.stdout + child.stderr
    assert (
        "corpus: pytest's collection lists no claim (`<corpus>/<file>::<name>::nmax_fast`)"
        in child.stdout.splitlines()
    ), child.stdout


@pytest.mark.parametrize(("header", "body", "conftest", "problem"), CRASHES)
def test_the_check_must_fail_a_case_whose_pytest_exits_otherwise(
    tmp_path: Path, header: str, body: str, conftest: str | None, problem: str
) -> None:
    """The test itself passed (green) or failed (red) as its lines say, then the child pytest
    went wrong: only its exit code shows it."""
    child = checked(corpus(tmp_path, header, body, conftest))
    assert child.returncode == 1, child.stdout + child.stderr
    assert problem in child.stdout.splitlines(), child.stdout


SLOW = (
    TOY
    + """

@nmax.claim(
    GEO,
    statement="a slow claim",
    scope="a toy",
    version="any",
    control=None,
    faithful=[faithful],
    fails_if=[always_zero],
)
def slow(g, t):
    import time

    time.sleep(600)
"""
)


def test_the_check_must_refuse_a_test_named_in_two_files(tmp_path: Path) -> None:
    path = corpus(tmp_path)
    _ = (path / "test_toy_too.py").write_text("# expect: careless::nmax_fast | anything\n")
    child = checked(path)
    assert child.returncode == 1, child.stdout + child.stderr
    assert (
        "careless::nmax_fast: named in test_toy.py and test_toy_too.py" in child.stdout.splitlines()
    )


def test_the_check_must_kill_a_case_still_running_after_its_limit(tmp_path: Path) -> None:
    """The case sleeps past the script's default limit and this test's own, so only the
    `--timeout` given ends it in time."""
    child = checked(
        corpus(tmp_path, HEADER + "# green: slow::nmax_fast\n", SLOW), "--timeout", "2", limit=30
    )
    assert child.returncode == 1, child.stdout + child.stderr
    assert "slow::nmax_fast: still running after 2 s, killed" in child.stdout.splitlines()
