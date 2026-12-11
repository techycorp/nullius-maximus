"""`nmax-real-guard [--] [pytest args]` (the plan's "Ratchet and real-tier guard"; product.md
§5's guard): runs the real tier and fails unless every real-tier item it lists ran. With
`NMAX_REAL=1`, `pytest --collect-only <args>` must list a `::nmax_real` item; then `pytest
<args>` runs, its output shown as it comes, and nmax's `--nmax-outcomes` records each `nmax_real`
item's call outcome, each of which must be passed or failed, and each collector skipped at
collection, of which there must be none. The listing alone isn't enough: an item a hook skips is
listed, skipped, and the run exits 0; a module skipped at collection is missing from the listing
and the run alike. A red run exits with pytest's own code (1 when a signal killed it); the
guard's own refusals exit 1."""

from __future__ import annotations

import sys
from dataclasses import dataclass
from pathlib import Path

from nmax import _config
from nmax._listing import (
    Refused,
    exit_code,
    exited,
    judge_real_run,
    parse_args,
    read_outcomes,
    real_tests,
)
from nmax._pytest_cli import list_tests, read_if_there, run_pytest, stoppable, temp_file

REAL = {_config.REAL_TIER: "1"}
NONE_LISTED = "pytest lists no real-tier test (`<file>::<claim>::nmax_real`) with these arguments"


@dataclass(frozen=True)
class Red:
    """The real tier ran red: the guard exits with pytest's own code."""

    code: int


def _listed(args: tuple[str, ...], cwd: Path) -> list[str] | Refused:
    ids = list_tests(args, cwd, **REAL)
    if isinstance(ids, Refused):
        return ids
    real = real_tests(ids)
    return real if real else Refused(NONE_LISTED)


def _ran(args: tuple[str, ...], cwd: Path, listed: list[str]) -> int | Red | Refused:
    with temp_file("outcomes.json") as out:
        run = run_pytest([*args, f"--nmax-outcomes={out}"], cwd, capture=False, **REAL)
        if run.code != 0:
            return Red(run.code)
        text = read_if_there(out)
        if text is None:
            return Refused(f"pytest wrote no outcomes to {out}: is nmax's plugin loaded?")
        outcomes = text if isinstance(text, Refused) else read_outcomes(text)
        return outcomes if isinstance(outcomes, Refused) else judge_real_run(listed, outcomes)


def verdict(argv: list[str], cwd: Path) -> int | Red | Refused:
    """How many listed real-tier items ran, a red run, or why the guard refused."""
    args = parse_args(argv, False)
    if isinstance(args, Refused):
        return args
    listed = _listed(args.pytest, cwd)
    return listed if isinstance(listed, Refused) else _ran(args.pytest, cwd, listed)


def main() -> int:
    return stoppable("nmax-real-guard", _main)


def _main() -> int:
    match verdict(sys.argv[1:], Path.cwd()):
        case Refused(message):
            _ = sys.stderr.write(f"nmax-real-guard: {message}\n")
            return 1
        case Red(code):
            _ = sys.stderr.write(f"nmax-real-guard: the real tier is red (pytest {exited(code)})\n")
            return exit_code(code)
        case ran:
            tests = "test" if ran == 1 else "tests"
            _ = sys.stdout.write(f"nmax-real-guard: ok ({ran} real-tier {tests} ran)\n")
            return 0
