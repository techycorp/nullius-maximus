"""nmax refuses to import on a Python above 3.14 (writer's call 3). The 3.10 floor is
`requires-python`'s, enforced at install, not here."""

import pytest
from hypothesis import assume, given
from hypothesis import strategies as st

from nmax._interpreter import refusal, refuse_unsupported

versions = st.tuples(
    st.integers(min_value=3, max_value=4),
    st.integers(min_value=0, max_value=30),
    st.integers(min_value=0, max_value=30),
)
patches = st.integers(min_value=0, max_value=30)


@given(versions, versions)
def test_refusal_must_refuse_every_later_python_once_it_refuses_one(
    version: tuple[int, int, int], later: tuple[int, int, int]
) -> None:
    _ = assume(version < later)
    if refusal(version) is not None:
        assert refusal(later) is not None


@given(versions, patches)
def test_refusal_must_not_depend_on_the_patch_number(
    version: tuple[int, int, int], patch: int
) -> None:
    other = (version[0], version[1], patch)
    assert (refusal(version) is None) == (refusal(other) is None)


@given(versions)
def test_every_refusal_must_name_the_python_and_the_supported_range(
    version: tuple[int, int, int],
) -> None:
    refused = refusal(version)
    _ = assume(refused is not None)
    shown = ".".join(str(part) for part in version)
    assert refused == f"nmax supports Python 3.10 to 3.14 (pyo3 0.28.2); this is {shown}"


@pytest.mark.parametrize(
    "version",
    [
        pytest.param((3, 10, 0), id="the-floor"),
        pytest.param((3, 13, 11), id="the-gate"),
        pytest.param((3, 14, 99), id="the-last-3-14"),
    ],
)
def test_refusal_must_accept_the_supported_pythons(version: tuple[int, int, int]) -> None:
    assert refusal(version) is None


def test_refusal_must_refuse_the_first_python_above_3_14() -> None:
    assert refusal((3, 15, 0)) is not None


def test_refuse_unsupported_must_raise_import_error_with_the_refusal() -> None:
    with pytest.raises(ImportError) as raised:
        refuse_unsupported((3, 15, 2))
    assert str(raised.value) == "nmax supports Python 3.10 to 3.14 (pyo3 0.28.2); this is 3.15.2"


def test_refuse_unsupported_must_return_on_a_supported_python() -> None:
    refuse_unsupported((3, 14, 0))
