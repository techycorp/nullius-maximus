# Claim:    under pytest 9, (A) a failing plain `assert`, a failing `assert` pytest rewrote,
#           `unittest.TestCase.assertEqual` and `assert x == pytest.approx(y)` raise an
#           `AssertionError`; (B) `pytest.raises` whose block doesn't raise and `pytest.fail` raise
#           `pytest.fail.Exception`; (C) `pytest.xfail` raises `pytest.xfail.Exception`, a subclass
#           of `pytest.fail.Exception`; (D) `pytest.skip` and `pytest.importorskip` of a missing
#           module raise `pytest.skip.Exception`; (E) `pytest.fail.Exception`,
#           `pytest.xfail.Exception` and `pytest.skip.Exception` don't subclass `Exception` (being
#           raised, they are `BaseException`s); (F) `pytest.exit` raises
#           `pytest.exit.Exception`, which subclasses `Exception`.
# Scope:    pytest 9.2.0, CPython 3.13.11, in the gate's own session: the raisers called in a
#           test, as a claim's body calls them in a run.
# Relied on by: the run handle's classification (bindings/python/src/nmax/_thrown.py, writer's
#           calls 9 and 10): inside a clause an `AssertionError`, or a `pytest.fail.Exception`
#           that isn't a `pytest.xfail.Exception`, is an assertion failure; a
#           `pytest.skip.Exception` or a `pytest.xfail.Exception` errors the run; the runner
#           catches `BaseException`, so these reach it (an `except Exception` would let them
#           through and skip the item), and lets `pytest.exit.Exception` through by its class.
# Fails if: a raiser raises another class than its clause says (A-D: pytest's own assertion
#           class beside `AssertionError`, `xfail` raising `Skipped`, `importorskip` raising
#           `ImportError`); the outcome classes are `Exception`s (E: `except Exception` would
#           catch them); `Exit` is a `BaseException` only (F). Each clause's assertion compares
#           the class exactly.
# Control:  each raiser raises (`raised` fails "did not raise" otherwise), and the plain and the
#           rewritten assert are the forms they are named for (an empty message for the plain
#           one; pytest's `assert …` explanation for the rewritten one).
#           Seen red (2026-12-09), each on its own assertion: every case against a raiser of
#           another class (A against `pytest.fail`, B against `pytest.skip`, C against
#           `pytest.fail`, D against `pytest.xfail`, F against a plain assert); the two asserts'
#           forms swapped; C's subclass check against `pytest.skip.Exception`; E against
#           `ValueError` (an `Exception`); F against `KeyboardInterrupt` (a `BaseException` only).

import unittest
from collections.abc import Callable
from typing import NoReturn, cast

import pytest


def raised(raiser: Callable[[], object]) -> BaseException:
    """What `raiser` raised; fails if it returned."""
    try:
        _ = raiser()
    except BaseException as e:
        return e
    pytest.fail("did not raise")


def plain_assert() -> None:
    # Compiled here, not imported, so pytest's assertion rewriter never sees it.
    exec(compile("assert 1 == 2", "<plain>", "exec"))


def rewritten_assert() -> None:
    one = 1
    assert one == 2


def unittest_assert_equal() -> None:
    unittest.TestCase().assertEqual(1, 2)


def approx_assert() -> None:
    measured = 1.0
    assert measured == pytest.approx(2.0)


def raises_without_a_raise() -> None:
    with pytest.raises(ValueError):
        pass


def fail() -> NoReturn:
    pytest.fail("no")


def xfail() -> NoReturn:
    pytest.xfail("no")


def skip() -> NoReturn:
    pytest.skip("no")


def importorskip() -> None:
    _ = cast(object, pytest.importorskip("nmax_no_such_module"))


def exit_() -> NoReturn:
    pytest.exit("no")


CASES: list[tuple[str, Callable[[], object], type[BaseException]]] = [
    ("A-plain-assert", plain_assert, AssertionError),
    ("A-rewritten-assert", rewritten_assert, AssertionError),
    ("A-unittest-assertEqual", unittest_assert_equal, AssertionError),
    ("A-pytest-approx", approx_assert, AssertionError),
    ("B-pytest-raises-without-a-raise", raises_without_a_raise, pytest.fail.Exception),
    ("B-pytest-fail", fail, pytest.fail.Exception),
    ("C-pytest-xfail", xfail, pytest.xfail.Exception),
    ("D-pytest-skip", skip, pytest.skip.Exception),
    ("D-pytest-importorskip", importorskip, pytest.skip.Exception),
    ("F-pytest-exit", exit_, pytest.exit.Exception),
]


@pytest.mark.parametrize(("raiser", "cls"), [pytest.param(r, c, id=n) for n, r, c in CASES])
def test_each_raiser_must_raise_exactly_its_class(
    raiser: Callable[[], object], cls: type[BaseException]
) -> None:
    assert type(raised(raiser)) is cls


def test_the_plain_and_the_rewritten_assert_must_be_the_forms_they_are_named_for() -> None:
    assert str(raised(plain_assert)) == ""
    assert str(raised(rewritten_assert)).startswith("assert 1 == 2")


def test_xfail_s_class_must_subclass_fail_s() -> None:
    assert issubclass(pytest.xfail.Exception, pytest.fail.Exception)


OUTCOMES = [
    pytest.param(pytest.fail.Exception, id="Failed"),
    pytest.param(pytest.xfail.Exception, id="XFailed"),
    pytest.param(pytest.skip.Exception, id="Skipped"),
]


@pytest.mark.parametrize("cls", OUTCOMES)
def test_the_outcome_classes_must_not_be_exceptions(cls: type[BaseException]) -> None:
    assert not issubclass(cls, Exception)


def test_exit_s_class_must_be_an_exception() -> None:
    assert issubclass(pytest.exit.Exception, Exception)
