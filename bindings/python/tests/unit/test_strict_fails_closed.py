"""Strict mode's once-a-session check fails closed: a check that raises (not returns) refuses
that import and every later one, so a caller that swallowed the first error never gets an
unchecked `responses`."""

import types
from collections.abc import Iterator

import pytest

from nmax import _strict
from nmax._errors import StrictModeError


@pytest.fixture
def raising_check() -> Iterator[None]:
    """The session's check and its once-a-session state, set aside while a check that raises
    stands in, then put back."""
    state = _strict.STATE
    saved = (state.check, state.checked, state.refusal)

    def boom(_package: types.ModuleType) -> str | None:
        raise RuntimeError("the inventory broke")

    state.check, state.checked, state.refusal = boom, False, None
    yield
    state.check, state.checked, state.refusal = saved


@pytest.mark.usefixtures("raising_check")
def test_a_check_that_raises_must_refuse_every_later_import() -> None:
    package = types.ModuleType("responses")
    with pytest.raises(RuntimeError):
        _strict._checked(package)  # pyright: ignore[reportPrivateUsage]
    with pytest.raises(StrictModeError):
        _strict._checked(package)  # pyright: ignore[reportPrivateUsage]
