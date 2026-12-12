# Claim:    pyo3 0.28.2, extracting a `#[pyfunction]`'s argument from Python values into the
#           binding's DTOs (bindings/python/src/dto.rs: `#[derive(FromPyObject)]` with
#           `#[pyo3(from_item_all)]`, no field defaulted), (missing) refuses a dict lacking a
#           required field's key with a `KeyError` whose message is exactly the key (`Run`'s
#           `dispose`: "'dispose'"); (optional) refuses it so for an `Option` field too, never
#           reading it as `None` (`Run`'s `at`: "'at'"); (nested) refuses a nested struct's
#           missing field with a `TypeError` "argument '<argument>': failed to extract field
#           <Outer>.<field>" whose `__cause__` is the inner refusal (a `Neighbourhood`'s claim
#           without `faithful`: "argument 'neighbourhood': failed to extract field
#           Neighbourhood.claim", caused by `KeyError: 'faithful'`); (str) refuses a `str` given
#           for a `Vec` with a `TypeError` "argument '<argument>': Can't extract `str` to `Vec`",
#           never reading it as its characters (`ratchet_count`'s `names`).
# Scope:    real use: the gate's build of the binding, CPython 3.13.11, darwin-arm64 (macOS 15),
#           and linux-x64 and linux-arm64 (ubuntu-24.04, glibc 2.39) on a green CI run, reds seen
#           on darwin-arm64 (Q110 a); the fields listed only, through `judge`, `validate` and
#           `ratchet_count`; every other field is derived the same way (the rule for every field
#           is this claim's, assumed).
# Relied on by: dto.rs's fail-closed design (writer's call 19): a misspelt or missing key is
#           refused, never read as absent, and the texts tests/integration/test_misspelt_keys.py
#           asserts; the tagged enums' fields (dto.rs's `item`) are read the same way by our
#           own code.
# Fails if: (missing) and (optional) pyo3 reads an absent key as the field's default (as
#           `#[pyo3(default)]` does): the call returns and the refusal assertion shows
#           "returned"; (nested) pyo3 passes the inner error through unwrapped, so the text
#           names no field path; (str) pyo3 reads a `str` as a sequence of its characters, as
#           pyo3 before 0.17 did for `Vec<String>`: the call returns.
#           Considered, not modelled: pyo3 ignoring keys a DTO doesn't read (nothing relies on
#           it: the package passes exactly the DTO's keys).
# Control:  in each case, the same call with the key present (or a list) returns.
#           Seen red (2026-12-09), each against a build of dto.rs standing in for its world, on
#           its own case's assertion ("returned", or the unwrapped text): `#[pyo3(default)]` on
#           `Run.dispose` and `Run.at`; `Neighbourhood` extracted by hand without the field
#           wrapping; `ratchet_count`'s `names` read through a `from_py_with` that splits a
#           `str` into characters.

from collections.abc import Callable
from typing import cast

from nmax import _core
from nmax._dto import Claim, Judged, Neighbourhood, Run, World


def world(key: int, id_: str) -> World:
    return {"key": key, "id": id_, "interface": {"key": 1, "about": "geo"}, "depends_on": []}


CLAIM: Claim = {
    "key": 2,
    "id": "c",
    "interface": {"key": 1, "about": "geo"},
    "control": {"kind": "none"},
    "faithful": [world(10, "f")],
    "form": {"kind": "statement", "fails_if": [{"kind": "stand_in", "world": world(11, "w")}]},
}
PASSED: Run = {
    "run": {"kind": "faithful", "world": "f"},
    "result": {
        "kind": "rows",
        "events": [{"clause": "statement", "site": None, "outcome": {"kind": "passed"}}],
        "errors": [],
    },
    "dispose": {"kind": "ok"},
    "at": None,
    "backtrace": None,
}


def without(value: object, key: str) -> object:
    """`value`, a dict, without `key`."""
    return {k: v for k, v in cast(dict[str, object], value).items() if k != key}


def judge_faithful(run: object) -> Judged:
    return _core.judge({"claim": CLAIM, "control": None}, "fast", [cast(Run, run)])


def refusal(call: Callable[[], object]) -> str:
    """ "returned", or the raised exception and its causes, each `Type: message`."""
    try:
        _ = call()
    except Exception as e:
        chain: list[BaseException] = [e]
        while (cause := chain[-1].__cause__) is not None:
            chain.append(cause)
        return "; caused by ".join(f"{type(x).__name__}: {x}" for x in chain)
    return "returned"


def test_pyo3_must_refuse_a_missing_required_field_with_a_key_error_naming_it() -> None:
    assert refusal(lambda: judge_faithful(PASSED)) == "returned"
    assert refusal(lambda: judge_faithful(without(PASSED, "dispose"))) == "KeyError: 'dispose'"


def test_pyo3_must_refuse_a_missing_optional_field_never_reading_it_as_none() -> None:
    assert refusal(lambda: judge_faithful(PASSED)) == "returned"
    assert refusal(lambda: judge_faithful(without(PASSED, "at"))) == "KeyError: 'at'"


def test_pyo3_must_refuse_a_nested_missing_field_naming_its_path_caused_by_the_inner() -> None:
    whole: Neighbourhood = {"claim": CLAIM, "control": None}
    assert refusal(lambda: _core.validate(whole)) == "returned"
    bad = cast(Neighbourhood, cast(object, {"claim": without(CLAIM, "faithful"), "control": None}))
    assert refusal(lambda: _core.validate(bad)) == (
        "TypeError: argument 'neighbourhood': failed to extract field Neighbourhood.claim"
        "; caused by KeyError: 'faithful'"
    )


def test_pyo3_must_refuse_a_str_given_for_a_vec() -> None:
    assert refusal(lambda: _core.ratchet_count(["t.py::a::nmax_assumption"])) == "returned"
    assert refusal(lambda: _core.ratchet_count("ab")) == (
        "TypeError: argument 'names': Can't extract `str` to `Vec`"
    )
