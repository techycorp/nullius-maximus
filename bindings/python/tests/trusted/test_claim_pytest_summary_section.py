# Claim:    under pytest 9, a section a plugin writes from `pytest_terminal_summary` with
#           `terminalreporter.section(title)` and `write_line` shows its title and its lines after
#           the tests' progress and before the final stats line, under the default reporter and
#           under `-q`.
# Scope:    pytest 9.2.0, CPython 3.13.11; a child pytest on a fixture project whose conftest
#           writes the section, as nmax's plugin does; one passing test.
# Relied on by: the plugin's summary section `nmax` (bindings/python/src/nmax/plugin.py,
#           writer's call 14): pytest hides a passing test's output
#           (test_claim_pytest_passing_stderr.py), so a passing claim's fast-tier and site notes
#           are written there.
# Fails if: the section isn't shown under one of the two reporters (the `shown` assertion), or
#           shows outside the summary, before the tests' progress (the order assertion), where a
#           reader of a long run wouldn't look.
# Control:  the run passed its one test (exit 0, the progress line present).
#           Seen red (2026-12-09), each clause on its own assertion, the fixture's conftest
#           perturbed (a stand-in for pytest's ¬C): the section written from
#           `pytest_collection_finish`, a hook before the summary: shown before the progress, the
#           order assertion failed under both reporters. The title written as a plain line, not
#           a section ("shown"): the `shown` assertion failed under both. The section skipped
#           when `config.option.verbose` is below 0 ("under `-q`"): the title's lookup failed
#           under `-q` alone, the default reporter green.

from pathlib import Path

import pytest
from children import pytest_child, write  # pyright: ignore[reportImplicitRelativeImport]

pytestmark = pytest.mark.child

CONFTEST = """\
def pytest_terminal_summary(terminalreporter):
    terminalreporter.section("nmax-claim")
    terminalreporter.write_line("nmax-claim: the first note")
    terminalreporter.write_line("nmax-claim: the second note")
"""

TEST_MODULE = """\
def test_passes():
    pass
"""

REPORTERS = [pytest.param([], id="default"), pytest.param(["-q"], id="quiet")]


def index_of(lines: list[str], wanted: str) -> int:
    """The index of the one line containing `wanted`."""
    found = [i for i, line in enumerate(lines) if wanted in line]
    assert len(found) == 1, (wanted, lines)
    return found[0]


@pytest.mark.parametrize("args", REPORTERS)
def test_a_section_from_pytest_terminal_summary_must_show_after_the_progress_and_before_the_stats(
    tmp_path: Path, args: list[str]
) -> None:
    write(tmp_path, {"pytest.ini": "", "conftest.py": CONFTEST, "test_x.py": TEST_MODULE})
    child = pytest_child(tmp_path, *args)
    assert child.returncode == 0, child.stdout + child.stderr
    lines = child.stdout.splitlines()
    progress = index_of(lines, "[100%]")
    title = index_of(lines, " nmax-claim ")
    first = index_of(lines, "nmax-claim: the first note")
    second = index_of(lines, "nmax-claim: the second note")
    stats = index_of(lines, "1 passed")
    shown = (lines[title].startswith("="), lines[first], lines[second])
    assert shown == (True, "nmax-claim: the first note", "nmax-claim: the second note")
    assert progress < title < first < second < stats
