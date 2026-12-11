"""`scripts/py-smoke.py`'s judges (PY12): each check of the throwaway consumer's output, as plain
functions over what a child printed. Each returns `None` when the check holds, else what failed."""

import importlib.util
import sys
from pathlib import Path
from typing import Protocol, cast

import pytest

SCRIPT = Path(__file__).resolve().parents[2] / "scripts" / "py-smoke.py"
REV = "0123456789abcdef0123456789abcdef01234567"
VENV = Path("/tmp/smoke/consumer/.venv")
SITE = f"{VENV}/lib/python3.13/site-packages/nmax/__init__.py"


class Outcome(Protocol):
    @property
    def code(self) -> int: ...
    @property
    def stdout(self) -> str: ...
    @property
    def out(self) -> str: ...


class Smoke(Protocol):
    """The script's judges, as the tests call them (the script loads by path: its name has a
    hyphen)."""

    def Ran(self, code: int, stdout: str, stderr: str = "", /) -> Outcome: ...
    def sha_problem(self, rev: str, answer: Outcome, /) -> str | None: ...
    def lock_problem(self, lock: str, rev: str, /) -> str | None: ...
    def source_problem(self, ran: Outcome, /) -> str | None: ...
    def version_problem(self, ran: Outcome, rev: str, venv: Path, /) -> str | None: ...
    def fast_problem(self, green: Outcome, red: Outcome, /) -> str | None: ...
    def listcomp_problem(self, minor: int, ran: Outcome, /) -> str | None: ...
    def ratchet_problem(self, ran: Outcome, /) -> str | None: ...
    def guard_problem(self, ran: Outcome, /) -> str | None: ...


def load() -> Smoke:
    spec = importlib.util.spec_from_file_location("py_smoke", SCRIPT)
    assert spec is not None
    assert spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules["py_smoke"] = module
    spec.loader.exec_module(module)
    return cast(Smoke, cast(object, module))


smoke = load()


def installed(commit: str = REV, features: str = "[]", file: str = SITE) -> str:
    return f'{{"version": "0.4.0", "commit": "{commit}", "features": {features}, "file": "{file}"}}'


VERSION_CASES = [
    pytest.param(installed(), None, id="the-rev-from-the-venv"),
    pytest.param(installed(commit="f" * 40), "commit", id="another-commit"),
    pytest.param(installed(features='["local-network"]'), "local-network", id="local-network"),
    pytest.param(
        installed(file="/src/bindings/python/src/nmax/__init__.py"), "venv", id="build-tree"
    ),
]


def test_the_version_check_must_fail_when_the_probe_exits_nonzero() -> None:
    problem = smoke.version_problem(smoke.Ran(1, installed()), REV, VENV)
    assert problem is not None
    assert "import" in problem


def test_the_version_check_must_read_stdout_alone() -> None:
    noisy = smoke.Ran(0, installed() + "\n", '{"note": "a JSON line on stderr"}\n')
    assert smoke.version_problem(noisy, REV, VENV) is None


@pytest.mark.parametrize(("out", "named"), VERSION_CASES)
def test_the_version_check_must_hold_only_for_the_rev_installed_without_local_network(
    out: str, named: str | None
) -> None:
    problem = smoke.version_problem(smoke.Ran(0, out), REV, VENV)
    if named is None:
        assert problem is None
    else:
        assert problem is not None
        assert named in problem


GREEN = smoke.Ran(0, "tests/test_toy.py .\n=== 1 passed, 2 skipped in 0.10s ===\n")
# As pytest 9.2.0 prints an nmax red (observed in the smoke's first run, 2026-12-10).
RED_OUT = """\
the claim's evidence doesn't hold:
  wrong-world stand-in test_toy_red::faithful_too: needs an assertion failure, got a pass
FAILED red/test_toy_red.py::known_address_red::nmax_fast - a known address re...
"""
RED = smoke.Ran(1, RED_OUT)


def test_the_fast_check_must_hold_for_a_green_claim_and_its_red_twin() -> None:
    assert smoke.fast_problem(GREEN, RED) is None


def test_the_fast_check_must_accept_the_summary_of_a_run_over_a_minute() -> None:
    # pytest adds the time as h:mm:ss after a run of 60 s or more.
    slow = smoke.Ran(0, "tests/test_toy.py .\n=== 1 passed, 2 skipped in 75.20s (0:01:15) ===\n")
    assert smoke.fast_problem(slow, RED) is None


@pytest.mark.parametrize(
    ("green", "red"),
    [
        pytest.param(smoke.Ran(1, GREEN.out), RED, id="green-exits-1"),
        pytest.param(smoke.Ran(0, "=== 2 skipped in 0.10s ===\n"), RED, id="green-ran-no-claim"),
        pytest.param(GREEN, smoke.Ran(0, RED.out), id="red-exits-0"),
        pytest.param(
            GREEN, smoke.Ran(1, "ERROR collecting red/test_toy_red.py\n"), id="red-not-nmax-red"
        ),
        pytest.param(
            smoke.Ran(0, "tests/test_toy.py .\n=== 11 passed, 2 skipped in 0.10s ===\n"),
            RED,
            id="green-summary-not-whole-line",
        ),
        pytest.param(
            GREEN,
            smoke.Ran(1, RED_OUT.replace("faithful_too: needs", "always_zero_geo: needs")),
            id="red-for-another-world",
        ),
        pytest.param(
            GREEN,
            smoke.Ran(1, RED_OUT.replace("known_address_red::nmax_fast", "other::nmax_fast")),
            id="red-not-the-twins-item",
        ),
    ],
)
def test_the_fast_check_must_fail_unless_green_passes_and_red_fails_red(
    green: Outcome, red: Outcome
) -> None:
    assert smoke.fast_problem(green, red) is not None


LISTCOMP = (
    "nmax.assumption: `in_a_listcomp` is declared in `<listcomp>` at /c/tests_listcomp/"
    "test_listcomp.py:3, not in a module's top-level code"
)
UNBOUND = (
    "nmax.assumption: `in_a_listcomp` (declared at /c/tests_listcomp/test_listcomp.py:3) wasn't "
    "collected: it isn't bound to its own name in its module"
)

LISTCOMP_CASES = [
    pytest.param(10, smoke.Ran(2, LISTCOMP), None, id="3.10-at-declaration"),
    pytest.param(13, smoke.Ran(1, UNBOUND), None, id="3.13-at-collection-end"),
    pytest.param(10, smoke.Ran(1, UNBOUND), "<listcomp>", id="3.10-not-at-declaration"),
    pytest.param(13, smoke.Ran(2, LISTCOMP), "bound", id="3.13-not-inlined"),
    pytest.param(13, smoke.Ran(0, UNBOUND), "exit", id="3.13-exits-0"),
    pytest.param(13, smoke.Ran(1, UNBOUND + "\n" + LISTCOMP), "bound", id="3.13-both-texts"),
]


@pytest.mark.parametrize(("minor", "ran", "named"), LISTCOMP_CASES)
def test_the_listcomp_check_must_expect_the_refusal_its_python_makes(
    minor: int, ran: Outcome, named: str | None
) -> None:
    problem = smoke.listcomp_problem(minor, ran)
    if named is None:
        assert problem is None
    else:
        assert problem is not None
        assert named in problem


@pytest.mark.parametrize(
    ("ran", "holds"),
    [
        pytest.param(smoke.Ran(0, "nmax-ratchet: ok (2 assumptions)\n"), True, id="two"),
        pytest.param(smoke.Ran(0, "nmax-ratchet: ok (0 assumptions)\n"), False, id="none-counted"),
        pytest.param(smoke.Ran(1, "nmax-ratchet: ok (2 assumptions)\n"), False, id="exits-1"),
    ],
)
def test_the_ratchet_check_must_hold_only_for_the_two_assumptions(
    ran: Outcome, holds: bool
) -> None:
    assert (smoke.ratchet_problem(ran) is None) == holds


GUARDED = (
    "geocoder: real\n  the real system: a pass\n...\nnmax-real-guard: ok (1 real-tier test ran)\n"
)


@pytest.mark.parametrize(
    ("ran", "holds"),
    [
        pytest.param(smoke.Ran(0, GUARDED), True, id="ran-and-passed"),
        pytest.param(smoke.Ran(1, GUARDED), False, id="exits-1"),
        pytest.param(
            smoke.Ran(0, "nmax-real-guard: ok (1 real-tier test ran)\n"), False, id="no-block"
        ),
        pytest.param(smoke.Ran(0, "  the real system: a pass\n"), False, id="no-guard-line"),
        pytest.param(
            smoke.Ran(0, GUARDED.replace("geocoder: real", "geocoder: faithful")),
            False,
            id="real-tier-ran-a-stand-in",
        ),
    ],
)
def test_the_guard_check_must_hold_only_when_the_real_tier_ran_and_passed(
    ran: Outcome, holds: bool
) -> None:
    assert (smoke.guard_problem(ran) is None) == holds


FULL = "b74951cff39e8cbc004d383f1f89def3c7cba61f"


@pytest.mark.parametrize(
    ("rev", "answer", "holds"),
    [
        pytest.param(FULL, smoke.Ran(0, FULL + "\n"), True, id="full"),
        pytest.param("b74951c", smoke.Ran(0, FULL + "\n"), True, id="short-expanded"),
        pytest.param("b74951c", smoke.Ran(0, "f" * 40 + "\n"), False, id="another-commit"),
        pytest.param("b74951c", smoke.Ran(1, ""), False, id="not-on-github"),
        pytest.param("master", smoke.Ran(0, FULL + "\n"), False, id="a-branch-name"),
    ],
)
def test_the_rev_must_be_a_commit_sha_github_expands_to_a_full_one(
    rev: str, answer: Outcome, holds: bool
) -> None:
    assert (smoke.sha_problem(rev, answer) is None) == holds


def lock(rev: str) -> str:
    return (
        '[[package]]\nname = "nmax"\nversion = "0.4.0"\nsource = { git = '
        '"ssh://git@github.com/techycorp/nullius-maximus.git?subdirectory=bindings%2Fpython'
        f'&rev={rev}#{rev}" }}\n'
    )


@pytest.mark.parametrize(
    ("text", "holds"),
    [
        pytest.param(lock(FULL), True, id="the-rev-over-ssh"),
        pytest.param(lock("f" * 40), False, id="another-rev"),
        pytest.param(lock(FULL).replace("ssh://git@", "https://"), False, id="over-https"),
        pytest.param("", False, id="no-nmax"),
    ],
)
def test_the_lock_check_must_hold_only_for_nmax_from_the_rev_over_ssh(
    text: str, holds: bool
) -> None:
    assert (smoke.lock_problem(text, FULL) is None) == holds


ONESHOT = (
    "https://github.com/tokio-rs/tokio/blob/d64421a1fcd56d17b6a6347935246fbd22052b74/"
    "tokio/src/sync/oneshot.rs"
)
SOURCED = (
    f"    found once, at {ONESHOT}#L7\n    found once, at {ONESHOT}#L622\n"
    "nmax-real-guard: ok (1 real-tier test ran)\n"
)


@pytest.mark.parametrize(
    ("ran", "holds"),
    [
        pytest.param(smoke.Ran(0, SOURCED), True, id="both-quotes-found"),
        pytest.param(smoke.Ran(1, SOURCED), False, id="exits-1"),
        pytest.param(
            smoke.Ran(0, SOURCED.replace(f"    found once, at {ONESHOT}#L7\n", "")),
            False,
            id="one-quote",
        ),
        pytest.param(
            smoke.Ran(0, SOURCED.replace("nmax-real-guard: ok (1 real-tier test ran)\n", "")),
            False,
            id="no-guard-line",
        ),
    ],
)
def test_the_source_check_must_hold_only_when_both_quotes_were_found_under_the_guard(
    ran: Outcome, holds: bool
) -> None:
    assert (smoke.source_problem(ran) is None) == holds
