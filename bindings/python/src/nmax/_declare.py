"""The declarations without registration: each runs the binding's check on its arguments as
found (`_shape`) and raises the refusals, worded by the core, before it makes anything. The
public declarations (`_api`) add registration's rules to `claim`, `assumption` and `source`."""

from __future__ import annotations

from collections.abc import Callable, Mapping, Sequence
from typing import TypeVar, cast

import nmax._core as _core
import nmax._shape as shape
from nmax._dto import DeclaredVersion, Text, VersionValue
from nmax._errors import DeclarationError
from nmax._factory import Factory
from nmax._records import (
    Assumption,
    Claim,
    Clause,
    Exact,
    Named,
    OwnCodeStandIn,
    Perturbation,
    Source,
    SourceClaim,
    StandIn,
    Statement,
    Subject,
    next_key,
)
from nmax._run import Run

T = TypeVar("T")

Options = Mapping[str, object]
WrongWorlds = tuple[StandIn[object] | Perturbation[object], ...]


def refuse(refusals: list[str]) -> None:
    """Raises the refusals a check returned, if any."""
    if refusals:
        raise DeclarationError("\n".join(refusals))


def _name(made: object) -> Text:
    """A decorated function's name, its `__name__`."""
    name = getattr(made, "__name__", None)
    return shape.text(name, name is not None)


def _id(module: str, name: str) -> str:
    """The ID the core sees (writer's call 13): the declaring module's name, `::`, the name."""
    return f"{module}::{name}"


def _list(value: object) -> tuple[object, ...]:
    return tuple(cast(Sequence[object], value)) if isinstance(value, list | tuple) else ()


def _tuple(options: Options, key: str) -> tuple[object, ...]:
    return _list(options.get(key))


def subject(options: Options) -> Subject[object]:
    probe = options.get("version_probe")
    refuse(
        _core.check_subject(
            {
                "options": shape.options(options),
                "about": shape.text(options.get("about"), "about" in options),
                "real": shape.factory(options.get("real"), "real" in options),
                "unreachable": shape.factory(options.get("unreachable"), "unreachable" in options),
                # `version_probe=None` is the probe left out, Python's spelling of an optional.
                "version_probe": shape.function(probe, probe is not None),
            }
        )
    )
    return Subject(
        key=next_key(),
        about=cast(str, options["about"]),
        real=cast(Factory[object], options["real"]),
        unreachable=cast(Factory[object], options["unreachable"]),
        version_probe=cast(Callable[[object], str] | None, probe),
    )


def stand_in(subject: object, factory: object, options: Options) -> StandIn[object]:
    refuse(
        _core.check_stand_in(
            {
                "subject": shape.ref(subject),
                "name": _name(factory),
                "factory": shape.factory(factory),
                "options": shape.options(options),
                "depends_on": shape.refs(options.get("depends_on"), "depends_on" in options),
            }
        )
    )
    name = cast(str, getattr(factory, "__name__"))  # noqa: B009 (checked above, but untyped)
    return StandIn(
        key=next_key(),
        id=_id(cast(str, getattr(factory, "__module__", "")), name),
        name=name,
        subject=cast(Subject[object], subject),
        factory=cast(Factory[object], factory),
        depends_on=cast(tuple[Assumption, ...], _tuple(options, "depends_on")),
    )


def own_code_stand_in(factory: object) -> OwnCodeStandIn[object]:
    """An own-code stand-in (S4 a): the core has no check for it, so its two rules are here."""
    who = "nmax.own_code_stand_in"
    made = shape.factory(factory)
    if made["kind"] == "other":
        raise DeclarationError(f"{who}: the factory is a function, not {made['found']}")
    name = getattr(factory, "__name__", None)
    if not isinstance(name, str):
        raise DeclarationError(f"{who}: the decorated function has no `__name__` to name it by")
    return OwnCodeStandIn(
        key=next_key(),
        id=_id(cast(str, getattr(factory, "__module__", "")), name),
        name=name,
        factory=cast(Factory[object], factory),
    )


def perturbation(subject: object, factory: object, options: Options) -> Perturbation[object]:
    refuse(
        _core.check_perturbation(
            {
                "subject": shape.ref(subject),
                "name": _name(factory),
                "factory": shape.factory(factory),
                "options": shape.options(options) if options else {"kind": "absent"},
            }
        )
    )
    name = cast(str, getattr(factory, "__name__"))  # noqa: B009
    return Perturbation(
        key=next_key(),
        id=_id(cast(str, getattr(factory, "__module__", "")), name),
        name=name,
        subject=cast(Subject[object], subject),
        factory=cast(Callable[[object], object], factory),
    )


def exact(values: tuple[object, ...]) -> Exact:
    return Exact(values=values)


def _declared(version: VersionValue) -> DeclaredVersion:
    match version["kind"]:
        case "any":
            return {"kind": "any"}
        case "range":
            return {"kind": "range", "text": version["text"]}
        case "exact":
            return {"kind": "exact", "values": version["values"]}
        case _:
            raise DeclarationError(f"nmax: internal: a checked version is {version['kind']}")


def _worlds(value: object) -> WrongWorlds:
    return cast(WrongWorlds, _list(value))


def _form(options: Options) -> Statement[object] | Named[object]:
    """The clauses as declared, each with what it needs and its wrong worlds."""
    fails_if = options.get("fails_if")
    if "clauses" not in options:
        return Statement(statement=cast(str, options["statement"]), fails_if=_worlds(fails_if))
    needs = cast(Mapping[str, object], options.get("needs", {}))
    keyed = cast(Mapping[str, object], fails_if)
    return Named(
        clauses=tuple(
            Clause(
                name=name,
                text=text,
                needs=tuple(dict.fromkeys(cast(tuple[str, ...], _list(needs.get(name))))),
                fails_if=_worlds(keyed.get(name)),
            )
            for name, text in cast(Mapping[str, str], options["clauses"]).items()
        )
    )


def claim(subject: object, body: object, options: Options, module: str) -> Claim[object]:
    """A claim whose body is `body`, declared in the module named `module`."""
    version = shape.version(options.get("version"), "version" in options)
    refuse(
        _core.check_claim(
            {
                "subject": shape.ref(subject),
                "name": _name(body),
                "options": shape.options(options),
                "statement": shape.text(options.get("statement"), "statement" in options),
                "clauses": shape.clauses(options.get("clauses"), "clauses" in options),
                "needs": shape.needs(options.get("needs"), "needs" in options),
                "scope": shape.text(options.get("scope"), "scope" in options),
                "version": version,
                "depends_on": shape.refs(options.get("depends_on"), "depends_on" in options),
                "control": shape.control(options.get("control"), "control" in options),
                "faithful": shape.refs(options.get("faithful"), "faithful" in options),
                "fails_if": shape.fails_if(options.get("fails_if"), "fails_if" in options),
                "body": shape.function(body),
            }
        )
    )
    name = cast(str, getattr(body, "__name__"))  # noqa: B009
    return Claim(
        key=next_key(),
        id=_id(module, name),
        name=name,
        subject=cast(Subject[object], subject),
        form=_form(options),
        scope=cast(str, options["scope"]),
        version=_declared(version),
        depends_on=cast(tuple[Assumption, ...], _tuple(options, "depends_on")),
        control=cast(Claim[object] | None, options["control"]),
        faithful=cast(tuple[StandIn[object], ...], _tuple(options, "faithful")),
        body=cast(Callable[[object, Run], None], body),
    )


def assumption(name: object, options: Options, module: str) -> Assumption:
    refuse(
        _core.check_assumption(
            {
                "name": shape.text(name),
                "options": shape.options(options),
                "about": shape.text(options.get("about"), "about" in options),
                "statement": shape.text(options.get("statement"), "statement" in options),
                "context": shape.text(options.get("context"), "context" in options),
            }
        )
    )
    return Assumption(
        key=next_key(),
        id=_id(module, cast(str, name)),
        name=cast(str, name),
        about=cast(str, options["about"]),
        statement=cast(str, options["statement"]),
        context=cast(str, options["context"]),
    )


def source(name: object, options: Options, module: str) -> SourceClaim:
    """A source claim: its evidence is each source's exact quote, found once on its page."""
    version = shape.version(options.get("version"), "version" in options)
    refuse(
        _core.check_source(
            {
                "name": shape.text(name),
                "options": shape.options(options),
                "about": shape.text(options.get("about"), "about" in options),
                "statement": shape.text(options.get("statement"), "statement" in options),
                "scope": shape.text(options.get("scope"), "scope" in options),
                "version": version,
                "depends_on": shape.refs(options.get("depends_on"), "depends_on" in options),
                "sources": shape.sources(options.get("sources"), "sources" in options),
            }
        )
    )
    pairs = cast(tuple[Mapping[str, str], ...], _tuple(options, "sources"))
    return SourceClaim(
        key=next_key(),
        id=_id(module, cast(str, name)),
        name=cast(str, name),
        about=cast(str, options["about"]),
        statement=cast(str, options["statement"]),
        scope=cast(str, options["scope"]),
        version=_declared(version),
        depends_on=cast(tuple[Assumption, ...], _tuple(options, "depends_on")),
        sources=tuple(Source(url=p["url"], quote=p["quote"]) for p in pairs),
    )


def module_of(frame_globals: Mapping[str, object]) -> str:
    """The name of the module whose globals these are."""
    name = frame_globals.get("__name__")
    return name if isinstance(name, str) else "<unknown>"
