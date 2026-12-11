"""Identity is the declaration's key, never its ID or `about` (writer's call 13): two objects
sharing an ID reach `validate` as two, as bindings/node/ts/tests/integration/identity.test.ts."""

from typing import cast

import pytest

from nmax import _core
from nmax._dto import Claim, Interface, Neighbourhood, Validated, World

GEO: Interface = {"key": 1, "about": "geo"}
WRONG_KEY = 20


def world(key: int, id_: str, iface: Interface = GEO) -> World:
    return {"key": key, "id": id_, "interface": iface, "depends_on": []}


def make_claim(key: int, id_: str, faithful: World, control: Claim | None = None) -> Claim:
    return {
        "key": key,
        "id": id_,
        "interface": GEO,
        "control": (
            {"kind": "none"}
            if control is None
            else {"kind": "claim", "key": control["key"], "id": control["id"]}
        ),
        "faithful": [faithful],
        "form": {
            "kind": "statement",
            "fails_if": [{"kind": "stand_in", "world": world(WRONG_KEY, "wrong")}],
        },
    }


def alone(claim: Claim) -> Neighbourhood:
    return {"claim": claim, "control": None}


def rules(v: Validated) -> list[tuple[str, str | None, str | None, str | None]]:
    """The distinct violations' rule and IDs: the core reports a duplicate once per extra one."""
    return list(
        dict.fromkeys((x["rule"], x["world"], x["about"], x["claim"]) for x in v["violations"])
    )


def test_validate_must_report_two_stand_ins_sharing_an_id_declared_as_two_as_dup_world() -> None:
    control = make_claim(2, "control", world(11, "ok"))
    claim = make_claim(3, "claim", world(10, "ok"), control)
    v = _core.validate({"claim": claim, "control": control})
    assert rules(v) == [("dup_world", "ok", None, None)]
    assert v["failure"] == (
        "the claim's declarations break a rule:\n"
        "  dup_world: two stand-ins or perturbations have the ID ok\n"
        "  dup_world: two stand-ins or perturbations have the ID ok"
    )


def test_validate_must_give_two_subjects_sharing_an_about_two_unreachables() -> None:
    twin: Interface = {"key": 2, "about": "geo"}
    claim = make_claim(3, "claim", world(10, "ok", twin))
    assert rules(_core.validate(alone(claim))) == [("dup_unreachable", None, "geo", None)]


def test_validate_must_report_a_claim_and_its_control_sharing_an_id_as_dup_claim() -> None:
    ok = world(10, "ok")
    control = make_claim(2, "same", ok)
    v = _core.validate({"claim": make_claim(3, "same", ok, control), "control": control})
    assert ("dup_claim", None, None, "same") in rules(v)


def test_validate_must_find_nothing_when_one_object_is_named_twice() -> None:
    ok = world(10, "ok")
    control = make_claim(2, "control", ok)
    v = _core.validate({"claim": make_claim(3, "claim", ok, control), "control": control})
    assert v == {"violations": [], "failure": None}


def test_validate_must_count_a_claim_given_as_its_own_control_once() -> None:
    ok = world(10, "ok")
    self_ = make_claim(3, "claim", ok)
    found = [
        r[0]
        for r in rules(
            _core.validate({"claim": make_claim(3, "claim", ok, self_), "control": self_})
        )
    ]
    assert "bad_control" in found
    assert "dup_claim" not in found


KEY_CASES = [
    pytest.param(2**32 + 10, "4294967306", id="2**32+10"),
    pytest.param(10.7, "10.7", id="10.7"),
    pytest.param(-1, "-1", id="-1"),
    pytest.param(True, "True", id="True"),
    pytest.param("10", "'10'", id="str"),
]


@pytest.mark.parametrize(("key", "shown"), KEY_CASES)
def test_validate_must_refuse_a_key_other_than_an_int_from_0_to_2_32_minus_1(
    key: object, shown: str
) -> None:
    ok = make_claim(3, "claim", world(4294967295, "ok"))
    assert _core.validate(alone(ok))["violations"] == []
    keyed = cast(World, cast(object, {**world(0, "ok"), "key": key}))
    bad: Claim = {**ok, "faithful": [keyed]}
    with pytest.raises(_core.BindingError) as refused:
        _ = _core.validate(alone(bad))
    assert str(refused.value) == f"nmax: a key must be an int from 0 to 4294967295, not {shown}"
