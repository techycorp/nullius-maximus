# Claim:    a `#[pyfunction]` of bindings/python returning `Err(BindingError::new_err(m))`, where
#           `BindingError` is made by pyo3's `create_exception!` on `PyException`, raises in
#           Python an exception of class `nmax._core.BindingError`, a subclass of `Exception`
#           and not of `AssertionError`, whose `str` and only argument are exactly m.
# Scope:    real use: the gate's build, CPython 3.13.11, pyo3 0.28.2, darwin-arm64 (macOS 15),
#           and linux-x64 and linux-arm64 (ubuntu-24.04, glibc 2.39) on a green CI run, reds seen
#           on darwin-arm64 (Q110 a); the binding's run-table refusal (`verdict_table` given a
#           row twice).
# Relied on by: every binding call that refuses its input (bindings/python/src/lib.rs's
#           `refused`): the Python side sees a raised exception, never a value it might take
#           for a result; and, since it isn't an `AssertionError`, a refusal raised inside a
#           clause errors the run instead of failing the clause (writer's call 9, PY5).
# Fails if: pyo3 hands the error back as a value (the call returns), raises another class
#           (the class assertion), bases the class outside `Exception` or on `AssertionError`
#           (the subclass assertions), prefixes the message (the `str` assertion), or passes
#           another object whose `str` is the message (the `args` assertion).
# Control:  the same call with the row given once returns a green verdict.
#           Seen red (2026-12-09), each clause against a build of the binding standing in for
#           its world, on its own assertion: the refusal returned as the verdict's reason (the
#           `raises` assertion: DID NOT RAISE); the error raised as `PyAssertionError` (the
#           class assertion); `BindingError` based on `PyBaseException` (`issubclass(...,
#           Exception)`); based on `PyAssertionError` (`not issubclass(..., AssertionError)`);
#           the message prefixed with "binding: " (the `str` assertion); its only argument an
#           object whose `str` is the message (the `args` assertion).

import pytest

from nmax import _core
from nmax._dto import ModelClaim, RealRow, RunTable

ROW: RealRow = {"claim": "c0", "clause": "k0", "outcome": "pass"}
CLAIM: ModelClaim = {
    "kind": "raw",
    "claim": {
        "id": "c0",
        "about": "a0",
        "clauses": ["k0"],
        "needs": [],
        "evidence": {"kind": "source"},
    },
}
REFUSAL = "nmax: run table: real row claim c0, clause k0 given twice"


def table(real: list[RealRow]) -> RunTable:
    return {"stand_in": [], "unreachable": [], "real": real, "ctl": [], "proc": []}


def test_a_rust_error_must_arrive_as_a_binding_error_with_exactly_its_message() -> None:
    assert _core.verdict_table(table([ROW]), CLAIM, "real") == {"green": True, "reasons": []}
    with pytest.raises(BaseException) as raised:
        _ = _core.verdict_table(table([ROW, ROW]), CLAIM, "real")
    assert type(raised.value) is _core.BindingError
    assert issubclass(_core.BindingError, Exception)
    assert not issubclass(_core.BindingError, AssertionError)
    assert str(raised.value) == REFUSAL
    assert raised.value.args == (REFUSAL,)
