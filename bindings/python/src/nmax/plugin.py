"""nmax's pytest plugin (the `pytest11` entry point `nmax`): collects each claim, source claim
and assumption in the module that declares it, as `<file>::<name>::nmax_fast` (and
`::nmax_real` under `NMAX_REAL=1`) or `::nmax_assumption`, and fails the session when one
declared in a collected module wasn't collected (`_registration`). An `nmax_fast` or `nmax_real`
item runs the claim's tier (`nmax.run_claim`) and fails with `NmaxRed`, its text the core's
alone; a claim's version note, a green real tier's block of runs (Q82 a), the fast tier's notes
and the site notes, passing or red, go to the summary section `nmax`. Strict mode on `responses`
(`_strict`) opens with the plugin, hooks `responses` before each test if nothing else did, and
fails a test, or the collection, in which a refusal was raised, caught or not. A bad
`NMAX_REAL`, skip and xfail marks on nmax items, a second run of one item, and xdist are refused
(writer's calls 10 and 12)."""

from __future__ import annotations

import json
import sys
from collections.abc import Generator
from typing import cast

import pytest
from _pytest._code.code import TerminalRepr, TracebackStyle

from nmax import _config, _core, _registration, _strict, _strict_check
from nmax._errors import NmaxRed, StrictModeError
from nmax._records import Assumption, Claim, SourceClaim
from nmax._runner import ClaimReport, Tier, run_claim
from nmax._source import SourceReport, run_source

Registrable = Claim[object] | Assumption | SourceClaim

REFUSED_MARKS = ("skip", "skipif", "xfail")
TIERS: dict[str, Tier] = {"nmax_fast": "fast", "nmax_real": "real"}
NO_XDIST = "which nmax doesn't support: run without `-n`, or with `-n 0`"

# Per session: each nmax item's first outcome by node ID (`None`: it passed), and the notes for
# the summary section.
FIRST_RUNS = pytest.StashKey[dict[str, str | None]]()
NOTES = pytest.StashKey[list[str]]()
# Per item: the skip an `nmax_assumption` item raised to report its assumption (Q61 a), kept so
# nmax's own skip is told from any other by identity (`assumption_reported`).
REPORTED = pytest.StashKey[BaseException]()


def pytest_addoption(parser: pytest.Parser, pluginmanager: pytest.PytestPluginManager) -> None:
    # Called when pytest registers the plugin, before conftest files load: a declaration made
    # from then on is kept for collection.
    _registration.open_session(pluginmanager)
    # Strict mode hooks `responses` from here on, before conftest files load (S1 c).
    _strict.open_session(_strict_check.check)
    group = parser.getgroup("nmax")
    group.addoption(
        "--nmax-list",
        metavar="PATH",
        help="write the collected node IDs to PATH as JSON (nmax-ratchet, nmax-real-guard)",
    )
    group.addoption(
        "--nmax-outcomes",
        metavar="PATH",
        help="write each nmax_real item's call outcome to PATH as JSON (nmax-real-guard)",
    )


def _xdist_refusal(config: pytest.Config) -> str | None:
    """xdist's `-n` above 0, or a session inside one of its workers. The attributes are a
    source claim (pytest-xdist v3.8.0's `src/xdist/plugin.py`, pinned quotes in the plan's "As
    built: PY5"); that a worker has `workerinput` by its `pytest_configure` is an assumption."""
    if hasattr(config, "workerinput"):
        return (
            f"nmax: this session is a pytest-xdist worker (`config.workerinput` is set), {NO_XDIST}"
        )
    processes = cast(object, getattr(config.option, "numprocesses", None))
    if processes:
        return f"nmax: pytest-xdist's `-n {processes}` runs tests in worker processes, {NO_XDIST}"
    return None


def pytest_configure(config: pytest.Config) -> None:
    refusal = _xdist_refusal(config) or _config.real_tier_refusal()
    if refusal is not None:
        raise pytest.UsageError(refusal)
    try:
        _strict.check_imported()
    except StrictModeError as e:
        raise pytest.UsageError(str(e)) from None
    config.addinivalue_line("markers", "nmax: a test nmax generates for a declaration")
    config.stash[FIRST_RUNS] = {}
    config.stash[NOTES] = []
    outcomes = _option(config, "nmax_outcomes")
    if outcomes is not None:
        _ = config.pluginmanager.register(RealOutcomes(outcomes), "nmax-outcomes")


def pytest_unconfigure(config: pytest.Config) -> None:
    _registration.close_session(config.pluginmanager)
    _strict.close_session()


@pytest.hookimpl(tryfirst=True)
def pytest_runtest_setup(item: pytest.Item) -> None:
    _ = item
    _strict.backstop()


def _session(config: pytest.Config) -> _registration.Session:
    session = _registration.session_of(config.pluginmanager)
    if session is None:
        raise pytest.UsageError("nmax: internal: the plugin has no open session")
    return session


class NmaxItem(pytest.Item):
    """A test nmax generates."""

    made: Registrable
    line: int
    """Its declaration's line, 1-based."""

    def runtest(self) -> None:  # pyright: ignore[reportImplicitOverride]
        if isinstance(self.made, Assumption):
            self._report(self.made)
        first_runs = self.config.stash[FIRST_RUNS]
        if self.nodeid in first_runs:
            raise NmaxRed(_rerun(self.nodeid, first_runs[self.nodeid]))
        first_runs[self.nodeid] = f"nmax: {self.nodeid} didn't finish"
        tier = TIERS.get(self.name)
        if tier is not None and isinstance(self.made, SourceClaim):
            self._source(run_source(self.made, tier, str(self.path.parent)), tier)
            return
        if tier is None or not isinstance(self.made, Claim):
            raise NotImplementedError(
                f"nmax: running {self.name} for `{self.made.name}` isn't built yet"
            )
        announced: list[str] = []
        report = run_claim(self.made, tier, announce=announced.append)
        self.config.stash[NOTES].extend(_notes(report, tier))
        first_runs[self.nodeid] = report.message
        if report.message is not None:
            # Shown under the failure's "Captured stderr call" (a passing test's is hidden).
            _ = sys.stderr.write("".join(f"{line}\n" for line in announced))
            raise NmaxRed(report.message)

    def _source(self, report: SourceReport, tier: Tier) -> None:
        """A source claim's tier, run: a green real tier's block in the summary section; red,
        the block on stderr (shown with the failure) and the red text."""
        self.config.stash[FIRST_RUNS][self.nodeid] = report.message
        if report.message is None:
            if tier == "real" and report.block:
                self.config.stash[NOTES].append(report.block)
            return
        if report.block:
            _ = sys.stderr.write(f"{report.block}\n")
        raise NmaxRed(report.message)

    def _report(self, a: Assumption) -> None:
        # No red to hide, so a rerun just reports again: not counted as a second run.
        report = _core.assumption_report(a.about, a.statement, a.context)
        self.config.stash[NOTES].append(report)
        skip = pytest.skip.Exception(report)
        self.stash[REPORTED] = skip
        raise skip

    def repr_failure(  # pyright: ignore[reportImplicitOverride]
        self,
        excinfo: pytest.ExceptionInfo[BaseException],
        style: TracebackStyle | None = None,
    ) -> str | TerminalRepr:
        if isinstance(excinfo.value, NmaxRed):
            return str(excinfo.value)
        return super().repr_failure(excinfo, style)

    def reportinfo(self) -> tuple[str, int | None, str]:  # pyright: ignore[reportImplicitOverride]
        # pytest's line is 0-based; a skip it places at the item needs one (a skip mark added
        # after collection's mark refusal crashed pytest without it).
        return str(self.path), self.line - 1, self.nodeid


def _outside_run(nodeid: str, report: pytest.TestReport) -> str | None:
    """Why a claim's item's report must fail: pytest skipped it, or xfailed its red, outside
    nmax's run (a hook's `pytest.skip`, or a skip, `skipif` or `xfail` mark a hook adds after
    collection's refusal); `None` when it didn't."""
    xfail = cast(object, getattr(report, "wasxfail", None))
    if xfail is not None and report.skipped:
        delattr(report, "wasxfail")
        return (
            f"nmax: {nodeid}: pytest xfailed it outside nmax's run (reason: {xfail}); nmax "
            f"items are never xfailed\n{report.longreprtext}"
        )
    if report.skipped:
        longrepr = report.longrepr
        reason = longrepr[2] if isinstance(longrepr, tuple) else report.longreprtext
        return (
            f"nmax: {nodeid}: its claim never ran: something skipped it outside nmax's run "
            f"({reason}); nmax items are never skipped"
        )
    return None


@pytest.hookimpl(wrapper=True, tryfirst=True)
def pytest_runtest_makereport(
    item: pytest.Item, call: pytest.CallInfo[None]
) -> Generator[None, pytest.TestReport, pytest.TestReport]:
    # Outermost, so it sees the report as pytest's skipping plugin leaves it. An assumption's
    # item is left alone: its skip is its report.
    _ = call
    report = yield
    refused = _strict.refusals_taken()
    if refused and not report.failed:
        # A skip or an xfail (pytest's `wasxfail`) hides a refusal as well as a catch does.
        report.outcome = "failed"
        report.longrepr = _caught(refused)
        if hasattr(report, "wasxfail"):
            delattr(report, "wasxfail")
    late = _strict.hooked_late(item.nodeid)
    if late is not None and not report.failed:
        report.outcome = "failed"
        report.longrepr = late
    if isinstance(item, NmaxItem) and not isinstance(item.made, Assumption):
        refusal = _outside_run(item.nodeid, report)
        if refusal is not None:
            report.outcome = "failed"
            report.longrepr = refusal
    return report


def _caught(refusals: list[str]) -> str:
    return "\n".join(
        [
            (
                "nmax: strict mode refused a stub in this test (or on a thread an earlier test "
                "started), and the test didn't fail on it: a refusal fails its test even when "
                "caught, skipped or expected to fail"
            ),
            *refusals,
        ]
    )


def _caught_collecting(refusals: list[str]) -> str:
    return "\n".join(
        [
            (
                "nmax: strict mode refused a stub while pytest collected the tests, and "
                "collection went on: a refusal fails the session even when caught"
            ),
            *refusals,
        ]
    )


def assumption_reported(item: pytest.Item, call: pytest.CallInfo[None]) -> bool:
    """Whether `call` is an `nmax_assumption` item's own report of its assumption: the skip nmax
    raised there, by identity, so no other skip (a hook's, a fixture's, one escaping a run) passes
    for it."""
    raised = call.excinfo.value if call.excinfo is not None else None
    return call.when == "call" and raised is not None and item.stash.get(REPORTED, None) is raised


def _notes(report: ClaimReport, tier: Tier) -> list[str]:
    """What a claim's run shows in the summary section: the version note, a green real tier's
    block of runs (a red one's is in its `NmaxRed`; the fast tier's would be noise in the gate),
    the fast tier's notes, the site notes."""
    version = [] if report.version_note is None else [report.version_note]
    block = [report.block] if tier == "real" and report.green and report.block else []
    return [*version, *block, *report.fast_tier_notes, *report.site_notes]


def _rerun(nodeid: str, first: str | None) -> str:
    said = "the first run passed" if first is None else f"the first run was red:\n{first}"
    return f"nmax: {nodeid} ran a second time: nmax items are never rerun; {said}"


class NmaxDeclaration(pytest.Collector):
    """A declaration, collected as the items it generates."""

    made: Registrable
    line: int

    def collect(self) -> list[pytest.Item]:  # pyright: ignore[reportImplicitOverride]
        if isinstance(self.made, Assumption):
            names = ["nmax_assumption"]
        else:
            names = ["nmax_fast", *(["nmax_real"] if _config.real_tier() else [])]
        return [_item(self, n) for n in names]


def _item(parent: NmaxDeclaration, name: str) -> NmaxItem:
    item = NmaxItem.from_parent(parent, name=name)  # pyright: ignore[reportUnknownMemberType]
    item.made = parent.made
    item.line = parent.line
    item.add_marker("nmax")
    return item


@pytest.hookimpl(tryfirst=True)
def pytest_pycollect_makeitem(
    collector: pytest.Module | pytest.Class, name: str, obj: object
) -> NmaxDeclaration | list[pytest.Item] | None:
    session = _session(collector.config)
    if isinstance(collector, pytest.Module):
        # pytest calls this hook for every attribute of a module it imported and collects, and
        # for none of a module it skipped (`--lf` reports one empty without importing it).
        _registration.module_collected(session, collector.module.__dict__)
    if not isinstance(obj, Claim | Assumption | SourceClaim):
        return None
    made = cast(Registrable, obj)
    if isinstance(collector, pytest.Module) and _registration.collectable(
        session, made, collector.module.__dict__, name
    ):
        declaration = NmaxDeclaration.from_parent(collector, name=name)  # pyright: ignore[reportUnknownMemberType]
        declaration.made = made
        # Collected means declared in this session (`collectable`), so the line is known.
        declaration.line = _registration.line_of(session, made) or 1
        return declaration
    # Imported or aliased here: collected only in its own module, under its own name.
    return []


def pytest_collection_finish(session: pytest.Session) -> None:
    config = session.config
    python_files = cast(list[str], config.getini("python_files"))
    refusals = _registration.unfinished(_session(config), python_files)
    refused = _strict.refusals_taken()
    if refused:
        refusals.append(_caught_collecting(refused))
    if refusals:
        raise pytest.UsageError("\n".join(refusals))
    path = _option(config, "nmax_list")
    if path is not None:
        _write_json(path, [i.nodeid for i in session.items])


def _option(config: pytest.Config, name: str) -> str | None:
    return cast(str | None, config.getoption(name))


def _write_json(path: str, value: object) -> None:
    with open(path, "w", encoding="utf-8") as f:
        json.dump(value, f)


class RealOutcomes:
    """`--nmax-outcomes`: each collected `nmax_real` item's call outcome as finally reported, and
    each collector skipped at collection (a module-level `pytest.importorskip`) with its reason,
    written when the session ends, however it ends. An item with no call report (skipped in its
    setup, deselected, never reached) has no entry: `nmax-real-guard` reads it as unrun."""

    def __init__(self, path: str) -> None:
        self.path: str = path
        self.real: frozenset[str] = frozenset()
        self.outcomes: dict[str, str] = {}
        self.skipped: dict[str, str] = {}

    def pytest_collectreport(self, report: pytest.CollectReport) -> None:
        if report.skipped:
            longrepr = report.longrepr
            reason = longrepr[2] if isinstance(longrepr, tuple) else report.longreprtext
            self.skipped[report.nodeid] = reason

    def pytest_collection_finish(self, session: pytest.Session) -> None:
        self.real = frozenset(
            i.nodeid for i in session.items if isinstance(i, NmaxItem) and i.name == "nmax_real"
        )

    def pytest_runtest_logreport(self, report: pytest.TestReport) -> None:
        if report.when == "call" and report.nodeid in self.real:
            self.outcomes[report.nodeid] = report.outcome

    def pytest_sessionfinish(self) -> None:
        _write_json(self.path, {"ran": self.outcomes, "skipped": self.skipped})


def _marks(item: NmaxItem) -> list[str]:
    """The skip and xfail marks on an nmax item, from any level, its claim's body included."""
    body = getattr(item.made, "body", None)
    on_body = cast(list[pytest.Mark], getattr(body, "pytestmark", []))
    names = [m.name for m in item.iter_markers()] + [m.name for m in on_body]
    return [name for name in REFUSED_MARKS if name in names]


@pytest.hookimpl(trylast=True)
def pytest_collection_modifyitems(items: list[pytest.Item]) -> None:
    refusals = [
        (
            f"nmax: {item.nodeid} carries pytest's `{mark}` mark: nmax items are never skipped "
            "or xfailed; remove the mark"
        )
        for item in items
        if isinstance(item, NmaxItem)
        for mark in _marks(item)
    ]
    if refusals:
        raise pytest.UsageError("\n".join(refusals))


def pytest_terminal_summary(
    terminalreporter: pytest.TerminalReporter, config: pytest.Config
) -> None:
    notes = config.stash.get(NOTES, None)
    if notes:
        terminalreporter.section("nmax")
        for note in notes:
            terminalreporter.write_line(note)
