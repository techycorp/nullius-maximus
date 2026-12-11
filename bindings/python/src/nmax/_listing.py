"""What `nmax-ratchet` and `nmax-real-guard` read (the plan's "Ratchet and real-tier guard"; TS's
`listing.ts`), as pure functions: the bins' arguments, the plugin's listing (`--nmax-list`) and
outcomes (`--nmax-outcomes`) files, and the real tier's verdict. No I/O; fallible functions
return their value or a `Refused`."""

from __future__ import annotations

import json
import signal
from collections.abc import Iterable, Sequence
from dataclasses import dataclass
from typing import cast

REAL_TEST = "::nmax_real"


@dataclass(frozen=True)
class Refused:
    """Why a step refused."""

    message: str


@dataclass(frozen=True)
class Args:
    """A bin's arguments: the count file, if given, and pytest's own."""

    file: str | None
    pytest: tuple[str, ...]


@dataclass(frozen=True)
class Outcomes:
    """The plugin's outcomes file: each real-tier item's call outcome by node ID, and each
    module skipped at collection with its reason."""

    ran: dict[str, str]
    skipped: dict[str, str]


def parse_args(argv: Sequence[str], file: bool) -> Args | Refused:
    """`[--file F] [--] [pytest args]`, `--file` only where `file` is true: the bin's own leading
    options, then pytest's from the first argument that isn't the bin's own; a `--` there is
    dropped."""
    path: str | None = None
    i = 0
    while i < len(argv) and file and (argv[i] == "--file" or argv[i].startswith("--file=")):
        if argv[i] == "--file":
            path = argv[i + 1] if i + 1 < len(argv) else None
            i += 2
        else:
            path = argv[i].removeprefix("--file=")
            i += 1
        if not path:
            return Refused("--file needs a path")
    rest = tuple(argv[i:])
    return Args(path, rest[1:] if rest[:1] == ("--",) else rest)


def _json(text: str) -> object | Refused:
    try:
        return cast(object, json.loads(text))
    except ValueError:
        return Refused("isn't JSON")


def read_listing(text: str) -> list[str] | Refused:
    """The plugin's listing: the collected node IDs, a JSON list of strings."""
    found = _json(text)
    if isinstance(found, Refused):
        return Refused(f"nmax's listing {found.message}")
    if isinstance(found, list) and all(isinstance(i, str) for i in cast(list[object], found)):
        return cast(list[str], found)
    return Refused("nmax's listing isn't a list of node IDs")


def _texts(value: object) -> dict[str, str] | None:
    """`value` as a JSON object of strings, else `None`."""
    if isinstance(value, dict) and all(
        isinstance(v, str) for v in cast(dict[str, object], value).values()
    ):
        return cast(dict[str, str], value)
    return None


def read_outcomes(text: str) -> Outcomes | Refused:
    """The plugin's outcomes file: `{"ran": {node ID: outcome}, "skipped": {node ID: reason}}`."""
    found = _json(text)
    if isinstance(found, Refused):
        return Refused(f"nmax's outcomes {found.message}")
    fields = cast(dict[str, object], found) if isinstance(found, dict) else {}
    ran, skipped = _texts(fields.get("ran")), _texts(fields.get("skipped"))
    if ran is None or skipped is None:
        return Refused("nmax's outcomes isn't an object of outcomes")
    return Outcomes(ran, skipped)


def unique(ids: Iterable[str]) -> list[str]:
    """Each node ID once, sorted: a listing's count can't depend on its order (pytest-randomly's
    shuffle) or on repeats (`--keep-duplicates`)."""
    return sorted(set(ids))


def real_tests(ids: Iterable[str]) -> list[str]:
    """The listed `<file>::<claim>::nmax_real` items, each once."""
    return unique(i for i in ids if i.endswith(REAL_TEST))


def judge_real_run(listed: Sequence[str], outcomes: Outcomes) -> int | Refused:
    """The real tier's verdict on its run: every listed real-tier item must have passed or
    failed, so one skipped or left unrun can't hide behind a run that exits 0; and no module may
    be skipped at collection (a module-level `pytest.importorskip`), since that leaves its
    claims out of the listing and the run alike."""
    if outcomes.skipped:
        n = len(outcomes.skipped)
        modules = ", ".join(f"{m} ({why})" for m, why in sorted(outcomes.skipped.items()))
        was, it = ("module was", "it") if n == 1 else ("modules were", "them")
        return Refused(
            f"{n} {was} skipped at collection, so no real-tier test in {it} can be listed "
            + f"or run: {modules}"
        )
    unrun = [t for t in listed if outcomes.ran.get(t) not in ("passed", "failed")]
    if unrun:
        why = "deselected during the run, or left out when the session stopped early"
        return Refused(
            f"{len(unrun)} of {len(listed)} listed real-tier tests didn't run ({why}): "
            + ", ".join(unrun)
        )
    return len(listed)


def exited(code: int) -> str:
    """How a child process ended, from its return code: a negative one is the signal that
    killed it (`subprocess`'s convention), named as TS's bins name it."""
    return f"exited {code}" if code >= 0 else f"exited on {signal.Signals(-code).name}"


def exit_code(code: int) -> int:
    """The bin's exit code for a child's red exit: the child's own, or 1 when a signal ended it."""
    return code if code > 0 else 1


def tail(text: str, n: int) -> str:
    """The last `n` lines of `text`."""
    return "\n".join(text.rstrip().split("\n")[-n:])
