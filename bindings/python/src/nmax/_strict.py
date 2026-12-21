"""Strict mode on `responses` (S1 c, Decision 44; the plan's "Strict mode on `responses`"): in a
session where nmax's plugin loads, a stub registered on any `RequestsMock` outside strict mode's
allowance (`_allowance`) raises `StrictModeError` with the core's text, naming the call site.

The hook sits where `responses` 0.26.3's entry points converge, `FirstMatchRegistry.add` and
`FirstMatchRegistry.replace` (OrderedRegistry inherits both; the source claims and
tests/trusted/test_claim_responses_entry_points.py). Calls from `responses.registries` itself
pass: `OrderedRegistry.find` re-adds a stub after a mismatch. `responses` is hooked when it is
imported, by a finder on `sys.meta_path`, or at once if it was imported before the session, or
before each test if it loaded past the finder (`backstop`); a session that never imports it pays
nothing. When `responses` finishes importing, the inventory and the self-test (`_strict_check`)
run; a failure fails that import and every later one. Each refusal is recorded, so the plugin
fails a test that caught one. Sessions nest (an in-process pytest inside this one); the
outermost one's end restores every class hooked.

This module reads frames, so it stays out of the gate's beartype claw (tests/conftest.py)."""

from __future__ import annotations

import importlib.abc
import sys
from collections.abc import Callable, Generator, Iterator, Sequence
from contextlib import contextmanager
from dataclasses import dataclass, field
from importlib.machinery import ModuleSpec
from types import FrameType, ModuleType
from typing import Protocol, cast

import nmax._core as _core
from nmax._allowance import allowed
from nmax._errors import StrictModeError
from nmax._thrown import shown

LIBRARY = "responses"
PACKAGE = "responses"
REGISTRIES = "responses.registries"
PASSED_THROUGH = ("nmax", "responses")

Register = Callable[[object, object], object]
Check = Callable[[ModuleType], "str | None"]


def _module_of(frame: FrameType) -> str:
    name = cast(object, frame.f_globals.get("__name__"))
    return name if isinstance(name, str) else ""


def _passed_through(frame: FrameType) -> bool:
    module = _module_of(frame)
    return any(module == p or module.startswith(f"{p}.") for p in PASSED_THROUGH)


def _outward(frame: FrameType) -> Iterator[FrameType]:
    found: FrameType | None = frame
    while found is not None:
        yield found
        found = found.f_back


def site_of(caller: FrameType) -> str:
    """The call site: `file:line` of the first frame outside nmax and `responses`, from `caller`
    out (`caller` itself if there is none)."""
    frame = next((f for f in _outward(caller) if not _passed_through(f)), caller)
    return f"{shown(frame.f_code.co_filename)}:{frame.f_lineno}"


def guard(caller: FrameType) -> None:
    """Refuses a registration by `caller` outside the allowance; `responses.registries`' own
    calls pass."""
    if allowed() or _module_of(caller) == REGISTRIES:
        return
    refusal = _core.strict_refusal(LIBRARY, site_of(caller))
    STATE.refused.append(refusal)
    raise StrictModeError(refusal)


class RegistryClass(Protocol):
    """`FirstMatchRegistry`, the class object, as the hook reads and writes it."""

    add: Register
    replace: Register


@dataclass(frozen=True)
class Hooked:
    """The registry class hooked, with its original methods, restored when the session ends."""

    registry: RegistryClass
    add: Register
    replace: Register
    # The `responses.registries` module it was read from: a class swapped in that module later is
    # told from a module loaded past the finder.
    module: ModuleType


def _unchecked(package: ModuleType) -> str | None:
    _ = package
    return None


@dataclass
class State:
    # Each `FirstMatchRegistry` class hooked this session: a reload of `responses.registries`
    # makes a new one, and every one is restored when the session ends.
    hooked: list[Hooked] = field(default_factory=list[Hooked])
    checked: bool = False
    check: Check = _unchecked
    # The check's refusal, raised again on every later import of `responses`: a caller that
    # swallowed the first one (`except Exception`) must not get an unchecked `responses` next.
    refusal: str | None = None
    # Each refusal raised since the plugin last took them: one a test caught still fails it.
    refused: list[str] = field(default_factory=list[str])
    # The enclosing sessions' records, set aside while a nested session runs.
    stashed: list[list[str]] = field(default_factory=list[list[str]])
    # Sessions open: an in-process pytest nested in this one (`pytester.inline_run`) opens and
    # closes its own, which must leave the outer one's hook in place.
    depth: int = 0
    # The non-class a test left in place of `FirstMatchRegistry`, and that test's node ID: each
    # later test it fails names that test. Cleared once a hooked class is back.
    unhookable: tuple[object, str] | None = None
    # The test last failed on it: once a test, not again in its later phases.
    told: str | None = None


STATE = State()


def _hook(registries: ModuleType) -> None:
    base = cast(RegistryClass, cast(object, registries.FirstMatchRegistry))
    # A non-class left there is reported by `hooked_late`, test by test.
    if not isinstance(base, type) or any(h.registry is base for h in STATE.hooked):
        return
    add, replace = base.add, base.replace

    def hooked_add(self: object, response: object) -> object:
        guard(sys._getframe(1))  # pyright: ignore[reportPrivateUsage]
        return add(self, response)

    def hooked_replace(self: object, response: object) -> object:
        guard(sys._getframe(1))  # pyright: ignore[reportPrivateUsage]
        return replace(self, response)

    base.add = hooked_add
    base.replace = hooked_replace
    STATE.hooked.append(Hooked(base, add, replace, registries))


def _unhook() -> None:
    for hooked in reversed(STATE.hooked):
        hooked.registry.add = hooked.add
        hooked.registry.replace = hooked.replace
    STATE.hooked.clear()


def _checked(package: ModuleType) -> None:
    """The inventory and the self-test, once a session; a failure raises, then and every time
    after."""
    if not STATE.checked:
        STATE.checked = True
        try:
            STATE.refusal = STATE.check(package)
        except BaseException:
            # A check that raised never vouched for `responses`: refuse it from now on.
            STATE.refusal = "nmax: strict mode's check of `responses` raised, so it is unchecked"
            raise
    if STATE.refusal is not None:
        raise StrictModeError(STATE.refusal)


def refusals_taken() -> list[str]:
    """The refusals raised since the last call, cleared."""
    taken = list(STATE.refused)
    STATE.refused.clear()
    return taken


@contextmanager
def unrecorded() -> Generator[None, None, None]:
    """Refusals raised in the block aren't kept (nmax's own self-test); earlier ones are."""
    kept = refusals_taken()
    try:
        yield
    finally:
        _ = refusals_taken()
        STATE.refused.extend(kept)


class _Loader(Protocol):
    def create_module(self, spec: ModuleSpec) -> ModuleType | None: ...
    def exec_module(self, module: ModuleType) -> None: ...


class _Hooking(importlib.abc.Loader):
    """The loader of `responses` or `responses.registries`, hooking it once it has run."""

    def __init__(self, loader: _Loader) -> None:
        self.loader: _Loader = loader

    def create_module(self, spec: ModuleSpec) -> ModuleType | None:  # pyright: ignore[reportImplicitOverride]
        return self.loader.create_module(spec)

    def exec_module(self, module: ModuleType) -> None:  # pyright: ignore[reportImplicitOverride]
        self.loader.exec_module(module)
        if module.__name__ == REGISTRIES:
            _hook(module)
        else:
            _checked(module)

    def __getattr__(self, name: str) -> object:
        return cast(object, getattr(self.loader, name))


class _Finder:
    """Finds `responses` and `responses.registries` through the other finders on
    `sys.meta_path`, and hooks them when they load."""

    def find_spec(
        self, name: str, path: Sequence[str] | None, target: ModuleType | None = None
    ) -> ModuleSpec | None:
        if name not in (PACKAGE, REGISTRIES):
            return None
        spec = _spec_elsewhere(self, name, path, target)
        if spec is not None and spec.loader is not None:
            spec.loader = _Hooking(cast(_Loader, spec.loader))
        return spec


def _spec_elsewhere(
    finder: _Finder, name: str, path: Sequence[str] | None, target: ModuleType | None
) -> ModuleSpec | None:
    # Every finder on 3.12+ has `find_spec`; on 3.10 and 3.11 one may have only `find_module`.
    others = [f for f in sys.meta_path if f is not finder and hasattr(f, "find_spec")]
    specs = (f.find_spec(name, path, target) for f in others)
    return next((spec for spec in specs if spec is not None), None)


def open_session(check: Check) -> None:
    """Hooks `responses` now if it is imported, else when it is; `check` runs once it is. A
    session nested in an open one keeps the outer one's state."""
    STATE.depth += 1
    if STATE.depth > 1:
        STATE.stashed.append(refusals_taken())
        return
    STATE.check = check
    STATE.checked = False
    STATE.refusal = None
    if not any(isinstance(f, _Finder) for f in sys.meta_path):
        sys.meta_path.insert(0, _Finder())
    registries = sys.modules.get(REGISTRIES)
    if registries is not None:
        _hook(registries)


def check_imported() -> None:
    """Runs the check on a `responses` imported before the session (no finder saw it load), and
    raises a refusal an earlier import met (one a conftest swallowed)."""
    if STATE.refusal is not None:
        raise StrictModeError(STATE.refusal)
    package = sys.modules.get(PACKAGE)
    if package is not None:
        _checked(package)


CLASS = f"`{REGISTRIES}.FirstMatchRegistry`"


def hooked_late(nodeid: str) -> str | None:
    """Hooks a `responses.registries` whose `FirstMatchRegistry` nmax hasn't hooked, found when a
    phase of the test `nodeid` ends; why that fails the test, or `None` if it is hooked (or the
    test already failed on it)."""
    registries = sys.modules.get(REGISTRIES)
    if registries is None:
        return None
    base = cast(object, getattr(registries, "FirstMatchRegistry", None))
    if any(h.registry is base for h in STATE.hooked):
        STATE.unhookable = None
        return None
    if not isinstance(base, type):
        return _unhookable(base, nodeid)
    replaced = any(h.module is registries for h in STATE.hooked)
    _hook(registries)
    if replaced:
        return (
            f"nmax: {CLASS} was replaced during this test, so this test's stubs weren't refused; "
            "the new class is hooked from here on"
        )
    return (
        "nmax: responses was loaded during this test past strict mode's hook (a finder ahead of "
        "nmax's on `sys.meta_path`), so this test's stubs weren't refused; it is hooked from "
        "here on"
    )


def _unhookable(base: object, nodeid: str) -> str | None:
    """Why `base`, not a class, fails the test `nodeid`: replaced during it, or left by an
    earlier one; `None` in a later phase of a test already failed on it."""
    if STATE.told == nodeid:
        return None
    STATE.told = nodeid
    match STATE.unhookable:
        case (seen, by) if seen is base:
            return (
                f"nmax: {CLASS} is still {base!r}, not a class, as {by} left it, so strict mode "
                "couldn't hook it and this test's stubs weren't refused"
            )
        case _:
            STATE.unhookable = (base, nodeid)
            return (
                f"nmax: {CLASS} was replaced during this test with {base!r}, not a class, so "
                "strict mode couldn't hook it and this test's stubs weren't refused"
            )


def backstop() -> None:
    """Before each test: hooks and checks a `responses` nmax's finder didn't see load (a finder
    ahead of it on `sys.meta_path`); a refusal the check met raises again."""
    registries = sys.modules.get(REGISTRIES)
    if registries is not None:
        _hook(registries)
    package = sys.modules.get(PACKAGE)
    if package is not None:
        _checked(package)


def close_session() -> None:
    """Unhooks `responses` when the outermost session ends."""
    STATE.depth = max(STATE.depth - 1, 0)
    if STATE.depth > 0:
        STATE.refused[:] = STATE.stashed.pop() if STATE.stashed else []
        return
    sys.meta_path[:] = [f for f in sys.meta_path if not isinstance(f, _Finder)]
    _unhook()
    STATE.check = _unchecked
    STATE.checked = False
    STATE.refusal = None
    STATE.unhookable = None
    STATE.told = None
