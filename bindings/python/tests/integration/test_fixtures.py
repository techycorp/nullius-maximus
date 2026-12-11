"""Q81 b: every validate and verdict case of the Lean fixtures through the binding's plain data,
each tested claim a declaration can say through the declaration shape, as
bindings/node/ts/tests/integration/fixtures.test.ts. The counts of claims passed in the model's own
shape, and of references no declaration can make, are pinned to TS's."""

from collections import Counter
from typing import get_args

import pytest
from lean_fixtures import (  # pyright: ignore[reportImplicitRelativeImport]
    FixtureModel,
    Raw,
    dangling,
    error_key,
    parse_fixture,
    raw_reason,
    read_validate,
    read_verdict,
    to_model,
)

from nmax import _core
from nmax._dto import Tier

VALIDATE_CASES = 898
VERDICT_CASES = 918
TIERS: tuple[Tier, ...] = get_args(Tier)


def raws(m: FixtureModel) -> list[Raw]:
    return [r for r in map(raw_reason, m["claims"]) if r is not None]


def any_dangling(m: FixtureModel) -> bool:
    return any(dangling(m, c) for c in m["claims"])


def test_validate_model_must_agree_with_lean_on_every_validate_case() -> None:
    cases = read_validate()["cases"]
    assert len(cases) == VALIDATE_CASES

    def disagreement(name: str, got: list[str], want: list[str]) -> list[str]:
        if len(set(want)) != len(want):
            return [f"{name}: Lean lists an error twice"]
        return [] if got == want else [f"{name}: lean {want} / binding {got}"]

    # The core lists an error once per occurrence, Lean once, so the binding's are made distinct.
    disagree = [
        line
        for c in cases
        for line in disagreement(
            c["name"],
            sorted({error_key(v) for v in _core.validate_model(to_model(c["model"]))}),
            sorted(error_key(e) for e in c["errors"]),
        )
    ]
    per = [(raws(c["model"]), any_dangling(c["model"])) for c in cases]
    counts = {
        "declared_claims": sum(
            len(c["model"]["claims"]) - len(raw) for c, (raw, _) in zip(cases, per, strict=True)
        ),
        "raw_claims": dict(Counter(r for raw, _ in per for r in raw)),
        "cases_all_declared": sum(1 for raw, _ in per if not raw),
        "cases_with_dangling": sum(1 for _, d in per if d),
        "cases_declarable_from_objects": sum(1 for raw, d in per if not raw and not d),
    }
    assert disagree == []
    assert counts == {
        "declared_claims": 8858,
        "raw_claims": {"source claim": 861, "under an undeclared clause": 163},
        "cases_all_declared": 35,
        "cases_with_dangling": 143,
        "cases_declarable_from_objects": 27,
    }


def test_verdict_table_must_agree_with_lean_on_every_verdict_case_claim_and_tier() -> None:
    fixture = read_verdict()
    cases = fixture["cases"]
    assert len(cases) == VERDICT_CASES
    model_claims = to_model(fixture["model"])["claims"]
    assert len(model_claims) == len(fixture["model"]["claims"])
    # The first claim with each ID, as TS's `find`.
    claims = {c["claim"]["id"]: c for c in reversed(model_claims)}
    missing = sorted({v["claim"] for c in cases for v in c["verdicts"]} - claims.keys())
    assert missing == []
    disagree = [
        f"{case['name']}: {v['claim']} {tier}: lean {lean}, binding {got['reasons']}"
        for case in cases
        for v in case["verdicts"]
        for tier, lean in zip(TIERS, (v["fast"], v["real_tier"]), strict=True)
        for got in [_core.verdict_table(case["run"], claims[v["claim"]], tier)]
        if got["green"] != lean
    ]
    assert disagree == []
    assert dict(Counter(raws(fixture["model"]))) == {"source claim": 1}
    assert not any_dangling(fixture["model"])


def test_the_fixture_reader_must_refuse_a_format_other_than_v5_like_the_rust_reader() -> None:
    with pytest.raises(ValueError, match=r'^validate\.json\.format: "v3", expected "v5"$'):
        _ = parse_fixture("validate.json", '{"format": "v3", "cases": []}')
    assert parse_fixture("validate.json", '{"format": "v5", "cases": []}')["cases"] == []
