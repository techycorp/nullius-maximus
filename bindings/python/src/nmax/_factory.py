"""Running a factory (writer's call 11): a plain function gives the value; a generator function
yields it once, and the code after its `yield` is the teardown, as pytest's yield fixtures."""

from __future__ import annotations

import inspect
from collections.abc import Callable, Generator, Iterator
from contextlib import contextmanager
from typing import TypeVar, cast

from nmax._allowance import allowing

T = TypeVar("T")

Factory = Callable[[], T] | Callable[[], Iterator[T]]


def teardown(name: str, made: Iterator[object]) -> None:
    """Runs a generator factory's code after its `yield`; refuses a second `yield`."""
    try:
        _ = next(made)
    except StopIteration:
        return
    raise RuntimeError(f"nmax: the factory `{name}` yielded twice: a factory yields its value once")


def _never_yielded(name: str) -> str:
    return (
        f"nmax: the factory `{name}` returned without yielding: a generator factory yields its "
        "value once"
    )


def first(name: str, steps: Iterator[T]) -> T:
    """A generator factory's value: what it yields first."""
    try:
        return next(steps)
    except StopIteration:
        raise RuntimeError(_never_yielded(name)) from None


@contextmanager
def made(name: str, factory: Factory[T]) -> Generator[T, None, None]:
    """A stand-in's value for the `with` block, made under strict mode's allowance; its
    teardown, if any, runs when the block ends."""
    if not inspect.isgeneratorfunction(factory):
        with allowing():
            value = cast(T, factory())
        yield value
        return
    steps = cast(Iterator[T], factory())
    with allowing():
        value = first(name, steps)
    try:
        yield value
    finally:
        teardown(name, steps)
