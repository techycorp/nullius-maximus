"""A stand-in's value outside a claim (writer's call 15): `with s.use() as v:`, running the
factory, and its teardown after (writer's call 11). `nmax.fixture(s)` and the child processes
are in test_stand_in_values_child.py."""

from collections.abc import Iterator

import pytest

import nmax

GEO = nmax.subject(about="toy:geocoder", real=lambda: "OK", unreachable=lambda: "down")

EVENTS: list[str] = []


@nmax.stand_in(GEO)
def plain_geo() -> str:
    return "OK"


@nmax.stand_in(GEO)
def torn_down_geo() -> Iterator[str]:
    EVENTS.append("made")
    yield "OK"
    EVENTS.append("torn down")


@nmax.stand_in(GEO)
def twice_geo() -> Iterator[str]:
    yield "OK"
    yield "again"


@nmax.stand_in(GEO)
def never_geo() -> Iterator[str]:
    yield from ()


@nmax.own_code_stand_in
def own_geo() -> Iterator[str]:
    EVENTS.append("own made")
    yield "own"
    EVENTS.append("own torn down")


def test_use_must_give_a_plain_factory_s_value() -> None:
    with plain_geo.use() as value:
        assert value == "OK"


def test_use_must_run_the_teardown_after_the_block() -> None:
    EVENTS.clear()
    with torn_down_geo.use() as value:
        EVENTS.append(f"used {value}")
    assert EVENTS == ["made", "used OK", "torn down"]


def test_use_must_run_the_teardown_when_the_block_raises() -> None:
    EVENTS.clear()
    with pytest.raises(KeyError), torn_down_geo.use():
        raise KeyError("in the block")
    assert EVENTS == ["made", "torn down"]


def test_use_must_run_an_own_code_stand_in_s_factory_and_teardown() -> None:
    EVENTS.clear()
    with own_geo.use() as value:
        EVENTS.append(f"used {value}")
    assert EVENTS == ["own made", "used own", "own torn down"]


def test_use_must_refuse_a_factory_that_yields_twice() -> None:
    with pytest.raises(Exception) as raised, twice_geo.use():
        pass
    assert type(raised.value) is RuntimeError
    assert str(raised.value) == (
        "nmax: the factory `twice_geo` yielded twice: a factory yields its value once"
    )


def test_use_must_refuse_a_generator_factory_that_never_yields() -> None:
    with pytest.raises(Exception) as raised, never_geo.use():
        pass
    assert type(raised.value) is RuntimeError
    assert str(raised.value) == (
        "nmax: the factory `never_geo` returned without yielding: a generator factory yields "
        "its value once"
    )
