"""Strict mode's allowance (S1 c, S4 a; the plan's "Strict mode on `responses`"): open while nmax
runs a stand-in's, an own-code stand-in's or the subject's `unreachable` factory, up to its first
`yield`; a hooked library's stub registered anywhere else is refused.

A context variable holding a grant that `allowing` closes when the factory returns: a context
copied in the factory (an asyncio task, `loop.call_soon`, `contextvars.copy_context`, a thread
that inherits its starter's context) holds the same grant, so it reads closed once the factory
has returned. A thread that doesn't inherit the context never sees it open."""

from __future__ import annotations

from collections.abc import Generator
from contextlib import AbstractContextManager, contextmanager
from contextvars import ContextVar
from dataclasses import dataclass


@dataclass
class _Grant:
    """Mutable on purpose: closing it reaches every context copied while it was open."""

    open: bool


_ALLOWED: ContextVar[_Grant | None] = ContextVar("nmax_stubs_allowed", default=None)


def allowed() -> bool:
    grant = _ALLOWED.get()
    return grant is not None and grant.open


@contextmanager
def _set(value: bool) -> Generator[None, None, None]:
    grant = _Grant(open=value)
    token = _ALLOWED.set(grant)
    try:
        yield
    finally:
        grant.open = False
        _ALLOWED.reset(token)


def allowing() -> AbstractContextManager[None]:
    """Stubs may be registered in the block: a factory runs there."""
    return _set(True)


def forbidding() -> AbstractContextManager[None]:
    """Stubs are refused in the block, whatever encloses it (the self-test's refusals)."""
    return _set(False)
