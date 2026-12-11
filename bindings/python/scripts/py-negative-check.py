"""The type-level negative cases (the archive's python-wrapper plan, writer's call 17):
negative/cf_*.py checked together by basedpyright as one program against the package's types.
Each case file must carry exactly one error, at its `expect-at` line and column, of its
`expect-rule`, with its `expect-text` in the message. Any other diagnostic in a case, except the
untyped-decorator warning a failed overload brings on the error's line, and any diagnostic in
another file (negative/support.py, the sources) fails the check. Every problem is reported, then
the check exits 1 if there was any. As scripts/ts-negative-check.mjs."""

import json
import re
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import cast

ROOT = Path(__file__).resolve().parent.parent
CASES = ROOT / "negative"
FOLLOWS_A_FAILED_OVERLOAD = "reportUntypedFunctionDecorator"


@dataclass(frozen=True)
class Diagnostic:
    file: Path
    line: int
    column: int
    rule: str
    severity: str
    text: str

    @property
    def at(self) -> str:
        return f"{self.line}:{self.column}"


@dataclass(frozen=True)
class Expected:
    at: str
    rule: str
    text: str


def diagnostics(output: str) -> list[Diagnostic]:
    """basedpyright's `--outputjson` diagnostics, the message's non-breaking spaces made plain."""
    found = cast(list[dict[str, object]], json.loads(output)["generalDiagnostics"])
    return [_diagnostic(d) for d in found]


def _diagnostic(d: dict[str, object]) -> Diagnostic:
    span = cast(dict[str, dict[str, int]], d.get("range", {}))
    start = span.get("start", {})
    return Diagnostic(
        file=Path(cast(str, d["file"])),
        line=start.get("line", -1) + 1,
        column=start.get("character", -1) + 1,
        rule=cast(str, d.get("rule", "")),
        severity=cast(str, d["severity"]),
        text=cast(str, d["message"]).replace("\xa0", " "),
    )


def expected(source: str) -> Expected | None:
    found = [
        re.search(rf"^# {key}: (.*)$", source, re.MULTILINE)
        for key in ("expect-at", "expect-rule", "expect-text")
    ]
    match found:
        case [re.Match() as at, re.Match() as rule, re.Match() as text]:
            return Expected(at.group(1), rule.group(1), text.group(1))
        case _:
            return None


def mismatches(name: str, error: Diagnostic, want: Expected) -> list[str]:
    checks = [
        (error.at == want.at, f"the error is at {error.at}, not {want.at}: {error.text}"),
        (error.rule == want.rule, f"{error.rule}, not {want.rule}: {error.text}"),
        (want.text in error.text, f'lacks "{want.text}": {error.text}'),
    ]
    return [f"{name}: {problem}" for ok, problem in checks if not ok]


def case_problems(case: Path, found: list[Diagnostic]) -> list[str]:
    """What is wrong with one case: its header, its one error, anything else it raised."""
    want = expected(case.read_text())
    if want is None:
        return [f"{case.name}: no expect-at, expect-rule or expect-text"]
    errors = [d for d in found if d.file == case and d.severity == "error"]
    if len(errors) != 1:
        return [f"{case.name}: {len(errors)} errors, wanted 1"]
    error = errors[0]
    extra = [
        d
        for d in found
        if d.file == case
        and d is not error
        and not (d.rule == FOLLOWS_A_FAILED_OVERLOAD and d.line == error.line)
    ]
    return mismatches(case.name, error, want) + [
        f"{case.name}: also {d.severity} at {d.at}, {d.rule}: {d.text}" for d in extra
    ]


def problems(cases: list[Path], found: list[Diagnostic]) -> list[str]:
    if not cases:
        return ["no case in negative/"]
    outside = [
        f"outside the cases: {d.file}:{d.at} {d.severity} {d.rule}: {d.text}"
        for d in found
        if d.file not in cases
    ]
    return [p for case in cases for p in case_problems(case, found)] + outside


def basedpyright() -> str:
    """basedpyright's JSON over negative/, with the project's configuration."""
    run = subprocess.run(
        [Path(sys.executable).parent / "basedpyright", "--outputjson", "negative"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=False,
    )
    return run.stdout


def main() -> int:
    cases = sorted(CASES.glob("cf_*.py"))
    found = problems(cases, diagnostics(basedpyright()))
    for problem in found:
        print(f"py-negative: {problem}", file=sys.stderr)
    if found:
        return 1
    print(f"py-negative: {len(cases)} type-level cases, each refused as expected")
    return 0


if __name__ == "__main__":
    sys.exit(main())
