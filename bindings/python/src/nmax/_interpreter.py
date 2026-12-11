"""nmax's import-time refusal of a Python above 3.14: pyo3 0.28.2 supports up to 3.14 and builds
a later Python with only a warning (writer's call 3). The 3.10 floor is `requires-python`'s,
enforced at install."""

HIGHEST = (3, 14)


def refusal(version: tuple[int, ...]) -> str | None:
    """Why nmax refuses to import on Python `version`, or None if it doesn't."""
    if version[:2] <= HIGHEST:
        return None
    shown = ".".join(str(part) for part in version)
    return f"nmax supports Python 3.10 to 3.14 (pyo3 0.28.2); this is {shown}"


def refuse_unsupported(version: tuple[int, ...]) -> None:
    refused = refusal(version)
    if refused is not None:
        raise ImportError(refused)
