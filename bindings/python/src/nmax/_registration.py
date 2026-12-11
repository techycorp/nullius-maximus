"""Registration (the plan's "Registration: pytest's collection"): where `claim`, `source` and
`assumption` may be declared, and what the pytest plugin collects. This module reads the stack;
it and every nmax module between a user's call and it stay out of the gate's beartype claw
(tests/conftest.py), so the first frame outside nmax is the user's.

The plugin opens a session when pytest registers it and closes it at `pytest_unconfigure`;
declarations made while a session is open are kept in it, for collection by identity
(`collectable`) and the completeness check at collection's end (`unfinished`)."""

from __future__ import annotations

import inspect
from collections.abc import Sequence
from dataclasses import dataclass, field
from fnmatch import fnmatch
from pathlib import Path
from types import FrameType

import nmax._config as _config
from nmax._errors import DeclarationError
from nmax._records import Assumption, Claim, SourceClaim

Registrable = Claim[object] | Assumption | SourceClaim

TOP_LEVEL = "declare it at a test module's top level"


@dataclass(frozen=True)
class Declared:
    """A declaration made while a session was open, and where."""

    made: Registrable
    who: str
    file: str
    line: int
    module: dict[str, object]


@dataclass
class Session:
    """One pytest session's registrations, keyed by the plugin manager that opened it."""

    manager: object
    declared: dict[int, Declared] = field(default_factory=dict[int, Declared])
    collected: set[int] = field(default_factory=set[int])
    # The globals of each module pytest collected, by identity (kept, so no id is reused).
    modules: dict[int, dict[str, object]] = field(default_factory=dict[int, dict[str, object]])
    finished: bool = False


_sessions: list[Session] = []


def open_session(manager: object) -> None:
    _sessions.append(Session(manager))


def close_session(manager: object) -> None:
    _sessions[:] = [s for s in _sessions if s.manager is not manager]


def session_of(manager: object) -> Session | None:
    return next((s for s in reversed(_sessions) if s.manager is manager), None)


def _is_nmax(frame: FrameType) -> bool:
    name = frame.f_globals.get("__name__")
    return isinstance(name, str) and (name == "nmax" or name.startswith("nmax."))


def caller() -> FrameType:
    """The first frame outside nmax: where the declaration was made."""
    here = inspect.currentframe()
    if here is None or here.f_back is None:
        raise DeclarationError("nmax: this Python gives no frames; nmax needs CPython's")
    frame = here.f_back
    while _is_nmax(frame) and frame.f_back is not None:
        frame = frame.f_back
    return frame


def _unloaded(who: str, made: Registrable) -> str:
    return (
        f"{who}: `{made.name}`: nmax's pytest plugin isn't loaded: plugin autoload is off or "
        "`-p no:nmax` is set; add `-p nmax`"
    )


def _not_top_level(who: str, made: Registrable, frame: FrameType) -> str:
    return (
        f"{who}: `{made.name}` is declared in `{frame.f_code.co_name}` at "
        f"{frame.f_code.co_filename}:{frame.f_lineno}, not in a module's top-level code: "
        f"{TOP_LEVEL}"
    )


def _after_collection(who: str, made: Registrable, frame: FrameType) -> str:
    return (
        f"{who}: `{made.name}` is declared after collection ended, at "
        f"{frame.f_code.co_filename}:{frame.f_lineno} (a module imported while tests run): "
        f"{TOP_LEVEL}"
    )


def place(made: Registrable, who: str, frame: FrameType) -> None:
    """Refuses a declaration made where it can't register; keeps it in the open session, if
    any, for collection. Outside pytest only the module-level rule applies (`run_claim`'s
    harness, Decision 34)."""
    session = _sessions[-1] if _sessions else None
    if session is None and _config.under_pytest():
        raise DeclarationError(_unloaded(who, made))
    if frame.f_code.co_name != "<module>":
        raise DeclarationError(_not_top_level(who, made, frame))
    if session is None:
        return
    if session.finished:
        raise DeclarationError(_after_collection(who, made, frame))
    declared = Declared(made, who, frame.f_code.co_filename, frame.f_lineno, frame.f_globals)
    session.declared[made.key] = declared


def module_collected(session: Session, module: dict[str, object]) -> None:
    """Notes a module pytest collected."""
    session.modules[id(module)] = module


def line_of(session: Session, made: Registrable) -> int | None:
    """The line `made` was declared on, if it was declared while `session` was open."""
    declared = session.declared.get(made.key)
    return None if declared is None else declared.line


def collectable(session: Session, made: Registrable, module: dict[str, object], name: str) -> bool:
    """Whether `made`, found as the attribute `name` of the module whose globals are `module`,
    is collected there: only in the module it was declared in, under its own name. Notes it
    collected if so."""
    declared = session.declared.get(made.key)
    if declared is None or declared.module is not module or name != made.name:
        return False
    session.collected.add(made.key)
    return True


def _outside_tests(d: Declared, python_files: Sequence[str]) -> str | None:
    """The refusal of `d` if its module isn't a test module, which pytest never collects; a test
    module this session didn't collect is fine (it registers when collected)."""
    if any(fnmatch(Path(d.file).name, p) for p in python_files):
        return None
    patterns = ", ".join(python_files)
    return (
        f"{d.who}: `{d.made.name}` is declared in {d.file}, which isn't a test module "
        f"(python_files: {patterns}), so pytest never collects it: {TOP_LEVEL}"
    )


def _unbound(d: Declared) -> str:
    return (
        f"{d.who}: `{d.made.name}` (declared at {d.file}:{d.line}) wasn't collected: it isn't "
        "bound to its own name in its module (rebound, two of one name, bound under another "
        "name, or made in a loop or a comprehension): declare each once, at its module's top "
        "level, bound to its own name"
    )


def unfinished(session: Session, python_files: Sequence[str]) -> list[str]:
    """Ends the session's collection: every declaration in a module pytest collected was
    collected, and none was made in a module pytest never collects. The refusals, in order."""
    session.finished = True
    refusals: list[str] = []
    for d in session.declared.values():
        if d.made.key in session.collected:
            continue
        if session.modules.get(id(d.module)) is d.module:
            refusals.append(_unbound(d))
            continue
        outside = _outside_tests(d, python_files)
        if outside is not None:
            refusals.append(outside)
    return refusals
