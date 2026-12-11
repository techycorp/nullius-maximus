import os
from collections.abc import Generator
from typing import cast

import pytest
from beartype import BeartypeConf, BeartypeDecorPlace
from beartype.claw import beartype_package
from hypothesis import settings

# The modules that read the stack, and the public declarations that call them, stay out of the
# claw: its wrappers would be the first frame outside nmax (the plan's registration rule 1; the
# run handle's sites and the places read from tracebacks; strict mode's call sites).
STACK_READERS = (
    "nmax._api",
    "nmax._registration",
    "nmax._handle",
    "nmax._thrown",
    "nmax._strict",
)

beartype_package(
    "nmax",
    conf=BeartypeConf(
        claw_decor_place_func=BeartypeDecorPlace.FIRST,
        claw_skip_package_names=STACK_READERS,
    ),
)

# After the claw, so the plugin's nmax modules are clawed (pyproject.toml's addopts turn plugin
# autoload off, so nothing loads them first).
pytest_plugins = ("nmax.plugin",)

settings.register_profile("dev", max_examples=200)
settings.register_profile("ci", max_examples=2000)
settings.load_profile(os.getenv("HYPOTHESIS_PROFILE", "dev"))

# No test in this suite skips or xfails, and no module is skipped at collection. A pytest outcome
# that escapes `nmax.run_claim` would turn the test that ran it into a skip or an xfail, which
# pytest counts as a pass; so each one fails instead, naming what escaped. The one skip kept is
# nmax's own: an `nmax_assumption` item's report of its assumption (tests/test_assumptions.py),
# told from every other skip by identity (tests/integration/test_suite_guard.py).
REFUSED = "nmax's suite: no test here skips or xfails (tests/conftest.py); this one {what}: {why}"


def refused(report: pytest.TestReport | pytest.CollectReport, what: str, why: str) -> None:
    report.outcome = "failed"
    report.longrepr = REFUSED.format(what=what, why=why)


@pytest.hookimpl(wrapper=True)
def pytest_runtest_makereport(
    item: pytest.Item, call: pytest.CallInfo[None]
) -> Generator[None, pytest.TestReport, pytest.TestReport]:
    # Imported here: imported at the top, the plugin would load before `pytest_plugins` registers
    # it, too early for pytest to rewrite its asserts.
    from nmax.plugin import assumption_reported

    report = yield
    xfail = cast(object, getattr(report, "wasxfail", None))
    if xfail is not None:
        delattr(report, "wasxfail")
        refused(report, "xfailed" if report.skipped else "xpassed", str(xfail))
    elif report.skipped and not assumption_reported(item, call):
        refused(report, "skipped", str(report.longrepr))
    return report


@pytest.hookimpl(wrapper=True)
def pytest_make_collect_report(
    collector: pytest.Collector,
) -> Generator[None, pytest.CollectReport, pytest.CollectReport]:
    _ = collector
    report = yield
    if report.skipped:
        refused(report, "was skipped at collection", str(report.longrepr))
    return report
