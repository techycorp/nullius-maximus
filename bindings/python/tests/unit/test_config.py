"""`NMAX_REAL` (writer's call 12): unset, `""` or `"1"`; any other value is refused, naming it, so
a typo can't silently drop the real tier."""

import pytest

from nmax import _config

ACCEPTED = [
    pytest.param(None, False, id="unset"),
    pytest.param("", False, id="empty"),
    pytest.param("1", True, id="one"),
]


@pytest.mark.parametrize(("value", "real"), ACCEPTED)
def test_nmax_real_unset_empty_or_1_must_be_accepted(
    monkeypatch: pytest.MonkeyPatch, value: str | None, real: bool
) -> None:
    if value is None:
        monkeypatch.delenv("NMAX_REAL", raising=False)
    else:
        monkeypatch.setenv("NMAX_REAL", value)
    assert _config.real_tier_refusal() is None
    assert _config.real_tier() is real


REFUSED = [
    pytest.param("yes", '"yes"', id="yes"),
    pytest.param("0", '"0"', id="zero"),
    pytest.param(" 1", '" 1"', id="padded"),
    pytest.param("true", '"true"', id="true"),
]


@pytest.mark.parametrize(("value", "shown"), REFUSED)
def test_any_other_nmax_real_must_be_refused_naming_it(
    monkeypatch: pytest.MonkeyPatch, value: str, shown: str
) -> None:
    monkeypatch.setenv("NMAX_REAL", value)
    assert _config.real_tier_refusal() == (
        f'nmax: NMAX_REAL is {shown}; it must be unset, "" (the fast tier only) or "1" (the real '
        "tier too)"
    )
    assert _config.real_tier() is False
