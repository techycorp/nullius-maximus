"""The texts made in Python (the archive's python-wrapper plan, "Texts made in Python"):
one red claim per text that reaches a claim's report, run alone by scripts/py-red-check.py like
test_red.py's. Places are this file's own lines: moving a body moves its expected place."""

# A raised exception's cause: `TypeName: message`, the name alone for an empty message, `repr`
# when `str` raises, "an exception that can't be shown" when `repr` raises too.
# expect: raised_error::nmax_fast | faithful stand-in test_python_texts::answers: needs a pass, got an error (raised: TypeError: not a number: x) at red/test_python_texts.py:97
# expect: raised_no_message::nmax_fast | faithful stand-in test_python_texts::answers: needs a pass, got an error (raised: ValueError) at red/test_python_texts.py:111
# expect: raised_unprintable::nmax_fast | faithful stand-in test_python_texts::answers: needs a pass, got an error (raised: Unprintable: Unprintable('shown by repr')) at red/test_python_texts.py:131
# expect: raised_unshowable::nmax_fast | faithful stand-in test_python_texts::answers: needs a pass, got an error (raised: Unshowable: an exception that can't be shown) at red/test_python_texts.py:138
#
# A run's place (`at <file>:<line>`, the innermost frame outside nmax and pytest), its
# backtrace's frames (`at <function> (<file>:<line>)`), and a site (`<file>:<line>`, the
# clause's `with` line).
# expect: raised_error::nmax_fast |   faithful stand-in test_python_texts::answers: an error at red/test_python_texts.py:97
# expect: raised_error::nmax_fast |       at probe (red/test_python_texts.py:97)
# expect: raised_error::nmax_fast |       at raised_error (red/test_python_texts.py:103)
# never: raised_error::nmax_fast | src/nmax/
# never: raised_error::nmax_fast | _pytest
# expect: sites::nmax_fast | nmax: test_python_texts::sites: clause KNOWN: the assertion at red/test_python_texts.py:167 failed in no wrong world of this tier
# expect: sites::nmax_fast |     clause KNOWN: failed at red/test_python_texts.py:166
#
# A raise inside a clause or `t.asserting` that isn't an assertion failure (call 9).
# expect: clause_not_assertion::nmax_fast | clause KNOWN: the assertion raised TypeError: probe crashed, not an assertion failure) at red/test_python_texts.py:177
# expect: asserting_not_assertion::nmax_fast | t.asserting: the assertion raised KeyError: 'garbled output', not an assertion failure) at red/test_python_texts.py:183
#
# pytest's outcomes inside a run (call 10), prefixed inside a clause or `t.asserting`.
# expect: skips::nmax_fast | got an error (pytest.skip inside a run: nmax runs can't be skipped (Skipped: not today)) at red/test_python_texts.py:188
# expect: imports_or_skips::nmax_fast | got an error (pytest.skip inside a run: nmax runs can't be skipped (Skipped: could not import 'nmax_no_such_module': No module named 'nmax_no_such_module')) at red/test_python_texts.py:193
# expect: clause_xfails::nmax_fast | got an error (clause KNOWN: pytest.xfail inside a run: nmax runs can't be xfailed (XFailed: known to fail)) at red/test_python_texts.py:202
# expect: asserting_skips::nmax_fast | got an error (t.asserting: pytest.skip inside a run: nmax runs can't be skipped (Skipped: not today)) at red/test_python_texts.py:208
#
# A generator factory that yields twice or never, and a perturbation's value that is the real
# value itself (PY6).
# expect: twice::nmax_fast | faithful stand-in test_python_texts::yields_twice: needs a pass, didn't run (teardown raised: RuntimeError: nmax: the factory `yields_twice` yielded twice: a factory yields its value once)
# expect: no_yield::nmax_fast | faithful stand-in test_python_texts::never_yields: needs a pass, didn't run (factory failed: RuntimeError: nmax: the factory `never_yields` returned without yielding: a generator factory yields its value once)
# expect: perturbed_real::nmax_real | perturbation test_python_texts::returns_real in the claim's process: needs an assertion failure, didn't run (factory failed: perturbation test_python_texts::returns_real returned the real value itself; a perturbation must return a new value)
from collections.abc import Iterator
from typing import cast

import pytest
from toy import GEO, Geo, geo

import nmax

SCOPE = "a toy subject in this test process: no real subject"


@nmax.stand_in(GEO)
def answers() -> Geo:
    return geo("faithful")


@nmax.stand_in(GEO)
def always_ok() -> Geo:
    return geo("always_ok")


@nmax.stand_in(GEO)
def always_zero() -> Geo:
    return geo("always_zero")


# Each claim below is one of these two declarations, under its body's own name.
statement_claim = nmax.claim(
    GEO,
    statement="an impossible address returns ZERO_RESULTS",
    scope=SCOPE,
    version="any",
    control=None,
    faithful=[answers],
    fails_if=[always_ok],
)

clauses_claim = nmax.claim(
    GEO,
    clauses={
        "ZERO": "an impossible address returns ZERO_RESULTS",
        "KNOWN": "a known address returns OK",
    },
    scope=SCOPE,
    version="any",
    control=None,
    faithful=[answers],
    fails_if={"ZERO": [always_ok], "KNOWN": [always_zero]},
)


def zero_results(g: Geo, t: nmax.Run) -> None:
    status = g.geocode("nowhere")
    with t.asserting():
        assert status == "ZERO_RESULTS"


def probe(g: Geo) -> str:
    if g.kind == "faithful":
        raise TypeError("not a number: x")
    return g.geocode("nowhere")


@statement_claim
def raised_error(g: Geo, t: nmax.Run) -> None:
    status = probe(g)
    with t.asserting():
        assert status == "ZERO_RESULTS"


@statement_claim
def raised_no_message(g: Geo, t: nmax.Run) -> None:
    if g.kind == "faithful":
        raise ValueError()
    zero_results(g, t)


class Unprintable(Exception):
    def __str__(self) -> str:  # pyright: ignore[reportImplicitOverride]
        raise RuntimeError("no str")


class Unshowable(Exception):
    def __str__(self) -> str:  # pyright: ignore[reportImplicitOverride]
        raise RuntimeError("no str")

    def __repr__(self) -> str:  # pyright: ignore[reportImplicitOverride]
        raise RuntimeError("no repr")


@statement_claim
def raised_unprintable(g: Geo, t: nmax.Run) -> None:
    if g.kind == "faithful":
        raise Unprintable("shown by repr")
    zero_results(g, t)


@statement_claim
def raised_unshowable(g: Geo, t: nmax.Run) -> None:
    if g.kind == "faithful":
        raise Unshowable()
    zero_results(g, t)


@nmax.stand_in(GEO)
def answers_too() -> Geo:
    return geo("faithful")


@nmax.claim(
    GEO,
    clauses={
        "ZERO": "an impossible address returns ZERO_RESULTS",
        "KNOWN": "a known address returns OK",
    },
    scope=SCOPE,
    version="any",
    control=None,
    faithful=[answers],
    fails_if={"ZERO": [answers_too], "KNOWN": [always_zero]},
)
def sites(g: Geo, t: nmax.Run) -> None:
    """KNOWN's second site fails in no wrong world (the site note); ZERO's wrong world answers
    like the real one, so the claim is red."""
    nowhere, known = g.geocode("nowhere"), g.geocode("1600 Amphitheatre Parkway")
    with t.clause("ZERO"):
        assert nowhere == "ZERO_RESULTS"
    with t.clause("KNOWN"):
        assert known == "OK"
    with t.clause("KNOWN"):
        assert isinstance(known, str)


@clauses_claim
def clause_not_assertion(g: Geo, t: nmax.Run) -> None:
    nowhere = g.geocode("nowhere")
    with t.clause("ZERO"):
        assert nowhere == "ZERO_RESULTS"
    with t.clause("KNOWN"):
        raise TypeError("probe crashed")


@statement_claim
def asserting_not_assertion(_g: Geo, t: nmax.Run) -> None:
    with t.asserting():
        raise KeyError("garbled output")


@statement_claim
def skips(_g: Geo, _t: nmax.Run) -> None:
    pytest.skip("not today")


@statement_claim
def imports_or_skips(_g: Geo, _t: nmax.Run) -> None:
    _module = cast(object, pytest.importorskip("nmax_no_such_module"))


@clauses_claim
def clause_xfails(g: Geo, t: nmax.Run) -> None:
    nowhere = g.geocode("nowhere")
    with t.clause("ZERO"):
        assert nowhere == "ZERO_RESULTS"
    with t.clause("KNOWN"):
        pytest.xfail("known to fail")


@statement_claim
def asserting_skips(_g: Geo, t: nmax.Run) -> None:
    with t.asserting():
        pytest.skip("not today")


@nmax.stand_in(GEO)
def yields_twice() -> Iterator[Geo]:
    yield geo("faithful")
    yield geo("faithful")


@nmax.claim(
    GEO,
    statement="an impossible address returns ZERO_RESULTS",
    scope=SCOPE,
    version="any",
    control=None,
    faithful=[yields_twice],
    fails_if=[always_ok],
)
def twice(g: Geo, t: nmax.Run) -> None:
    zero_results(g, t)


@nmax.stand_in(GEO)
def never_yields() -> Iterator[Geo]:
    yield from ()


@nmax.claim(
    GEO,
    statement="an impossible address returns ZERO_RESULTS",
    scope=SCOPE,
    version="any",
    control=None,
    faithful=[never_yields],
    fails_if=[always_ok],
)
def no_yield(g: Geo, t: nmax.Run) -> None:
    zero_results(g, t)


@nmax.perturbation(GEO)
def returns_real(real: Geo) -> Geo:
    return real


@nmax.claim(
    GEO,
    statement="an impossible address returns ZERO_RESULTS",
    scope=SCOPE,
    version="any",
    control=None,
    faithful=[answers],
    fails_if=[always_ok, returns_real],
)
def perturbed_real(g: Geo, t: nmax.Run) -> None:
    zero_results(g, t)
