"""`nmax-ratchet [--file F] [--] [pytest args]` (the plan's "Ratchet and real-tier guard"): the
assumption ratchet for pytest, the counterpart of `nmax ratchet` and TS's bin. It lists the
consumer's tests with `pytest --collect-only <args>` and nmax's `--nmax-list`, and has the core
count each `::nmax_assumption` node ID once and judge the count against the count file
(`nmax-assumptions` beside the project's pyproject.toml, or `--file`); pytest runs at the
project's root, the nearest directory up holding a pyproject.toml. A session without nmax's
plugin fails: pytest refuses `--nmax-list` as an unknown option."""

from __future__ import annotations

import sys
from pathlib import Path

from nmax import _core
from nmax._listing import Args, Refused, parse_args, unique
from nmax._pytest_cli import list_tests, project_root, read_if_there, stoppable

COUNT_FILE = "nmax-assumptions"


def _count_file(args: Args, cwd: Path, root: Path) -> Path:
    return root / COUNT_FILE if args.file is None else cwd / args.file


def _counted(ids: list[str]) -> int | Refused:
    counted = _core.ratchet_count(unique(ids))
    return counted["count"] if counted["kind"] == "counted" else Refused(counted["message"])


def _judged(declared: int, file: Path) -> str | Refused:
    text = read_if_there(file)
    if isinstance(text, Refused):
        return text
    judged = _core.ratchet_judge(declared, file.name, text)
    return judged["line"] if judged["kind"] == "ok" else Refused(judged["message"])


def verdict(argv: list[str], cwd: Path) -> str | Refused:
    """The ratchet's ok line in `cwd`, or why not."""
    args = parse_args(argv, True)
    if isinstance(args, Refused):
        return args
    root = project_root(cwd)
    if isinstance(root, Refused):
        return root
    # The project's whole listing, as its count file is the project's: pytest runs at its root
    # (the arguments' paths are read from there), as TS's bin runs vitest at the package's.
    ids = list_tests(args.pytest, root)
    if isinstance(ids, Refused):
        return ids
    declared = _counted(ids)
    return (
        declared
        if isinstance(declared, Refused)
        else _judged(declared, _count_file(args, cwd, root))
    )


def main() -> int:
    return stoppable("nmax-ratchet", _main)


def _main() -> int:
    match verdict(sys.argv[1:], Path.cwd()):
        case Refused(message):
            _ = sys.stderr.write(f"nmax-ratchet: {message}\n")
            return 1
        case line:
            _ = sys.stdout.write(f"nmax-ratchet: {line}\n")
            return 0
