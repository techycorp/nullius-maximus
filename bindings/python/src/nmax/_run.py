"""The run handle's type, as a claim's body takes it (writer's call 8); `_handle.Handle` is
the runner's."""

from __future__ import annotations

from contextlib import AbstractContextManager
from types import TracebackType
from typing import Protocol, runtime_checkable


@runtime_checkable
class ClauseOutcome(Protocol):
    """A clause's outcome, read after its `with` block: whether it passed."""

    @property
    def passed(self) -> bool: ...


@runtime_checkable
class ClauseBlock(Protocol):
    """`with t.clause("K") as k:`. Its `__exit__` returns `bool`: an assertion failure in the
    block is suppressed, so type checkers treat the code after it as reachable."""

    def __enter__(self) -> ClauseOutcome: ...

    def __exit__(
        self, kind: type[BaseException] | None, e: BaseException | None, tb: TracebackType | None
    ) -> bool: ...


class Run(Protocol):
    """A claim's run: `with t.clause("K") as k: …` for a named clause, `with t.asserting(): …`
    for a claim's one implicit clause."""

    def clause(self, name: str) -> ClauseBlock: ...

    def asserting(self) -> AbstractContextManager[None]: ...
