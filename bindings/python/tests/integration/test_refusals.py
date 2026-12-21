"""The load-time refusals through plain Python (the plan's PY4): types are erased at run time,
so untyped calls reach every rule, and each declaration is refused when it runs with the
core's message worded for Python. Refused declarations are refused before registration's
rules, so they can run inside tests; the accepted ones (the controls, and the claims and
assumptions the cases name) are made through `_declare`, which registers nothing."""

import functools
from collections.abc import Callable, Iterator
from typing import cast

import pytest

import nmax
from nmax import _declare

M = __name__

Declare = Callable[..., Callable[[object], object]]
claim = cast(Declare, nmax.claim)
stand_in = cast(Declare, nmax.stand_in)
perturbation = cast(Declare, nmax.perturbation)
subject = cast(Callable[..., object], nmax.subject)
assumption = cast(Callable[..., object], nmax.assumption)
source = cast(Callable[..., object], nmax.source)
exact = cast(Callable[..., nmax.Exact], nmax.exact)

GEO = nmax.subject(about="toy:geocoder", real=lambda: "OK", unreachable=lambda: "down")


@nmax.stand_in(GEO)
def faithful_geo() -> str:
    return "OK"


@nmax.stand_in(GEO)
def always_zero() -> str:
    return "ZERO_RESULTS"


@nmax.stand_in(GEO)
def always_ok() -> str:
    return "OK"


@nmax.perturbation(GEO)
def answers_ok(real: str) -> str:
    return real


@nmax.own_code_stand_in
def own_geo() -> str:
    return "OK"


STATELESS = _declare.assumption(
    "stateless",
    {"about": "toy:geocoder", "statement": "answers don't change", "context": "a toy"},
    M,
)


def known_address(g: str, t: nmax.Run) -> None:
    _ = (g, t)


def both(g: str, t: nmax.Run) -> None:
    _ = (g, t)


STATEMENT: dict[str, object] = {
    "statement": "a known address returns OK",
    "scope": "a toy subject in this test process",
    "version": "any",
    "control": None,
    "faithful": [faithful_geo],
    "fails_if": [always_zero],
}

CLAUSES: dict[str, object] = {
    "clauses": {"A": "a known address returns OK", "B": "an impossible one returns ZERO_RESULTS"},
    "scope": "a toy subject in this test process",
    "version": "any",
    "control": None,
    "fails_if": {"A": [always_zero], "B": [always_ok]},
}


def statement_claim(**over: object) -> object:
    """A claim with one implicit clause through the public `claim`, `over` replacing keys."""
    return claim(GEO, **(STATEMENT | over))(known_address)


def clauses_claim(**over: object) -> object:
    """A claim with clauses A and B through the public `claim`, `over` replacing keys."""
    return claim(GEO, **(CLAUSES | over))(both)


def accepted_claim(**over: object) -> nmax.Claim[object]:
    """The same claim through `_declare`, which registers nothing: a claim the cases can name."""
    return _declare.claim(GEO, known_address, STATEMENT | over, M)


def raised(make: Callable[[], object]) -> Exception:
    """What `make` raised: any exception, so a refusal of the wrong class, or a crash after a
    check let a declaration through, fails on the test's own class assertion."""
    with pytest.raises(Exception) as caught:
        _ = make()
    return caught.value


def without(options: dict[str, object], *keys: str) -> dict[str, object]:
    return {k: v for k, v in options.items() if k not in keys}


SCOPE_HINT = "`scope=\"…\"`: where the test's setup differs from real use, or that it doesn't"
VERSION_HINT = (
    '`version=">=1.2, <2"`, `"any"` for a subject with no version, or `nmax.exact("…")` '
    "for an opaque one"
)
VERSION_SHAPE = (
    'nmax.claim: `version` is a range (`">=1.2, <2"`), `"any"`, or `nmax.exact("…", …)`, not '
)
CLAIM_KEYS = "statement, clauses, scope, version, depends_on, needs, control, faithful or fails_if"


def test_each_declaration_must_be_accepted_when_every_rule_holds() -> None:
    made = [
        accepted_claim(),
        _declare.claim(GEO, both, CLAUSES | {"needs": {"B": ["A"]}}, M),
        accepted_claim(version=">=1.2, <2", depends_on=[STATELESS]),
        accepted_claim(version=nmax.exact("sha256:0a1b2c3d"), fails_if=[answers_ok]),
        accepted_claim(control=accepted_claim()),
        _declare.stand_in(GEO, always_ok.factory, {"depends_on": [STATELESS]}),
        _declare.source(
            "oneshot",
            {
                "about": "toy:docs",
                "statement": "s",
                "scope": "the docs",
                "version": "any",
                "sources": [{"url": "https://docs.rs/tokio", "quote": "q"}],
            },
            M,
        ),
    ]
    assert [type(m).__name__ for m in made] == ["Claim"] * 5 + ["StandIn", "SourceClaim"]


async def async_body(g: str, t: nmax.Run) -> None:
    _ = (g, t)


def generator_body(g: str, t: nmax.Run) -> Iterator[None]:
    _ = (g, t)
    yield


CLAIM_CASES = [
    pytest.param(
        lambda: statement_claim(statement=" "),
        "nmax.claim: `statement` is empty",
        id="empty-statement",
    ),
    pytest.param(
        lambda: statement_claim(scope=""),
        (
            "nmax.claim: `scope` is empty: say where the test's setup differs from real use, or "
            "that "
            "it doesn't"
        ),
        id="empty-scope",
    ),
    pytest.param(
        lambda: clauses_claim(statement="s"),
        (
            "nmax.claim: `statement` and `clauses` are exclusive: one implicit clause, or named "
            "clauses"
        ),
        id="statement-and-clauses",
    ),
    pytest.param(
        lambda: claim(GEO, **without(STATEMENT, "statement"))(known_address),
        (
            'nmax.claim: `statement` is required (`statement="…"`, or named clauses: '
            '`clauses={"K": "…", …}`)'
        ),
        id="neither-statement-nor-clauses",
    ),
    pytest.param(
        lambda: claim(GEO, **without(STATEMENT, "scope"))(known_address),
        f"nmax.claim: `scope` is required ({SCOPE_HINT})",
        id="scope-omitted",
    ),
    pytest.param(
        lambda: claim(GEO, **without(STATEMENT, "version"))(known_address),
        f"nmax.claim: `version` is required ({VERSION_HINT})",
        id="version-omitted",
    ),
    pytest.param(
        lambda: claim(GEO, **without(STATEMENT, "scope", "version"))(known_address),
        f"nmax.claim: `scope` and `version` are required: {SCOPE_HINT}; {VERSION_HINT}",
        id="scope-and-version-omitted",
    ),
    pytest.param(
        lambda: claim(GEO, **without(STATEMENT, "control"))(known_address),
        "nmax.claim: `control` is required (`control=None` or a claim)",
        id="control-omitted",
    ),
    pytest.param(
        lambda: claim(GEO, **without(STATEMENT, "fails_if"))(known_address),
        (
            "nmax.claim: `fails_if` is required (`fails_if=[wrong worlds]`, each a stand-in or a "
            "perturbation)"
        ),
        id="fails-if-omitted",
    ),
    pytest.param(
        lambda: statement_claim(needs={"A": []}),
        'nmax.claim: `needs` names clauses: declare them with `clauses={"K": "…", …}`',
        id="needs-with-statement",
    ),
    pytest.param(
        lambda: statement_claim(fails_if={"A": [always_zero]}),
        (
            "nmax.claim: `fails_if` keyed by clause needs `clauses`; with `statement`, "
            "`fails_if=[wrong worlds]` (stand-ins or perturbations)"
        ),
        id="keyed-fails-if-with-statement",
    ),
    pytest.param(
        lambda: clauses_claim(fails_if=[always_zero]),
        (
            "nmax.claim: with `clauses`, `fails_if` lists each clause's wrong worlds: "
            '`fails_if={"K": [wrong worlds], …}` (stand-ins or perturbations)'
        ),
        id="flat-fails-if-with-clauses",
    ),
    pytest.param(
        lambda: clauses_claim(clauses={}, fails_if={}),
        "nmax.claim: `clauses` is empty",
        id="empty-clauses",
    ),
    pytest.param(
        lambda: clauses_claim(clauses={"CLAIM": "c"}, fails_if={"CLAIM": [always_zero]}),
        "nmax.claim: `CLAIM` is reserved; name the clause otherwise",
        id="reserved-clause-name",
    ),
    pytest.param(
        lambda: clauses_claim(clauses={"known": "k"}, fails_if={"known": [always_zero]}),
        "nmax.claim: clause name `known` isn't an uppercase identifier (e.g. `RETURNS_OK`)",
        id="lowercase-clause-name",
    ),
    pytest.param(
        lambda: clauses_claim(clauses={"A": "a", "B": ""}),
        "nmax.claim: clause `B`'s text is empty",
        id="empty-clause-text",
    ),
    pytest.param(
        lambda: clauses_claim(fails_if={"A": [always_zero], "B": [always_ok], "X": [answers_ok]}),
        "nmax.claim: no clause `X` in `clauses`",
        id="fails-if-key-not-declared",
    ),
    pytest.param(
        lambda: clauses_claim(fails_if={"A": [always_zero], "B": [always_ok, always_zero]}),
        (
            f"nmax.claim: `{M}::always_zero` is listed under clauses A and B: a wrong world serves "
            "one clause"
        ),
        id="wrong-world-under-two-clauses",
    ),
    pytest.param(
        lambda: clauses_claim(needs={"X": ["A"]}),
        "nmax.claim: no clause `X` in `clauses`",
        id="needs-key-not-declared",
    ),
    pytest.param(
        lambda: clauses_claim(needs={"B": ["X"]}),
        "nmax.claim: no clause `X` in `clauses`",
        id="needed-clause-not-declared",
    ),
    pytest.param(
        lambda: clauses_claim(needs={"A": ["A"]}),
        "nmax.claim: clause A needs itself: `needs` is acyclic",
        id="self-need",
    ),
    pytest.param(
        lambda: clauses_claim(needs={"A": ["B"], "B": ["A"]}),
        (
            "nmax.claim: clause A needs B, which needs A (directly or through other clauses): "
            "`needs` is acyclic"
        ),
        id="cycle",
    ),
    pytest.param(
        lambda: clauses_claim(fails_if={"A": [always_zero], "B": []}),
        (
            "nmax.claim: clause `B` has no wrong world: list a stand-in or a perturbation under it "
            "in "
            '`fails_if={"B": [wrong worlds], …}`'
        ),
        id="clause-with-no-wrong-world",
    ),
    pytest.param(
        lambda: clauses_claim(fails_if={"A": [always_zero]}),
        (
            "nmax.claim: clause `B` has no wrong world: list a stand-in or a perturbation under it "
            "in "
            '`fails_if={"B": [wrong worlds], …}`'
        ),
        id="clause-missing-from-keyed-fails-if",
    ),
    pytest.param(
        lambda: statement_claim(version=1.2), VERSION_SHAPE + "a float", id="version-a-float"
    ),
    pytest.param(
        lambda: statement_claim(version=exact("a", 2)),
        VERSION_SHAPE + "nmax.exact(…) with an int",
        id="exact-with-an-int",
    ),
    pytest.param(
        lambda: statement_claim(control=always_zero),
        f"nmax.claim: `control` is None or a claim, not the stand-in `{M}::always_zero`",
        id="control-a-stand-in",
    ),
    pytest.param(
        lambda: statement_claim(control=answers_ok),
        f"nmax.claim: `control` is None or a claim, not the perturbation `{M}::answers_ok`",
        id="control-a-perturbation",
    ),
    pytest.param(
        lambda: statement_claim(control=STATELESS),
        f"nmax.claim: `control` is None or a claim, not the assumption `{M}::stateless`",
        id="control-an-assumption",
    ),
    pytest.param(
        lambda: statement_claim(control=own_geo),
        f"nmax.claim: `control` is None or a claim, not the own-code stand-in `{M}::own_geo`",
        id="control-an-own-code-stand-in",
    ),
    pytest.param(
        lambda: statement_claim(control="none"),
        "nmax.claim: `control` is None or a claim, not the string 'none'",
        id="control-the-string-none",
    ),
    pytest.param(
        lambda: statement_claim(faithful=[accepted_claim()]),
        (
            "nmax.claim: `faithful` lists stand-ins (made by `@nmax.stand_in`), not the claim "
            f"`{M}::known_address`"
        ),
        id="faithful-a-claim",
    ),
    pytest.param(
        lambda: statement_claim(faithful=[answers_ok]),
        (
            "nmax.claim: `faithful` lists stand-ins (made by `@nmax.stand_in`), not the "
            "perturbation "
            f"`{M}::answers_ok`"
        ),
        id="faithful-a-perturbation",
    ),
    pytest.param(
        lambda: statement_claim(faithful=[own_geo]),
        (
            "nmax.claim: `faithful` lists stand-ins (made by `@nmax.stand_in`), not the own-code "
            f"stand-in `{M}::own_geo`"
        ),
        id="faithful-an-own-code-stand-in",
    ),
    pytest.param(
        lambda: statement_claim(fails_if=[accepted_claim()]),
        (
            "nmax.claim: `fails_if` lists wrong worlds, each a stand-in or a perturbation, not the "
            f"claim `{M}::known_address`"
        ),
        id="fails-if-a-claim",
    ),
    pytest.param(
        lambda: clauses_claim(fails_if={"A": [always_zero], "B": [STATELESS]}),
        (
            "nmax.claim: `fails_if` lists wrong worlds, each a stand-in or a perturbation, not the "
            f"assumption `{M}::stateless`"
        ),
        id="fails-if-an-assumption",
    ),
    pytest.param(
        lambda: statement_claim(fails_if=[own_geo]),
        (
            "nmax.claim: `fails_if` lists wrong worlds, each a stand-in or a perturbation, not the "
            f"own-code stand-in `{M}::own_geo`"
        ),
        id="fails-if-an-own-code-stand-in",
    ),
    pytest.param(
        lambda: statement_claim(depends_on=[accepted_claim()]),
        f"nmax.claim: `depends_on` lists assumptions, not the claim `{M}::known_address`",
        id="depends-on-a-claim",
    ),
    pytest.param(
        lambda: statement_claim(depends_on=[always_ok]),
        f"nmax.claim: `depends_on` lists assumptions, not the stand-in `{M}::always_ok`",
        id="depends-on-a-stand-in",
    ),
    pytest.param(
        lambda: statement_claim(depends_on=[answers_ok]),
        f"nmax.claim: `depends_on` lists assumptions, not the perturbation `{M}::answers_ok`",
        id="depends-on-a-perturbation",
    ),
    pytest.param(
        lambda: statement_claim(failsIf=[always_zero]),
        f"nmax.claim: unknown key `failsIf`; expected {CLAIM_KEYS}",
        id="unknown-key",
    ),
    pytest.param(
        lambda: statement_claim(timeout=30),
        f"nmax.claim: unknown key `timeout`; expected {CLAIM_KEYS}",
        id="timeout-is-not-python's",
    ),
    pytest.param(
        lambda: claim(always_zero, **STATEMENT)(known_address),
        (
            "nmax.claim: the first argument is a subject (made by `nmax.subject`), not the "
            "stand-in "
            f"`{M}::always_zero`"
        ),
        id="subject-a-stand-in",
    ),
    pytest.param(
        lambda: claim(7, **STATEMENT)(known_address),
        "nmax.claim: the first argument is a subject (made by `nmax.subject`), not an int",
        id="subject-an-int",
    ),
    pytest.param(
        lambda: claim(GEO, **STATEMENT)(functools.partial(known_address)),
        "nmax.claim: the decorated function has no `__name__` to name it by",
        id="body-without-a-name",
    ),
    pytest.param(
        lambda: statement_claim(statement=3),
        "nmax.claim: `statement` is a string, not an int",
        id="statement-an-int",
    ),
    pytest.param(
        lambda: clauses_claim(clauses={"A": "a", "B": None}),
        "nmax.claim: clause `B`'s text is a string, not None",
        id="clause-text-none",
    ),
    pytest.param(
        lambda: clauses_claim(clauses=["A"]),
        "nmax.claim: `clauses` is a dict of clause names to texts, not a list",
        id="clauses-a-list",
    ),
    pytest.param(
        lambda: clauses_claim(clauses={1: "a"}, fails_if={"A": [always_zero]}),
        "nmax.claim: `clauses` is a dict of clause names to texts, not a dict with the key 1",
        id="clauses-a-key-not-a-string",
    ),
    pytest.param(
        lambda: clauses_claim(needs={"B": "A"}),
        (
            "nmax.claim: `needs` is a dict of clause names to lists of clause names, not a dict "
            "whose "
            "`B` is the string 'A'"
        ),
        id="needs-of-another-shape",
    ),
    pytest.param(
        lambda: clauses_claim(fails_if={"A": always_zero, "B": [always_ok]}),
        (
            "nmax.claim: `fails_if` is a list of wrong worlds or a dict of clause names to lists "
            "of "
            "them, not a dict whose `A` is a StandIn"
        ),
        id="fails-if-of-another-shape",
    ),
    pytest.param(
        lambda: statement_claim(faithful=faithful_geo),
        "nmax.claim: `faithful` is a list, not a StandIn",
        id="faithful-not-a-list",
    ),
    pytest.param(
        lambda: claim(GEO, **STATEMENT)("body"),
        (
            "nmax.claim: the decorated function has no `__name__` to name it by\n"
            "nmax.claim: the body is a function, not the string 'body'"
        ),
        id="body-a-string",
    ),
    pytest.param(
        lambda: claim(GEO, **STATEMENT)(async_body),
        "nmax.claim: the body is a function, not an `async def` function",
        id="body-async",
    ),
    pytest.param(
        lambda: claim(GEO, **STATEMENT)(generator_body),
        "nmax.claim: the body is a function, not a generator function",
        id="body-a-generator",
    ),
]


@pytest.mark.parametrize(("make", "message"), CLAIM_CASES)
def test_claim_must_refuse(make: Callable[[], object], message: str) -> None:
    refused = raised(make)
    assert type(refused) is nmax.DeclarationError
    assert str(refused) == message


VERSION_CASES = [
    pytest.param("", "the range is empty", id="empty"),
    pytest.param(">=1,", "comparison 2 is blank", id="blank-comparison"),
    pytest.param(">=1 ,<2", "`>=1 `: a space where none is allowed", id="space"),
    pytest.param("1.2", "`1.2` has no operator", id="no-operator"),
    pytest.param("~1.2", "`~` isn't supported", id="tilde"),
    pytest.param("=1.*", "`*` isn't supported", id="star"),
    pytest.param(">=1 || <0.5", "`||` isn't supported", id="or"),
    pytest.param("!=1", "`!=1` doesn't start with an operator", id="not-equal"),
    pytest.param(">=", "`>=` has no version after its operator", id="no-version"),
    pytest.param("=1..2", "`1..2` has an empty part", id="empty-part"),
    pytest.param("=1.2.", "`1.2.` ends with `.`", id="trailing-dot"),
    pytest.param(
        "=V1.2", "`V1.2`: the only prefix a version may have is one lowercase `v`", id="prefix"
    ),
    pytest.param(
        "=1.2.0-rc1",
        "`1.2.0-rc1`: pre-releases and build suffixes aren't supported",
        id="pre-release",
    ),
    pytest.param("=1.2.x", "`1.2.x`: each part of a version is digits only", id="non-digit"),
    pytest.param(">=2, <1", "no version meets every comparison of `>=2, <1`", id="unsatisfiable"),
    pytest.param((), "`exact()` lists no value", id="exact-empty"),
    pytest.param(("sha256:0a1b2c3d", ""), "`exact` has an empty value", id="exact-empty-value"),
    pytest.param(
        ("sha256:0a1b2c3d", "1.2.0"), "`1.2.0` is a version: write `=1.2.0`", id="exact-a-version"
    ),
]


@pytest.mark.parametrize(("version", "message"), VERSION_CASES)
def test_claim_must_refuse_the_version(version: str | tuple[str, ...], message: str) -> None:
    given = exact(*version) if isinstance(version, tuple) else version
    refused = raised(lambda: statement_claim(version=given))
    assert type(refused) is nmax.DeclarationError
    # The version grammar's texts are the core's, shared by every language, each with a hint
    # after its rule: matched by the rule, as the TS suite matches them.
    assert str(refused).startswith(f"nmax.claim: `version`: {message}")


def geo_factory() -> str:
    return "OK"


OTHER_CASES = [
    pytest.param(
        lambda: stand_in(GEO, dependsOn=[])(geo_factory),
        "nmax.stand_in: unknown key `dependsOn`; expected depends_on",
        id="stand-in-unknown-key",
    ),
    pytest.param(
        lambda: stand_in(GEO)(cast(Callable[[], str], "OK")),
        (
            "nmax.stand_in: the decorated function has no `__name__` to name it by\n"
            "nmax.stand_in: the factory is a function, not the string 'OK'"
        ),
        id="stand-in-factory-a-string",
    ),
    pytest.param(
        lambda: stand_in(GEO)(functools.partial(geo_factory)),
        "nmax.stand_in: the decorated function has no `__name__` to name it by",
        id="stand-in-factory-without-a-name",
    ),
    pytest.param(
        lambda: stand_in(GEO, depends_on=[accepted_claim()])(geo_factory),
        f"nmax.stand_in: `depends_on` lists assumptions, not the claim `{M}::known_address`",
        id="stand-in-depends-on-a-claim",
    ),
    pytest.param(
        lambda: stand_in(STATELESS)(geo_factory),
        (
            "nmax.stand_in: the first argument is a subject (made by `nmax.subject`), not the "
            f"assumption `{M}::stateless`"
        ),
        id="stand-in-of-an-assumption",
    ),
    pytest.param(
        lambda: stand_in(GEO)(async_body),
        "nmax.stand_in: the factory is a function, not an `async def` function",
        id="stand-in-factory-async",
    ),
    pytest.param(
        lambda: perturbation(GEO, depends_on=[STATELESS])(geo_factory),
        (
            "nmax.perturbation: a perturbation has no `depends_on`: it is the real subject set up "
            "differently; the claims listing it can declare their own"
        ),
        id="perturbation-depends-on",
    ),
    pytest.param(
        lambda: perturbation(GEO, scope="s")(geo_factory),
        "nmax.perturbation: a perturbation takes no options",
        id="perturbation-other-options",
    ),
    pytest.param(
        lambda: perturbation(GEO)(3),
        (
            "nmax.perturbation: the decorated function has no `__name__` to name it by\n"
            "nmax.perturbation: the factory is a function, not an int"
        ),
        id="perturbation-factory-an-int",
    ),
    pytest.param(
        lambda: subject(real=geo_factory, unreachable=geo_factory),
        "nmax.subject: `about` is required",
        id="subject-without-about",
    ),
    pytest.param(
        lambda: subject(about="a", real="OK", unreachable=geo_factory),
        "nmax.subject: `real` is a function, not the string 'OK'",
        id="subject-real-a-string",
    ),
    pytest.param(
        lambda: subject(about="a", real=geo_factory),
        "nmax.subject: `unreachable` is a function, not missing",
        id="subject-unreachable-missing",
    ),
    pytest.param(
        lambda: subject(about="a", real=geo_factory, unreachable=geo_factory, block_on=1),
        "nmax.subject: unknown key `block_on`; expected about, real, unreachable or version_probe",
        id="subject-unknown-key",
    ),
    pytest.param(
        lambda: subject(about="a", real=geo_factory, unreachable=geo_factory, version_probe="x"),
        "nmax.subject: `version_probe` is a function, not the string 'x'",
        id="subject-probe-a-string",
    ),
    pytest.param(
        lambda: subject(
            about="a", real=geo_factory, unreachable=geo_factory, version_probe=async_body
        ),
        "nmax.subject: `version_probe` is a function, not an `async def` function",
        id="subject-probe-async",
    ),
    pytest.param(
        lambda: assumption("a", about="", statement="s", context="c"),
        "nmax.assumption: an assumption's `about` is empty",
        id="assumption-empty-about",
    ),
    pytest.param(
        lambda: assumption("a", about="x", statement="\n", context="c"),
        "nmax.assumption: an assumption's `statement` is empty",
        id="assumption-empty-statement",
    ),
    pytest.param(
        lambda: assumption("a", about="x", statement="s", context=" "),
        (
            "nmax.assumption: an assumption's `context` is empty: say how the belief was formed "
            "(where it was seen, the date and version)"
        ),
        id="assumption-empty-context",
    ),
    pytest.param(
        lambda: assumption("a", about="x", statement="s"),
        'nmax.assumption: `context` is required (`context="…"`)',
        id="assumption-context-omitted",
    ),
    pytest.param(
        lambda: assumption("a", about="x", statement="s", context="c", scope="y"),
        "nmax.assumption: unknown key `scope`; expected about, statement or context",
        id="assumption-unknown-key",
    ),
    pytest.param(
        lambda: assumption("a", about="x", statement=["s"], context="c"),
        "nmax.assumption: `statement` is a string, not a list",
        id="assumption-statement-a-list",
    ),
    pytest.param(
        lambda: assumption(7, about="x", statement="s", context="c"),
        "nmax.assumption: the name is a string, not an int",
        id="assumption-name-an-int",
    ),
    pytest.param(
        lambda: assumption(" ", about="x", statement="s", context="c"),
        "nmax.assumption: the name is empty",
        id="assumption-empty-name",
    ),
]


@pytest.mark.parametrize(("make", "message"), OTHER_CASES)
def test_declaration_must_refuse(make: Callable[[], object], message: str) -> None:
    refused = raised(make)
    assert type(refused) is nmax.DeclarationError
    assert str(refused) == message


BLOB = "https://github.com/tokio-rs/tokio/blob/" + "a" * 40 + "/README.md"
SOURCE: dict[str, object] = {
    "about": "tokio",
    "statement": "tokio's runtime is multi-threaded by default",
    "scope": "the README at that commit",
    "version": nmax.exact("a" * 40),
    "sources": [{"url": BLOB, "quote": "multi-threaded"}],
}
SOURCE_KEYS = "about, statement, scope, version, depends_on or sources"


def source_claim(**over: object) -> object:
    return source("oneshot", **(SOURCE | over))


SOURCE_CASES = [
    pytest.param(
        lambda: source_claim(sources=[{"url": BLOB.replace("a" * 40, "main"), "quote": "q"}]),
        "nmax.source: source 1: a code URL must be pinned to a full 40-hex commit SHA",
        id="branch-url",
    ),
    pytest.param(
        lambda: source_claim(clauses={"A": "a"}),
        (
            "nmax.source: a source claim has one clause, its `statement`; `clauses` is for tested "
            "claims"
        ),
        id="clauses",
    ),
    pytest.param(
        lambda: source_claim(sources=[{"url": "http://docs.rs/tokio", "quote": "q"}]),
        "nmax.source: source 1: a source URL must be https",
        id="http",
    ),
    pytest.param(
        lambda: source_claim(sources=[]),
        "nmax.source: a source claim needs at least one source",
        id="no-sources",
    ),
    pytest.param(
        lambda: source("s", **without(SOURCE, "about")),
        'nmax.source: `about` is required (`about="…"`)',
        id="about-omitted",
    ),
    pytest.param(
        lambda: source("s", **without(SOURCE, "sources")),
        'nmax.source: `sources` is required (`sources=[{"url": "…", "quote": "…"}]`)',
        id="sources-omitted",
    ),
    pytest.param(
        lambda: source_claim(sources=[{"url": BLOB}]),
        "nmax.source: source 1: a source needs `quote`",
        id="pair-missing-quote",
    ),
    pytest.param(
        lambda: source_claim(sources=[{"url": BLOB, "quote": "q", "lines": "1-2"}]),
        "nmax.source: source 1: unknown key `lines`; expected url and quote",
        id="pair-unknown-key",
    ),
    pytest.param(
        lambda: source_claim(url=BLOB),
        f"nmax.source: unknown key `url`; expected {SOURCE_KEYS}",
        id="unknown-key",
    ),
    pytest.param(
        lambda: source_claim(sources={"url": BLOB, "quote": "q"}),
        'nmax.source: `sources` is a list of {"url": …, "quote": …}, not a dict',
        id="sources-a-dict",
    ),
    pytest.param(
        lambda: source_claim(sources=[BLOB]),
        f'nmax.source: source 1 is a dict {{"url": …, "quote": …}}, not the string \'{BLOB}\'',
        id="source-a-string",
    ),
    pytest.param(
        lambda: source_claim(sources=[{"url": 7, "quote": "q"}]),
        "nmax.source: source 1: `url` is a string, not an int",
        id="url-an-int",
    ),
    pytest.param(
        lambda: source_claim(depends_on=[accepted_claim()]),
        f"nmax.source: `depends_on` lists assumptions, not the claim `{M}::known_address`",
        id="depends-on-a-claim",
    ),
    pytest.param(
        lambda: source_claim(depends_on=[_declare.source("oneshot", SOURCE, M)]),
        f"nmax.source: `depends_on` lists assumptions, not the source claim `{M}::oneshot`",
        id="depends-on-a-source-claim",
    ),
]


@pytest.mark.parametrize(("make", "message"), SOURCE_CASES)
def test_source_must_refuse(make: Callable[[], object], message: str) -> None:
    refused = raised(make)
    assert type(refused) is nmax.DeclarationError
    assert str(refused) == message


def test_own_code_stand_in_must_refuse_an_async_factory_and_a_nameless_one() -> None:
    own = cast(Callable[[object], object], nmax.own_code_stand_in)
    refused_async = raised(lambda: own(async_body))
    refused_nameless = raised(lambda: own(functools.partial(geo_factory)))
    assert type(refused_async) is nmax.DeclarationError
    assert type(refused_nameless) is nmax.DeclarationError
    assert str(refused_async) == (
        "nmax.own_code_stand_in: the factory is a function, not an `async def` function"
    )
    assert str(refused_nameless) == (
        "nmax.own_code_stand_in: the decorated function has no `__name__` to name it by"
    )
