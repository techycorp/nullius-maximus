"""Strict mode's once-a-session check fails closed: a check that raises (not returns) refuses
that import and every later one, so a caller that swallowed the first error never gets an
unchecked `responses`."""

import types
from collections.abc import Iterator

import pytest

from nmax import _strict
from nmax._errors import StrictModeError


@pytest.fixture
def session() -> Iterator[None]:
    saved = _strict.STATE
    _strict.STATE = _strict.State()
    yield
    _strict.STATE = saved


@pytest.mark.usefixtures("session")
def test_a_check_that_raises_must_refuse_every_later_import() -> None:
    package = types.ModuleType("responses")

    def boom(_package: types.ModuleType) -> str | None:
        raise RuntimeError("the inventory broke")

    _strict.open_session(boom)
    try:
        with pytest.raises(RuntimeError):
            _strict._checked(package)  # pyright: ignore[reportPrivateUsage]
        with pytest.raises(StrictModeError):
            _strict._checked(package)  # pyright: ignore[reportPrivateUsage]
    finally:
        _strict.close_session()
