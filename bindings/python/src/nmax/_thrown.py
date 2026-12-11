"""The texts made in Python about a raised exception (the plan's "Texts made in Python"): its
cause, whether it is an assertion failure (writer's call 9), pytest's outcomes inside a run
(writer's call 10), and places and backtraces read from tracebacks and the stack. Everything
else in a report is the core's.

pytest's classes are read from `sys.modules`, never imported: `nmax.run_claim` runs without
pytest (writer's call 7), and an exception can only be one of pytest's once pytest is imported.
This module reads frames, so it stays out of the gate's beartype claw (tests/conftest.py)."""

from __future__ import annotations

import inspect
import os
import sys
from collections.abc import Iterator
from types import FrameType, ModuleType, TracebackType
from typing import cast


def _outcomes() -> ModuleType | None:
    return sys.modules.get("_pytest.outcomes")


def _is(e: BaseException, name: str) -> bool:
    """Whether `e` is an instance of pytest's outcome class `name`, if pytest is imported."""
    outcomes = _outcomes()
    cls: object = getattr(outcomes, name, None)
    return isinstance(cls, type) and isinstance(e, cls)


def ends_session(e: BaseException) -> bool:
    """What a run never catches: `pytest.exit`, `KeyboardInterrupt`, `SystemExit`."""
    return isinstance(e, KeyboardInterrupt | SystemExit) or _is(e, "Exit")


def is_assertion_failure(e: BaseException) -> bool:
    """Writer's call 9: an `AssertionError` (any subclass), or a `pytest.fail.Exception` that
    isn't a `pytest.xfail.Exception` (tests/trusted/test_claim_pytest_outcomes.py)."""
    return isinstance(e, AssertionError) or (_is(e, "Failed") and not _is(e, "XFailed"))


def cause_of(e: BaseException) -> str:
    """`TypeName: message`, the name alone for an empty message, `repr` when `str` raises."""
    name = type(e).__name__
    try:
        message = str(e)
    except Exception:
        try:
            message = repr(e)
        except Exception:
            message = "an exception that can't be shown"
    return name if message == "" else f"{name}: {message}"


def outcome_of(e: BaseException) -> str | None:
    """Writer's call 10: the cause of `pytest.skip`, `pytest.importorskip` or `pytest.xfail`
    inside a run, which errors it; `None` for anything else."""
    if _is(e, "XFailed"):
        return f"pytest.xfail inside a run: nmax runs can't be xfailed ({cause_of(e)})"
    if _is(e, "Skipped"):
        return f"pytest.skip inside a run: nmax runs can't be skipped ({cause_of(e)})"
    return None


def is_nmax(frame: FrameType) -> bool:
    name = frame.f_globals.get("__name__")
    return isinstance(name, str) and (name == "nmax" or name.startswith("nmax."))


def _tracebackhide(frame: FrameType) -> object:
    """A frame's `__tracebackhide__`, its locals' before its globals', as pytest reads it. pytest
    calls a callable one with the exception's info to decide; nmax has no such info, so a
    callable counts as true and hides the frame."""
    if "__tracebackhide__" in frame.f_locals:
        return cast(object, frame.f_locals["__tracebackhide__"])
    return cast(object, frame.f_globals.get("__tracebackhide__", False))


def _hidden(frame: FrameType) -> bool:
    """nmax's frames, and those pytest and unittest hide from their own tracebacks
    (`__tracebackhide__`, `__unittest`)."""
    return is_nmax(frame) or bool(_tracebackhide(frame)) or "__unittest" in frame.f_globals


def shown(file: str) -> str:
    """A file as reports show it: relative to the working directory when inside it."""
    if not os.path.isabs(file):
        return file
    relative = os.path.relpath(file)
    return file if relative.startswith("..") else relative


def _frames(tb: TracebackType | None) -> Iterator[tuple[FrameType, int]]:
    """The traceback's frames, innermost first, without the hidden ones."""
    found: list[tuple[FrameType, int]] = []
    while tb is not None:
        found.append((tb.tb_frame, tb.tb_lineno))
        tb = tb.tb_next
    return ((f, line) for f, line in reversed(found) if not _hidden(f))


def place_of(e: BaseException) -> str | None:
    """Where `e` was raised: `file:line` of its innermost traceback frame that isn't hidden."""
    first = next(_frames(e.__traceback__), None)
    return None if first is None else f"{shown(first[0].f_code.co_filename)}:{first[1]}"


def backtrace_of(e: BaseException) -> str | None:
    """`e`'s frames outside nmax, innermost first, `at <function> (<file>:<line>)` each."""
    lines = [
        f"at {f.f_code.co_name} ({shown(f.f_code.co_filename)}:{line})"
        for f, line in _frames(e.__traceback__)
    ]
    return "\n".join(lines) if lines else None


def site_here() -> str | None:
    """An assertion's site: `file:line` of the first frame outside nmax on the stack."""
    frame = inspect.currentframe()
    while frame is not None and is_nmax(frame):
        frame = frame.f_back
    return None if frame is None else f"{shown(frame.f_code.co_filename)}:{frame.f_lineno}"
