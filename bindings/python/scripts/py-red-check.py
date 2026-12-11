"""The Python red corpus (the archive's python-wrapper plan, PY9), the counterpart of
scripts/negative-check's red.rs run and scripts/ts-red-check.mjs: each test a red/test_*.py file
names in an `expect:` line runs alone, in a child pytest on the corpus's own `pytest.ini`, and
must be the one test that ran, fail, and print every `expect:` line it names and none of its
`never:` lines; each `green:` test, run alone, must pass. The text searched is the report alone,
never the test's source: the test's failure text and the lines of the child's output that start
with "nmax: " (run names, on stderr, and the summary section's notes). Children run from the
corpus's parent directory, so places read `red/<file>:<line>`; in parallel, each killed after its
limit (a hang catch only), and its pytest must exit 1 (green: 0). Every claim a file declares
(each pytest collects with an `nmax_fast` or `nmax_real` item) must be named by one of
its lines, a case whose child's output holds a traceback or INTERNALERROR fails, and a
comment that looks like a line but doesn't parse is
refused, so no case drops silently. Every problem is reported, then the check exits 1 if there
was any.

Usage: py-red-check.py [DIR] [--timeout SECONDS]; DIR defaults to the crate's red/."""

import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
from collections.abc import Iterable
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, field
from functools import partial
from pathlib import Path
from typing import cast

CORPUS = Path(__file__).resolve().parent.parent / "red"
LINE = re.compile(r"^# (expect|never|green): (.*?)(?: \| (.*))?$")
# A comment whose first word ends in a colon and is followed by a test name: a line mistyped.
LOOKS = re.compile(r"^\s*#\s*\w+\s*:\s*\w+(?:::\w+)*\s*(?:\||$)")
TIER = re.compile(r"::nmax_(?:fast|real)$")
# A claim's item in `--collect-only -q`'s list: `<corpus>/<file>::<name>::nmax_<tier>`.
ITEM = re.compile(r"^[^/]+/(?P<file>[^/:]+)::(?P<name>[^:]+)::nmax_(?:fast|real)$")
REPORT_ENV = "NMAX_RED_REPORT"
# Loaded in each child with `-p`: one JSON line per test report.
REPORTER = f"""\
import json
import os


def pytest_runtest_logreport(report):
    with open(os.environ["{REPORT_ENV}"], "a") as f:
        f.write(json.dumps({{"nodeid": report.nodeid, "when": report.when,
                            "outcome": report.outcome, "text": report.longreprtext}}) + "\\n")
"""


@dataclass
class Case:
    name: str
    file: str
    expects: list[str] = field(default_factory=list[str])
    nevers: list[str] = field(default_factory=list[str])
    green: bool = False


@dataclass(frozen=True)
class Report:
    nodeid: str
    when: str
    outcome: str
    text: str


@dataclass(frozen=True)
class Ran:
    code: int | None
    output: str
    reports: list[Report]
    # A line of the output starting a traceback or pytest's INTERNALERROR: the session crashed.
    crashed: bool


@dataclass(frozen=True)
class Collected:
    """The corpus's collection: each claim (file, name) with an nmax_fast or nmax_real item,
    or why there is no list."""

    claims: list[tuple[str, str]]
    problem: str | None


def _malformed(kind: str, text: str | None, where: str, line: str) -> str | None:
    if kind == "green" and text is not None:
        return f'{where}: a green: line takes no text: "{line}"'
    if kind != "green" and not text:
        return (
            f'{where}: {"an" if kind == "expect" else "a"} {kind}: line needs " | <text>": "{line}"'
        )
    return None


def corpus(path: Path) -> tuple[list[Case], list[str]]:
    """Each named test's file, `expect:` and `never:` lines, and whether it is the green control;
    and the malformed lines."""
    cases: dict[str, Case] = {}
    malformed: list[str] = []
    for file in sorted(path.glob("test_*.py")):
        for number, line in enumerate(file.read_text().splitlines(), 1):
            m = LINE.match(line)
            if m is None:
                if LOOKS.match(line):
                    malformed.append(
                        f"{file.name}:{number}: looks like an expect:, never: or green: line, "
                        + f'and is not one: "{line}"'
                    )
                continue
            kind, name, text = cast(tuple[str, str, str | None], m.groups())
            problem = _malformed(kind, text, f"{file.name}:{number}", line)
            if problem is not None:
                malformed.append(problem)
                continue
            case = cases.setdefault(name, Case(name, file.name))
            if case.file != file.name:
                malformed.append(f"{name}: named in {case.file} and {file.name}")
            elif kind == "green":
                case.green = True
            else:
                (case.expects if kind == "expect" else case.nevers).append(cast(str, text))
    return list(cases.values()), malformed


def unchecked(cases: list[Case], claims: list[tuple[str, str]]) -> list[str]:
    """Each collected claim (file, name) no line names."""
    checked = {(c.file, TIER.sub("", c.name)) for c in cases}
    return [
        f"{file}::{name}: a claim no expect: or green: line checks"
        for file, name in claims
        if (file, name) not in checked
    ]


def _child_env(report: Path, plugins: Path) -> dict[str, str]:
    """Ours without pytest's variables or `NMAX_REAL`; both tiers registered, as `--features
    red,real` does for red.rs; the reporter importable."""
    kept = {k: v for k, v in os.environ.items() if not k.startswith("PYTEST_") and k != "NMAX_REAL"}
    path = os.pathsep.join(p for p in (str(plugins), kept.get("PYTHONPATH", "")) if p)
    return kept | {
        "PYTEST_DISABLE_PLUGIN_AUTOLOAD": "1",
        "NMAX_REAL": "1",
        "NO_COLOR": "1",
        "PYTHONPATH": path,
        REPORT_ENV: str(report),
    }


def _reports(path: Path) -> list[Report]:
    if not path.exists():
        return []
    lines = path.read_text().splitlines()
    return [Report(**cast(dict[str, str], json.loads(line))) for line in lines]


def _crashed(stream: str) -> bool:
    return any(
        line.startswith(("Traceback (most recent call last):", "INTERNALERROR"))
        for line in stream.splitlines()
    )


def run_alone(case: Case, path: Path, plugins: Path, limit: float) -> Ran:
    """`case` alone in a child pytest: its exit code (`None` if killed), output and reports."""
    with tempfile.TemporaryDirectory(prefix="nmax-red-") as tmp:
        report = Path(tmp) / "reports.jsonl"
        target = f"{path.name}/{case.file}::{case.name}"
        try:
            child = _pytest(path, plugins, report, limit, target)
        except subprocess.TimeoutExpired:
            return Ran(None, "", [], crashed=False)
        crashed = _crashed(child.stdout) or _crashed(child.stderr)
        return Ran(child.returncode, child.stdout + child.stderr, _reports(report), crashed)


def _pytest(
    path: Path, plugins: Path, report: Path, limit: float, *args: str
) -> subprocess.CompletedProcess[str]:
    """A child pytest on the corpus's own config, from its parent directory."""
    return subprocess.run(
        [
            *(sys.executable, "-m", "pytest"),
            *("-c", str(path / "pytest.ini"), "--rootdir", str(path.parent)),
            *("-p", "nmax", "-p", "nmax_red_report", "-p", "no:cacheprovider"),
            *args,
        ],
        cwd=path.parent,
        env=_child_env(report, plugins),
        capture_output=True,
        text=True,
        timeout=limit,
    )


def collect(path: Path, plugins: Path, limit: float) -> Collected:
    """The claims pytest collects in the whole corpus, as the cases' children run it, so every
    form nmax accepts (an alias of `nmax.claim`, a loop) counts."""
    with tempfile.TemporaryDirectory(prefix="nmax-red-") as tmp:
        report = Path(tmp) / "reports.jsonl"
        try:
            child = _pytest(path, plugins, report, limit, "--collect-only", "-q", path.name)
        except subprocess.TimeoutExpired:
            return Collected([], f"{path.name}: collecting still running after {limit:g} s, killed")
    if child.returncode != 0:
        output = child.stdout + child.stderr
        return Collected([], f"{path.name}: collecting exited {child.returncode}:\n{output}")
    found = (ITEM.match(line) for line in child.stdout.splitlines())
    claims = dict.fromkeys((m["file"], m["name"]) for m in found if m is not None)
    if not claims:
        # A listing whose format no line matches would leave every claim unchecked, silently.
        listing = "`<corpus>/<file>::<name>::nmax_fast`"
        return Collected([], f"{path.name}: pytest's collection lists no claim ({listing})")
    return Collected(list(claims), None)


def judge(case: Case, ran: Ran, path: Path, limit: float) -> list[str]:
    """The problems with `case`'s run: none when it failed (or, green, passed) as its lines say
    and its pytest then exited 1 (green: 0)."""
    if ran.code is None:
        return [f"{case.name}: still running after {limit:g} s, killed"]
    calls = [r for r in ran.reports if r.when == "call" and r.outcome in ("passed", "failed")]
    nodeid = f"{path.name}/{case.file}::{case.name}"
    if len(calls) != 1 or calls[0].nodeid != nodeid:
        names = ", ".join(r.nodeid for r in calls)
        return [f"{case.name}: {len(calls)} tests ran ({names}), wanted it alone"]
    want = "passed" if case.green else "failed"
    if calls[0].outcome != want:
        return [f"{case.name}: {calls[0].outcome}, wanted {want}"]
    code = 0 if case.green else 1
    if ran.code != code:
        return [f"{case.name}: pytest exited {ran.code}, wanted {code}"]
    if ran.crashed:
        return [f"{case.name}: pytest crashed: a traceback or INTERNALERROR in its output"]
    said = [line for line in ran.output.splitlines() if line.startswith("nmax: ")]
    text = "\n".join([calls[0].text, *said])
    return [
        *(f'{case.name}: lacks "{line}"' for line in case.expects if line not in text),
        *(f'{case.name}: says "{line}"' for line in case.nevers if line in text),
    ]


def shape(cases: list[Case], path: Path) -> list[str]:
    reds = [c for c in cases if not c.green]
    return [
        *([f"{path.name} names no red case"] if not reds else []),
        *([f"{path.name} names no green case"] if all(not c.green for c in cases) else []),
        *(
            f"{c.name}: green, with expect or never lines"
            for c in cases
            if c.green and (c.expects or c.nevers)
        ),
        *(f"{c.name}: never lines and no expect line" for c in reds if not c.expects),
    ]


def run_all(cases: list[Case], path: Path, limit: float) -> tuple[Collected, list[Ran]]:
    width = max(1, min(8, (os.cpu_count() or 2) - 1))
    with tempfile.TemporaryDirectory(prefix="nmax-red-plugins-") as plugins:
        _ = (Path(plugins) / "nmax_red_report.py").write_text(REPORTER)
        with ThreadPoolExecutor(max_workers=width) as pool:
            collected = pool.submit(collect, path, Path(plugins), limit)
            alone = partial(run_alone, path=path, plugins=Path(plugins), limit=limit)
            ran = list(pool.map(alone, cases))
            return collected.result(), ran


def report(problems: Iterable[str], failed_output: Iterable[str]) -> None:
    for problem in problems:
        print(problem)
    for output in failed_output:
        print(output)


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="the Python red corpus")
    _ = parser.add_argument("dir", nargs="?", type=Path, default=CORPUS)
    _ = parser.add_argument("--timeout", type=float, default=60.0)
    options = parser.parse_args(argv)
    path = cast(Path, options.dir).resolve()
    limit = cast(float, options.timeout)
    cases, malformed = corpus(path)
    collected, ran = run_all(cases, path, limit)
    judged = [judge(c, r, path, limit) for c, r in zip(cases, ran, strict=True)]
    problems = [
        *malformed,
        *shape(cases, path),
        *([collected.problem] if collected.problem is not None else []),
        *unchecked(cases, collected.claims),
        *(p for found in judged for p in found),
    ]
    if problems:
        outputs = [
            f"--- {c.name} ---\n{r.output}" for c, r, j in zip(cases, ran, judged, strict=True) if j
        ]
        report(problems, outputs)
        return 1
    reds = sum(1 for c in cases if not c.green)
    print(f"py-red: ok ({reds} red cases failed as expected, the green control passed)")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
