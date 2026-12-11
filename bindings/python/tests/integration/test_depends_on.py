"""`scope`, `version` and `depends_on` in what the runner reports (Decision 37; the counterpart of
bindings/node/ts/tests/integration/depends-on.test.ts and crates/nmax/tests/depends_on.rs), through
`nmax.run_claim` in process: the header under the statement or clauses, and each stand-in's
dependencies under its runs, in both tiers. An assumption is shown as what it is, never as
evidence. Assumptions and claims are made through `_declare`, which registers nothing, so the
gate's session collects no item for them (and its ratchet counts none)."""

import re
from dataclasses import dataclass
from itertools import takewhile

import pytest

import nmax
from nmax import _declare

M = __name__


@dataclass(frozen=True)
class Geo:
    nowhere: str

    def answer(self, q: str) -> str:
        _ = q
        return self.nowhere


class Down:
    def answer(self, q: str) -> str:
        raise ConnectionError(f"connection refused: {q}")


GEO = nmax.subject(about="geo", real=lambda: Geo("ZERO_RESULTS"), unreachable=lambda: Down())

QUOTA = _declare.assumption(
    "quota",
    {
        "about": "geo",
        "statement": "quota exhaustion returns OVER_QUERY_LIMIT",
        "context": "seen in the toy's logs, toy API v3",
    },
    M,
)
RETRY = _declare.assumption(
    "retry",
    {
        "about": "geo",
        "statement": "a 429 carries Retry-After in seconds",
        "context": "the toy's notes",
    },
    M,
)
CACHE = _declare.assumption(
    "cache",
    {
        "about": "geo",
        "statement": "the geocoder caches nothing between calls",
        "context": "observed across two calls, 2026-11",
    },
    M,
)


@nmax.stand_in(GEO, depends_on=[CACHE])
def faithful() -> Geo:
    return Geo("ZERO_RESULTS")


@nmax.stand_in(GEO, depends_on=[RETRY, CACHE])
def always_ok() -> Geo:
    return Geo("OK")


@nmax.stand_in(GEO)
def same() -> Geo:
    return Geo("ZERO_RESULTS")


SCOPE = "a toy geocoder in this process: no network"
STATEMENT = "an impossible address returns ZERO_RESULTS"


def zero_results(g: Geo | Down, t: nmax.Run) -> None:
    with t.asserting():
        assert g.answer("nowhere") == "ZERO_RESULTS"


def make(**options: object) -> nmax.Claim[object]:
    common: dict[str, object] = {"statement": STATEMENT, "scope": SCOPE, "control": None}
    return _declare.claim(GEO, zero_results, common | options, M)


WITH_FAITHFUL = make(version="any", faithful=[faithful], fails_if=[always_ok])
NO_FAITHFUL = make(version="any", faithful=[], fails_if=[always_ok])


def red_with(depends_on: list[nmax.Assumption], version: str) -> nmax.Claim[object]:
    """A red claim (its wrong world passes), so its report carries the header."""
    return make(version=version, depends_on=depends_on, faithful=[faithful], fails_if=[same])


def assert_worded_as_assumptions(text: str, assumptions: list[nmax.Assumption]) -> None:
    """Each assumption shown as "depends on assumption <id>: <statement>", no word of evidence."""
    assert len(assumptions) > 0
    for a in assumptions:
        assert f"depends on assumption {a.id}: {a.statement}" in text
    assert re.search("verified by|proven by", text) is None


def dependencies(block: str | None, run: str) -> list[str]:
    """The dependency lines right under the run line starting with `run` in `block`."""
    assert block is not None, "no block: nothing ran"
    lines = block.split("\n")
    at = [i for i, line in enumerate(lines) if line.startswith(f"  {run}")]
    assert len(at) == 1, (run, block)
    under = takewhile(
        lambda line: line.startswith("    depends on assumption "), lines[at[0] + 1 :]
    )
    return [line.lstrip() for line in under]


def test_a_red_claim_s_report_must_put_scope_version_and_each_dependency_under_the_statement() -> (
    None
):
    report = nmax.run_claim(red_with([QUOTA, RETRY], ">=1.2, <2"), "fast")
    assert not report.green
    assert report.message is not None
    assert report.message.startswith(
        "\n".join(
            [
                STATEMENT,
                f"  scope: {SCOPE}",
                "  version: >=1.2, <2",
                f"  depends on assumption {M}::quota: quota exhaustion returns OVER_QUERY_LIMIT",
                f"  depends on assumption {M}::retry: a 429 carries Retry-After in seconds",
                "the claim's evidence doesn't hold:",
            ]
        )
        + "\n"
    ), report.message
    assert_worded_as_assumptions(report.message, [QUOTA, RETRY])


def test_a_red_claim_with_no_dependency_must_have_scope_and_version_only() -> None:
    report = nmax.run_claim(red_with([], "any"), "fast")
    assert report.message is not None
    assert report.message.startswith(
        f"{STATEMENT}\n  scope: {SCOPE}\n  version: any\nthe claim's evidence doesn't hold:\n"
    ), report.message


F = f"{M}::"

BLOCKS = [
    pytest.param(
        WITH_FAITHFUL, "fast", f"faithful stand-in {F}faithful: a pass", [CACHE], id="fast-faithful"
    ),
    pytest.param(
        WITH_FAITHFUL,
        "fast",
        f"wrong-world stand-in {F}always_ok: ",
        [RETRY, CACHE],
        id="fast-wrong-world",
    ),
    pytest.param(WITH_FAITHFUL, "fast", "unreachable stand-in of geo: ", [], id="fast-unreachable"),
    pytest.param(WITH_FAITHFUL, "real", "the real system: a pass", [], id="real-with-faithful"),
    pytest.param(
        NO_FAITHFUL,
        "fast",
        f"wrong-world stand-in {F}always_ok: ",
        [RETRY, CACHE],
        id="fast-no-faithful",
    ),
    pytest.param(NO_FAITHFUL, "real", "the real system: a pass", [], id="real-no-faithful"),
    pytest.param(
        NO_FAITHFUL,
        "real",
        f"wrong-world stand-in {F}always_ok in the claim's process: ",
        [RETRY, CACHE],
        id="real-in-process-stand-in",
    ),
]


@pytest.mark.parametrize(("claim", "tier", "run", "want"), BLOCKS)
def test_a_block_must_list_each_stand_in_s_dependencies_under_its_run(
    claim: nmax.Claim[object], tier: nmax.Tier, run: str, want: list[nmax.Assumption]
) -> None:
    report = nmax.run_claim(claim, tier)
    assert report.green, report.message
    assert dependencies(report.block, run) == [
        f"depends on assumption {a.id}: {a.statement}" for a in want
    ]


def test_each_block_naming_a_stand_in_s_dependencies_must_word_them_as_assumptions() -> None:
    reports = [nmax.run_claim(WITH_FAITHFUL, "fast"), nmax.run_claim(NO_FAITHFUL, "real")]
    assert len(reports) == 2
    for r in reports:
        assert r.block is not None
        assert_worded_as_assumptions(r.block, [RETRY, CACHE])
