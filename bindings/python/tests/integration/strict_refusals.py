"""nmax's own tests that expect strict mode's refusals: each refusal they catch is taken from
strict mode's record, so the plugin doesn't fail them as a caught refusal, and the record is
asserted to hold exactly what was raised. Shared by the in-process strict-mode test modules."""

from collections.abc import Generator
from contextlib import contextmanager

import pytest

from nmax import StrictModeError, _strict


@contextmanager
def refused() -> Generator[pytest.ExceptionInfo[StrictModeError], None, None]:
    """`pytest.raises(StrictModeError)`, its refusal then taken from the record."""
    with pytest.raises(StrictModeError) as info:
        yield info
    assert _strict.refusals_taken() == [str(info.value)]


def taken(*expected: str) -> None:
    """The record holds exactly `expected`, refusals raised and caught elsewhere (a thread, a
    claim's run), and is cleared."""
    found = _strict.refusals_taken()
    assert found == list(expected), (len(found), len(expected))
