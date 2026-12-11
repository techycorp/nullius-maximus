"""The one module that reads the environment (writer's call 12)."""

import json
import os

REAL_TIER = "NMAX_REAL"


def _env(name: str) -> str | None:
    return os.environ.get(name, "").strip() or None


def _exact(name: str) -> str | None:
    """`name`'s value as set, unstripped: where only exact values are accepted."""
    return os.environ.get(name)


def real_tier() -> bool:
    """Whether this session runs the real tier: `NMAX_REAL=1`."""
    return _exact(REAL_TIER) == "1"


def real_tier_refusal() -> str | None:
    """`NMAX_REAL` is unset, `""` (the fast tier only) or `"1"` (the real tier too); any other
    value is refused, so a typo can't silently drop the real tier."""
    value = _exact(REAL_TIER)
    if value is None or value in ("", "1"):
        return None
    return (
        f'nmax: {REAL_TIER} is {json.dumps(value, ensure_ascii=False)}; it must be unset, "" '
        '(the fast tier only) or "1" (the real tier too)'
    )


def under_pytest() -> bool:
    """Whether a pytest session is running in this process: pytest sets `PYTEST_VERSION` for a
    session's length (tests/trusted/test_claim_pytest_version_env.py)."""
    return _env("PYTEST_VERSION") is not None


def child_environment(**extra: str) -> dict[str, str]:
    """This process's environment with `extra` set, for a child process (the bins' pytest)."""
    return {**os.environ, **extra}
