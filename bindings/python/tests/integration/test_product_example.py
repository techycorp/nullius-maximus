"""product.md §5's example in Python (PY9, as TS's T8 product-example.test.ts): the claims,
stand-ins, perturbation and assumption declared with the public decorators, so each claim
registers its `nmax_fast` item here and the assumption its `nmax_assumption` (counted in
nmax-assumptions); the tests run them through `nmax.run_claim` and check what §5 says of each.
product.md's Python block is abridged from this file: between its comment lines, each run of its
lines is a run of this file's, blank and comment lines aside, the runs in order."""

import re
from dataclasses import dataclass
from pathlib import Path
from typing import Literal

import nmax
from nmax import _declare

M = __name__
FILE = "tests/integration/test_product_example.py"
PRODUCT = Path(__file__).parents[4] / "docs" / "product.md"

Kind = Literal["faithful", "faithful_cached", "always_ok", "always_zero", "denied", "down"]


@dataclass(frozen=True)
class Geo:
    kind: Kind

    def geocode(self, address: str) -> str:
        match self.kind:
            case "faithful" | "faithful_cached" if address == "nowhere":
                return "ZERO_RESULTS"
            case "faithful" | "faithful_cached" | "always_ok":
                return "OK"
            case "always_zero":
                return "ZERO_RESULTS"
            case "denied":
                return "REQUEST_DENIED"
            case "down":
                raise ConnectionError("connection refused")


GEO = nmax.subject(
    about="toy:geocoder", real=lambda: Geo("faithful"), unreachable=lambda: Geo("down")
)


@nmax.stand_in(GEO)
def faithful_geo() -> Geo:
    return Geo("faithful")


@nmax.stand_in(GEO)
def cached_geo() -> Geo:
    return Geo("faithful_cached")


@nmax.stand_in(GEO)
def always_ok_geo() -> Geo:
    return Geo("always_ok")


@nmax.stand_in(GEO)
def always_zero_geo() -> Geo:
    return Geo("always_zero")


@nmax.stand_in(GEO)
def denied_geo() -> Geo:
    return Geo("denied")


@nmax.claim(
    GEO,
    statement="a known address returns OK",
    scope="a toy subject in this test process: no real subject",
    version="any",
    control=None,
    faithful=[faithful_geo, cached_geo],
    fails_if=[always_zero_geo, denied_geo],
)
def known_address(g: Geo, t: nmax.Run) -> None:
    status = g.geocode("1600 Amphitheatre Parkway")
    with t.asserting():
        assert status == "OK"


@nmax.claim(
    GEO,
    statement="an impossible address returns ZERO_RESULTS",
    scope="a toy subject in this test process: no real subject",
    version="any",
    control=known_address,
    faithful=[faithful_geo, cached_geo],
    fails_if=[always_ok_geo, denied_geo],
)
def impossible_address(g: Geo, t: nmax.Run) -> None:
    status = g.geocode("nowhere")
    with t.asserting():
        assert status == "ZERO_RESULTS"


BOTH = {
    "KNOWN": "a known address returns OK",
    "IMPOSSIBLE": "an impossible address returns ZERO_RESULTS",
}


def both_body(g: Geo, t: nmax.Run) -> None:
    status = g.geocode("1600 Amphitheatre Parkway")
    with t.clause("KNOWN") as known:
        assert status == "OK"
    if not known.passed:
        return
    impossible_clause(g, t)


# A helper that asserts a clause takes the run handle.
def impossible_clause(g: Geo, t: nmax.Run) -> None:
    status = g.geocode("nowhere")
    with t.clause("IMPOSSIBLE"):
        assert status == "ZERO_RESULTS"


@nmax.claim(
    GEO,
    clauses=BOTH,
    scope="a toy subject in this test process: no real subject",
    version="any",
    needs={"IMPOSSIBLE": ["KNOWN"]},
    control=None,
    faithful=[faithful_geo, cached_geo],
    fails_if={"KNOWN": [always_zero_geo], "IMPOSSIBLE": [always_ok_geo]},
)
def both_addresses(g: Geo, t: nmax.Run) -> None:
    both_body(g, t)


# The real geocoder set up to answer every address OK; it reads the real value and builds another.
@nmax.perturbation(GEO)
def answers_ok(real: Geo) -> Geo:
    assert real.kind == "faithful"
    return Geo("always_ok")


@nmax.claim(
    GEO,
    clauses=BOTH,
    scope="a toy subject in this test process: no real subject",
    version="any",
    control=None,
    faithful=[faithful_geo],
    fails_if={"KNOWN": [always_zero_geo], "IMPOSSIBLE": [answers_ok]},
)
def perturbed(g: Geo, t: nmax.Run) -> None:
    known, nowhere = g.geocode("1600 Amphitheatre Parkway"), g.geocode("nowhere")
    with t.clause("KNOWN"):
        assert known == "OK"
    with t.clause("IMPOSSIBLE"):
        assert nowhere == "ZERO_RESULTS"


answers_are_stateless = nmax.assumption(
    "answers_are_stateless",
    about="toy:geocoder",
    statement="the toy geocoder answers each address the same way every time",
    context="a toy belief for product.md's example (2026-12-10); nothing real relies on it",
)


# A stand-in that depends on an assumption.
@nmax.stand_in(GEO, depends_on=[answers_are_stateless])
def stateless_geo() -> Geo:
    return Geo("faithful")


RANGED: dict[str, object] = {
    "statement": "a known address returns OK, with a range and a dependency",
    "scope": "the toy geocoder in this process: no network, no quota",
    "version": ">= 1.2, <2",
    "depends_on": [answers_are_stateless],
    "control": None,
    "faithful": [stateless_geo],
    "fails_if": [always_zero_geo],
}


@nmax.claim(
    GEO,
    statement="a known address returns OK, with a range and a dependency",
    scope="the toy geocoder in this process: no network, no quota",
    version=">= 1.2, <2",
    depends_on=[answers_are_stateless],
    control=None,
    faithful=[stateless_geo],
    fails_if=[always_zero_geo],
)
def ranged(g: Geo, t: nmax.Run) -> None:
    status = g.geocode("1600 Amphitheatre Parkway")
    with t.asserting():
        assert status == "OK"


def announced(claim: nmax.Claim[Geo], tier: nmax.Tier) -> tuple[bool, list[str]]:
    """Whether `claim` is green in `tier`, and each run's announced name, in order."""
    names: list[str] = []
    report = nmax.run_claim(claim, tier, announce=names.append)
    return report.green, names


def python_block(markdown: str) -> list[str]:
    """The lines of the first ```python block after §5's "**In Python**"."""
    parts = markdown.split("**In Python**", 1)
    assert len(parts) == 2, "product.md has no **In Python** paragraph"
    found = re.search(r"\n```python\n(.*?)\n```\n", parts[1], re.DOTALL)
    assert found is not None, "product.md's **In Python** paragraph has no ```python block"
    return found.group(1).splitlines()


def runs(lines: list[str]) -> list[list[str]]:
    """`lines` without blank ones, split at each comment line (an abridgement's note)."""
    split: list[list[str]] = [[]]
    for line in (line for line in lines if line.strip()):
        if line.lstrip().startswith("#"):
            split.append([])
        else:
            split[-1].append(line)
    return [run for run in split if run]


def missing_in_order(lines: list[str], source: list[str]) -> list[str]:
    """The lines of each run of `lines` (`runs`) that isn't a run of `source`'s lines, blank and
    comment lines aside, one after another, after the previous run's match."""
    found = [line for line in source if line.strip() and not line.lstrip().startswith("#")]
    missing: list[str] = []
    at = 0
    for run in runs(lines):
        starts = (i for i in range(at, len(found) - len(run) + 1) if found[i : i + len(run)] == run)
        start = next(starts, None)
        if start is None:
            missing.extend(run)
        else:
            at = start + len(run)
    return missing


def test_product_md_must_show_lines_of_this_file_in_order() -> None:
    block = python_block(PRODUCT.read_text())
    assert sum(len(run) for run in runs(block)) > 20
    assert missing_in_order(block, Path(__file__).read_text().splitlines()) == []


def test_a_run_of_the_block_must_match_this_files_lines_contiguously() -> None:
    """Each line below is one of this file's, in order, but not one after another."""
    run = ["@nmax.stand_in(GEO)", "def faithful_geo() -> Geo:", '    return Geo("always_ok")']
    assert missing_in_order(run, Path(__file__).read_text().splitlines()) == run


def test_known_address_must_be_green_in_both_tiers_its_unreachable_error_accepted() -> None:
    fast = nmax.run_claim(known_address, "fast")
    assert fast.green, fast.message
    assert fast.block is not None
    assert f"unreachable stand-in of toy:geocoder: an error at {FILE}:" in fast.block
    assert nmax.run_claim(known_address, "real").green


def test_impossible_address_must_run_its_control_before_the_real_run() -> None:
    assert nmax.run_claim(impossible_address, "fast").green
    green, names = announced(impossible_address, "real")
    assert green
    assert names == [
        f"nmax: {M}::impossible_address: control {M}::known_address",
        f"nmax: {M}::impossible_address: the real system",
    ]


def test_both_addresses_must_leave_impossible_not_reached_in_knowns_wrong_world() -> None:
    fast = nmax.run_claim(both_addresses, "fast")
    assert fast.green, fast.message
    assert fast.block is not None
    assert re.search(
        rf"\n  wrong-world stand-in {M}::always_zero_geo: an assertion failure, a clause not "
        + r"reached\n    clause KNOWN: failed at .*\n(?:      .*\n)+    clause IMPOSSIBLE: not "
        + r"reached\n",
        fast.block,
    ), fast.block
    assert nmax.run_claim(both_addresses, "real").green


BOTH_OPTIONS: dict[str, object] = {
    "clauses": BOTH,
    "scope": "a toy subject in this test process: no real subject",
    "version": "any",
    "needs": {"IMPOSSIBLE": ["KNOWN"]},
    "control": None,
    "faithful": [faithful_geo],
}


def test_denied_geo_must_serve_under_known_and_make_the_claim_red_under_impossible() -> None:
    under_known = BOTH_OPTIONS | {
        "fails_if": {"KNOWN": [denied_geo], "IMPOSSIBLE": [always_ok_geo]}
    }
    under_impossible = BOTH_OPTIONS | {
        "fails_if": {"KNOWN": [always_zero_geo], "IMPOSSIBLE": [always_ok_geo, denied_geo]}
    }
    known = nmax.run_claim(_declare.claim(GEO, both_body, under_known, M), "fast")
    assert known.green, known.message
    red = nmax.run_claim(_declare.claim(GEO, both_body, under_impossible, M), "fast")
    assert not red.green
    assert red.message is not None
    assert (
        f"wrong-world stand-in {M}::denied_geo (for clause IMPOSSIBLE), clause KNOWN: needs a "
        + "pass, got an assertion failure"
        in red.message
    )


def test_perturbed_must_note_its_fast_tier_and_run_answers_ok_on_the_real_value() -> None:
    fast = nmax.run_claim(perturbed, "fast")
    assert fast.green, fast.message
    assert fast.fast_tier_notes == (
        f"nmax: {M}::perturbed: clause IMPOSSIBLE: wrong world only in the real tier",
    )
    green, names = announced(perturbed, "real")
    assert green
    assert names == [
        f"nmax: {M}::perturbed: the real system",
        f"nmax: {M}::perturbed: perturbation {M}::answers_ok in the claim's process",
    ]


def test_ranged_must_list_its_stand_ins_dependency_under_its_runs() -> None:
    fast = nmax.run_claim(ranged, "fast")
    assert fast.green, fast.message
    assert fast.block is not None
    assert (
        f"  faithful stand-in {M}::stateless_geo: a pass\n    depends on assumption "
        f"{M}::answers_are_stateless: the toy geocoder answers each address the same way every "
        "time"
    ) in fast.block


def accepts_zero_results(g: Geo, t: nmax.Run) -> None:
    status = g.geocode("1600 Amphitheatre Parkway")
    with t.asserting():
        assert status in ("OK", "ZERO_RESULTS")


def red_example(markdown: str) -> str:
    """The ```text block under "What a run prints"'s "On red:" item, out of its list indent,
    product.md's `geo` module read as this one, each line ending in a newline."""
    parts = markdown.split("- On red: the statement", 1)
    assert len(parts) == 2, 'product.md has no "On red" item'
    found = re.search(r"\n  ```text\n(.*?)\n  ```\n", parts[1], re.DOTALL)
    assert found is not None, 'product.md\'s "On red" item has no ```text block'
    lines = (
        line.removeprefix("  ").replace("geo::", f"{M}::") for line in found.group(1).splitlines()
    )
    return "".join(f"{line}\n" for line in lines)


def test_rangeds_red_twin_must_report_section_5s_text() -> None:
    red = nmax.run_claim(_declare.claim(GEO, accepts_zero_results, RANGED, M), "fast")
    assert not red.green
    assert red.message is not None
    assert red.message.startswith(red_example(PRODUCT.read_text())), red.message
    assert "verified by" not in red.message
    assert "proven by" not in red.message
