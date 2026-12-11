"""Strict mode's checks of `responses`, once a session, when it has been imported and hooked (the
plan's "Strict mode on `responses`": inventory and self-test). Each returns the refusal that
fails the session, or `None`.

- The inventory: every name in `responses.__all__`, every class `responses.registries` defines,
  and every public member of `RequestsMock` and of each registry class is one nmax knows, so an
  upgrade can't add a silent bypass.
- The self-test: through each entry point, on a throwaway `RequestsMock` of each registry class
  and on the module-level functions bound to the default mock, a registration outside the
  allowance is refused with `StrictModeError` and registers nothing, and (positive control) the
  same registration inside an allowance installs a stub; the default mock is reset after.
  `responses` is the module the session imported, read by name, never imported here."""

from __future__ import annotations

import importlib.metadata
import inspect
import os
import tempfile
from collections.abc import Callable, Generator
from contextlib import contextmanager
from dataclasses import dataclass
from types import ModuleType
from typing import Protocol, cast, runtime_checkable

from nmax._allowance import allowing, forbidding
from nmax._errors import StrictModeError
from nmax._strict import unrecorded
from nmax._thrown import cause_of

MOCK = "RequestsMock"
REGISTRY_MEMBERS = frozenset({"add", "find", "registered", "remove", "replace", "reset"})
KNOWN: dict[str, frozenset[str]] = {
    MOCK: frozenset(
        {
            "Response",
            "activate",
            "add",
            "add_callback",
            "add_passthru",
            "assert_call_count",
            "calls",
            "delete",
            "get",
            "get_registry",
            "head",
            "options",
            "patch",
            "post",
            "put",
            "registered",
            "remove",
            "replace",
            "reset",
            "start",
            "stop",
            "unbound_on_send",
            "upsert",
        }
    ),
    "FirstMatchRegistry": REGISTRY_MEMBERS,
    "OrderedRegistry": REGISTRY_MEMBERS,
}

# `responses.__all__`: the module-level names, each bound to the default mock or a class above.
KNOWN_ALL = frozenset(
    {
        "CallbackResponse",
        "DELETE",
        "GET",
        "HEAD",
        "OPTIONS",
        "PATCH",
        "POST",
        "PUT",
        "RequestsMock",
        "Response",
        "_add_from_file",
        "_deprecated_assert_all_requests_are_fired",
        "_deprecated_passthru_prefixes",
        "_deprecated_target",
        "activate",
        "add",
        "add_callback",
        "add_passthru",
        "assert_call_count",
        "calls",
        "delete",
        "get",
        "head",
        "options",
        "patch",
        "post",
        "put",
        "registered",
        "remove",
        "replace",
        "reset",
        "response_callback",
        "start",
        "stop",
        "upsert",
    }
)

NO_METADATA = (
    "nmax: strict mode can't check responses: no installed distribution named `responses` has "
    "package metadata, so nmax can't tell its version; install responses with a package manager"
)

URL = "http://nmax-strict-mode-self-test.invalid/"
YAML = f"""\
responses:
- response:
    method: GET
    url: {URL}
    body: ""
    status: 200
    content_type: text/plain
    auto_calculate_content_length: false
"""


@runtime_checkable
class Target(Protocol):
    """A `RequestsMock`, or the `responses` module's functions bound to the default mock."""

    def registered(self) -> list[object]: ...
    def add(self, *args: object, **kwargs: object) -> object: ...


Entry = Callable[[Target, str], object]


def _shortcut(method: str) -> Entry:
    return lambda r, _: cast(Callable[[str], object], getattr(r, method))(URL)


def _answer(_: object) -> tuple[int, dict[str, str], str]:
    return 200, {}, ""


@dataclass(frozen=True)
class EntryPoint:
    name: str
    register: Entry
    replaces: bool = False


def entry_points(package: ModuleType) -> list[EntryPoint]:
    """Each way `responses` 0.26.3 registers a stub."""
    response = cast(Callable[..., object], package.Response)
    return [
        EntryPoint("add", lambda r, _: r.add("GET", URL)),
        EntryPoint("add (a Response)", lambda r, _: r.add(response("GET", URL))),
        *(EntryPoint(m, _shortcut(m)) for m in ("delete", "get", "head", "options")),
        *(EntryPoint(m, _shortcut(m)) for m in ("patch", "post", "put")),
        EntryPoint("add_callback", lambda r, _: _call(r, "add_callback", "GET", URL, _answer)),
        EntryPoint("upsert (adding)", lambda r, _: _call(r, "upsert", "GET", URL)),
        EntryPoint("upsert (replacing)", lambda r, _: _call(r, "upsert", "GET", URL), True),
        EntryPoint("replace", lambda r, _: _call(r, "replace", "GET", URL), True),
        EntryPoint("_add_from_file", lambda r, path: _call(r, "_add_from_file", path)),
    ]


def _call(target: Target, name: str, *args: object) -> object:
    return cast(Callable[..., object], getattr(target, name))(*args)


def _members(cls: type) -> set[str]:
    """`cls`'s public members: what isn't a plain value (a constant, `None`, a module)."""
    return {
        name
        for name in dir(cls)
        if not name.startswith("_")
        and not isinstance(inspect.getattr_static(cls, name), str | int | ModuleType | None)
    }


def _registries(package: ModuleType) -> dict[str, type]:
    """The `FirstMatchRegistry` classes `responses.registries` holds, which the self-test runs."""
    module = cast(ModuleType, package.registries)
    base = cast(type, module.FirstMatchRegistry)
    return {
        name: value
        for name, value in cast(dict[str, object], vars(module)).items()
        if isinstance(value, type) and issubclass(value, base)
    }


def _registry_classes(package: ModuleType) -> dict[str, type]:
    """Every class `responses.registries` defines or holds as a registry, for the inventory: one
    that isn't a `FirstMatchRegistry` has its own `add`, unhooked."""
    module = cast(ModuleType, package.registries)
    defined = {
        name: value
        for name, value in cast(dict[str, object], vars(module)).items()
        if isinstance(value, type) and value.__module__ == module.__name__
    }
    return defined | _registries(package)


def _unknown_names(package: ModuleType) -> list[str]:
    exported = cast(list[str], getattr(package, "__all__", []))
    return [f"`responses.{n}`, a module-level name" for n in sorted(set(exported) - KNOWN_ALL)]


def _unknown(name: str, cls: type) -> list[str]:
    known = KNOWN.get(name)
    if known is None:
        return [f"`{name}`, a registry class"]
    return [f"`{name}.{member}`" for member in sorted(_members(cls) - known)]


def inventory(package: ModuleType, version: str) -> str | None:
    classes = {MOCK: cast(type, getattr(package, MOCK)), **_registry_classes(package)}
    unknown = [
        *_unknown_names(package),
        *(u for name, cls in classes.items() for u in _unknown(name, cls)),
    ]
    if not unknown:
        return None
    return "\n".join(
        (
            f"nmax: responses {version} has {u}, which nmax's strict mode doesn't cover; "
            "update nmax, or pin responses to a version it covers"
        )
        for u in unknown
    )


def _new(after: list[object], before: list[object]) -> list[object]:
    return [a for a in after if not any(a is b for b in before)]


def _same(after: list[object], before: list[object]) -> bool:
    return len(after) == len(before) and all(a is b for a, b in zip(after, before, strict=True))


def _test_one(target: Target, entry: EntryPoint, path: str) -> str | None:
    """Why `entry` on `target` isn't hooked, or `None`."""
    if entry.replaces:
        with allowing():
            _ = target.add("GET", URL)
    before = list(target.registered())
    try:
        with forbidding():
            _ = entry.register(target, path)
    except StrictModeError:
        if not _same(list(target.registered()), before):
            return "was refused, but changed the registry"
    except Exception as e:
        return f"raised {cause_of(e)} outside a stand-in's factory, not nmax's refusal"
    else:
        return "registered a stub outside a stand-in's factory, and nmax didn't refuse it"
    try:
        with allowing():
            _ = entry.register(target, path)
    except Exception as e:
        return f"didn't install a stub inside a stand-in's factory: it raised {cause_of(e)}"
    if len(_new(list(target.registered()), before)) != 1:
        return "didn't install a stub inside a stand-in's factory: the registry didn't change"
    return None


@contextmanager
def _yaml() -> Generator[str, None, None]:
    with tempfile.NamedTemporaryFile("w", suffix=".yaml", delete=False) as f:
        _ = f.write(YAML)
    try:
        yield f.name
    finally:
        os.unlink(f.name)


def _on_mocks(package: ModuleType, entries: list[EntryPoint], path: str) -> list[str]:
    """Each entry point on a fresh `RequestsMock` of each registry class."""
    mock = cast(Callable[..., Target], getattr(package, MOCK))
    return [
        f"`{MOCK}.{e.name}` on a {MOCK} with {name} {why}"
        for name, registry in _registries(package).items()
        for e in entries
        if (why := _test_one(mock(assert_all_requests_are_fired=False, registry=registry), e, path))
        is not None
    ]


def _on_default(package: ModuleType, entry: EntryPoint, path: str) -> str | None:
    """`entry` through the module-level function bound to the default mock, reset after."""
    try:
        why = _test_one(cast(Target, cast(object, package)), entry, path)
    finally:
        cast(Callable[[], None], package.reset)()
    return None if why is None else f"`responses.{entry.name}` (the default mock) {why}"


def self_test(package: ModuleType, version: str) -> str | None:
    held = len(cast(Target, cast(object, package)).registered())
    if held:
        return (
            f"nmax: strict mode can't check responses {version}: its default mock already holds "
            f"{held} stub(s), registered before strict mode hooked it"
        )
    entries = entry_points(package)
    with _yaml() as path, unrecorded():
        failures = [
            *_on_mocks(package, entries, path),
            *(f for e in entries if (f := _on_default(package, e, path)) is not None),
        ]
    return (
        "\n".join(f"nmax: strict mode can't hook responses {version}: {f}" for f in failures)
        or None
    )


def check(package: ModuleType) -> str | None:
    """The inventory, then the self-test."""
    try:
        version = importlib.metadata.version("responses")
    except importlib.metadata.PackageNotFoundError:
        return NO_METADATA
    return inventory(package, version) or self_test(package, version)
