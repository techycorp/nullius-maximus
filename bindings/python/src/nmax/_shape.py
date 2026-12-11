"""A declaration's arguments as found, classified for the binding's checks (`nmax_core::bind`,
through `nmax._core`). Types are erased at run time, so any Python value can arrive: each is
passed as what it is, and the core words every refusal. Nothing here decides a rule."""

from __future__ import annotations

import inspect
from collections.abc import Callable, Mapping, Sequence
from typing import cast

from nmax._dto import (
    Callable as CallableValue,
)
from nmax._dto import (
    ClausesValue,
    ControlValue,
    FailsIfValue,
    NeedsValue,
    Options,
    Ref,
    Refs,
    SourcesValue,
    SourceValue,
    Text,
    VersionValue,
)
from nmax._records import (
    Assumption,
    Claim,
    Exact,
    OwnCodeStandIn,
    Perturbation,
    SourceClaim,
    StandIn,
    Subject,
)

LISTS = (list, tuple)


def _article(word: str) -> str:
    return f"an {word}" if word[:1].lower() in "aeiou" else f"a {word}"


def found(value: object) -> str:
    """How a refusal names a Python value that isn't what its position takes."""
    if value is None or isinstance(value, bool):
        return repr(value)
    if isinstance(value, str):
        return f"the string {value!r}"
    if inspect.isclass(value):
        return f"the class {value.__name__}"
    if inspect.iscoroutinefunction(value) or inspect.isasyncgenfunction(value):
        return "an `async def` function"
    return _article(type(value).__name__)


def text(value: object, given: bool = True) -> Text:
    if not given:
        return {"kind": "absent"}
    if isinstance(value, str):
        return {"kind": "given", "text": value}
    return {"kind": "other", "found": found(value)}


def _is_async(value: object) -> bool:
    return inspect.iscoroutinefunction(value) or inspect.isasyncgenfunction(value)


def factory(value: object, given: bool = True) -> CallableValue:
    """A value or teardown factory: a plain or a generator function; never `async def`."""
    if not given:
        return {"kind": "absent"}
    if callable(value) and not _is_async(value):
        return {"kind": "function"}
    return {"kind": "other", "found": found(value)}


def function(value: object, given: bool = True) -> CallableValue:
    """A body or a probe: a plain function, so neither `async def` nor a generator function, which
    would return before running."""
    if given and inspect.isgeneratorfunction(value):
        return {"kind": "other", "found": "a generator function"}
    return factory(value, given)


def options(keys: Mapping[str, object]) -> Options:
    """Keyword arguments, which are always a dict of their names."""
    return {"kind": "given", "keys": list(keys)}


def ref(value: object) -> Ref:
    """A value given where a declaration belongs: what nmax made it as, or what it is."""
    match value:
        case Subject():
            return {"kind": "subject", "label": value.about}
        case StandIn():
            return {"kind": "stand_in", "label": value.id}
        case OwnCodeStandIn():
            return {"kind": "own_code_stand_in", "label": value.id}
        case Perturbation():
            return {"kind": "perturbation", "label": value.id}
        case Claim():
            return {"kind": "claim", "label": value.id}
        case Assumption():
            return {"kind": "assumption", "label": value.id}
        case SourceClaim():
            return {"kind": "source", "label": value.id}
        case _:
            return {"kind": "other", "label": found(value)}


def _list(value: object) -> Sequence[object] | None:
    """The value as a list, when it is one (a list or a tuple)."""
    return cast(Sequence[object], value) if isinstance(value, LISTS) else None


def _dict(value: object) -> Mapping[object, object] | None:
    return cast(Mapping[object, object], value) if isinstance(value, dict) else None


def refs(value: object, given: bool) -> Refs:
    if not given:
        return {"kind": "absent"}
    items = _list(value)
    if items is None:
        return {"kind": "other", "found": found(value)}
    return {"kind": "given", "refs": [ref(v) for v in items]}


def _misfit(value: Mapping[object, object], fits: Callable[[object], bool]) -> str | None:
    """The first entry whose key isn't a string or whose value fails `fits`, named."""
    for key, entry in value.items():
        if not isinstance(key, str):
            return f"a dict with the key {key!r}"
        if not fits(entry):
            return f"a dict whose `{key}` is {found(entry)}"
    return None


def _is_name_list(value: object) -> bool:
    items = _list(value)
    return items is not None and all(isinstance(v, str) for v in items)


def _named(value: object, fits: Callable[[object], bool]) -> Mapping[str, object] | str:
    """A dict of names to values that fit, or what was found instead."""
    entries = _dict(value)
    if entries is None:
        return found(value)
    bad = _misfit(entries, fits)
    return bad if bad is not None else cast(Mapping[str, object], entries)


def clauses(value: object, given: bool) -> ClausesValue:
    if not given:
        return {"kind": "absent"}
    named = _named(value, lambda _: True)
    if isinstance(named, str):
        return {"kind": "other", "found": named}
    return {"kind": "given", "clauses": [{"name": k, "text": text(t)} for k, t in named.items()]}


def needs(value: object, given: bool) -> NeedsValue:
    if not given:
        return {"kind": "absent"}
    named = _named(value, _is_name_list)
    if isinstance(named, str):
        return {"kind": "other", "found": named}
    return {
        "kind": "given",
        "entries": [
            {"clause": k, "needs": [str(n) for n in cast(Sequence[object], v)]}
            for k, v in named.items()
        ],
    }


def fails_if(value: object, given: bool) -> FailsIfValue:
    if not given:
        return {"kind": "absent"}
    items = _list(value)
    if items is not None:
        return {"kind": "flat", "refs": [ref(v) for v in items]}
    named = _named(value, lambda v: _list(v) is not None)
    if isinstance(named, str):
        return {"kind": "other", "found": named}
    return {
        "kind": "keyed",
        "entries": [
            {"clause": k, "refs": [ref(r) for r in cast(Sequence[object], v)]}
            for k, v in named.items()
        ],
    }


def control(value: object, given: bool) -> ControlValue:
    if not given:
        return {"kind": "absent"}
    if value is None:
        return {"kind": "none"}
    return {"kind": "given", "control": ref(value)}


def version(value: object, given: bool) -> VersionValue:
    if not given:
        return {"kind": "absent"}
    if isinstance(value, str) and value == "any":
        return {"kind": "any"}
    if isinstance(value, str):
        return {"kind": "range", "text": value}
    if not isinstance(value, Exact):
        return {"kind": "other", "found": found(value)}
    bad = [v for v in value.values if not isinstance(v, str)]
    if bad:
        return {"kind": "other", "found": f"nmax.exact(…) with {found(bad[0])}"}
    return {"kind": "exact", "values": [str(v) for v in value.values]}


def _source(value: object) -> SourceValue:
    entries = _dict(value)
    if entries is None:
        return {"kind": "other", "found": found(value)}
    return {
        "kind": "given",
        "keys": [str(k) for k in entries],
        "url": text(entries.get("url"), "url" in entries),
        "quote": text(entries.get("quote"), "quote" in entries),
    }


def sources(value: object, given: bool) -> SourcesValue:
    if not given:
        return {"kind": "absent"}
    items = _list(value)
    if items is None:
        return {"kind": "other", "found": found(value)}
    return {"kind": "given", "sources": [_source(v) for v in items]}
