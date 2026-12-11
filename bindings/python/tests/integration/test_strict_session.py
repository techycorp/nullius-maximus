"""Strict mode on `responses` in a session (the plan's "Strict mode on `responses`", PY8), through
child pytests on fixture projects: an ordinary test stubbing through `@responses.activate` and
`responses.add` fails with the refusal, and a fixture's stub errors its test, while the same stub
in a stand-in's factory passes; `responses` imported before the plugin loads is hooked too, and a
stub it already holds fails the session; the inventory and the self-test fail the import of a
`responses` they don't cover (a copy, edited, shadowing the installed one: an unknown method,
module-level name or registry class, or an entry point around the hook), and every later import
too, and `pytest.importorskip` never turns that into a skip; a `responses` loaded past nmax's
finder is hooked and checked before each test; a refusal the test catches still fails it, and
one caught while collecting fails the session. The children load the plugin with `-p nmax`,
autoload off, as tests/integration/test_generated_fast.py's."""

import json
import os
import shutil
import subprocess
import sys
from collections.abc import Mapping
from pathlib import Path
from typing import cast
from xml.etree import ElementTree

import pytest
import responses

pytestmark = pytest.mark.child

INSTALLED = Path(responses.__file__).parent


def write(root: Path, files: Mapping[str, str]) -> None:
    for name, text in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        _ = path.write_text(text)


def pytest_child(
    root: Path, *args: str, path: Path | None = None, before: str | None = None
) -> subprocess.CompletedProcess[str]:
    """pytest in `root` with nmax's plugin, without the gate's pytest environment; `path` first on
    `sys.path`, and the plugin `before` loaded before nmax's, when given."""
    clean = {k: v for k, v in os.environ.items() if not k.startswith("PYTEST_")}
    extra = {} if path is None else {"PYTHONPATH": str(path)}
    return subprocess.run(
        [sys.executable, "-m", "pytest", *(["-p", before] if before else []), "-p", "nmax", *args],
        cwd=root,
        env=clean | extra | {"PYTEST_DISABLE_PLUGIN_AUTOLOAD": "1"},
        capture_output=True,
        text=True,
        timeout=60,
    )


def line_of(text: str, marker: str) -> int:
    """The 1-based line of `marker` in `text`, found exactly once."""
    lines = [i for i, line in enumerate(text.splitlines(), 1) if marker in line]
    assert len(lines) == 1, (marker, lines)
    return lines[0]


# Each report's node ID, phase, outcome and failure text, one JSON object a line.
REPORTS = """\
import json


def pytest_runtest_logreport(report):
    if report.when == "call" or report.outcome != "passed":
        with open("reports.jsonl", "a") as f:
            f.write(json.dumps({"nodeid": report.nodeid, "when": report.when,
                                "outcome": report.outcome, "text": report.longreprtext}) + "\\n")
"""


def reports(root: Path) -> dict[str, dict[str, str]]:
    path = root / "reports.jsonl"
    assert path.exists()
    found = [cast(dict[str, str], json.loads(line)) for line in path.read_text().splitlines()]
    return {r["nodeid"]: r for r in found}


def refusal(site: str) -> str:
    return (
        f"nmax: strict mode refused a responses stub registered at {site}, outside a stand-in's "
        "factory: install it in a stand-in's factory (`@nmax.stand_in`), or an own-code "
        "stand-in's (`@nmax.own_code_stand_in`) for our own code"
    )


ORDINARY = """\
import pytest
import requests
import responses

import nmax

URL = "http://geo.invalid/where"

GEO = nmax.subject(about="toy:geo over HTTP", real=lambda: URL, unreachable=lambda: URL)


@nmax.stand_in(GEO)
def stubbed_geo():
    with responses.RequestsMock() as mock:
        mock.get(URL, body="OK")
        yield URL


geo = nmax.fixture(stubbed_geo)


@pytest.fixture
def stubbing_fixture():
    responses.add(responses.GET, URL, body="OK")  # the fixture's stub


@responses.activate
def test_stray_stub():
    responses.add(responses.GET, URL, body="OK")  # the stray stub
    assert requests.get(URL).text == "OK"


def test_fixture_stub(stubbing_fixture):
    assert requests.get(URL).text == "OK"


def test_stand_in_stub(geo):
    assert requests.get(geo).text == "OK"
"""


def test_an_ordinary_tests_stub_must_fail_it_and_a_stand_ins_must_pass(tmp_path: Path) -> None:
    write(tmp_path, {"conftest.py": REPORTS, "test_geo.py": ORDINARY})
    child = pytest_child(tmp_path)
    assert child.returncode == 1, child.stdout + child.stderr
    found = reports(tmp_path)
    stray = found["test_geo.py::test_stray_stub"]
    assert (stray["when"], stray["outcome"]) == ("call", "failed")
    site = f"test_geo.py:{line_of(ORDINARY, '# the stray stub')}"
    assert f"nmax._errors.StrictModeError: {refusal(site)}" in stray["text"]
    fixture = found["test_geo.py::test_fixture_stub"]
    assert (fixture["when"], fixture["outcome"]) == ("setup", "failed")
    marker = "# the fixture's stub"
    site = f"test_geo.py:{line_of(ORDINARY, marker)}"
    assert f"nmax._errors.StrictModeError: {refusal(site)}" in fixture["text"]
    # Control: the same stub, installed by a stand-in's factory.
    stand_in = found["test_geo.py::test_stand_in_stub"]
    assert (stand_in["when"], stand_in["outcome"]) == ("call", "passed")


CAUGHT = """\
import pytest
import requests
import responses

import nmax

URL = "http://geo.invalid/where"

GEO = nmax.subject(about="toy:geo over HTTP", real=lambda: URL, unreachable=lambda: URL)


@nmax.stand_in(GEO)
def down_geo():
    with responses.RequestsMock() as mock:
        mock.get(URL, body=requests.ConnectionError("down"))
        yield URL


geo = nmax.fixture(down_geo)


@pytest.fixture
def catching_fixture():
    try:
        responses.add(responses.GET, URL, body="OK")  # the fixture's caught stub
    except Exception:
        pass


def test_caught_stub():
    with responses.RequestsMock():
        try:
            responses.add(responses.GET, URL, body=requests.ConnectionError("down"))  # caught
        except Exception:
            pass
        # responses' own no-match error is a ConnectionError too: green without a stub.
        with pytest.raises(requests.ConnectionError):
            requests.get(URL)


def test_caught_in_fixture(catching_fixture):
    pass


def test_stand_in_stub(geo):
    with pytest.raises(requests.ConnectionError, match="down"):
        requests.get(geo)
"""


def caught(site: str) -> str:
    return (
        "nmax: strict mode refused a stub in this test (or on a thread an earlier test started), "
        "and the test didn't fail on it: a refusal fails its test even when caught, skipped or "
        f"expected to fail\n{refusal(site)}"
    )


def test_a_caught_refusal_must_fail_its_test(tmp_path: Path) -> None:
    write(tmp_path, {"conftest.py": REPORTS, "test_geo.py": CAUGHT})
    child = pytest_child(tmp_path)
    assert child.returncode == 1, child.stdout + child.stderr
    found = reports(tmp_path)
    call = found["test_geo.py::test_caught_stub"]
    assert (call["when"], call["outcome"]) == ("call", "failed")
    assert call["text"] == caught(f"test_geo.py:{line_of(CAUGHT, '# caught')}")
    setup = found["test_geo.py::test_caught_in_fixture"]
    assert (setup["when"], setup["outcome"]) == ("setup", "failed")
    marker = "# the fixture's caught stub"
    assert setup["text"] == caught(f"test_geo.py:{line_of(CAUGHT, marker)}")
    # Control: the same stub, installed by a stand-in's factory.
    stand_in = found["test_geo.py::test_stand_in_stub"]
    assert (stand_in["when"], stand_in["outcome"]) == ("call", "passed")


SKIPPED_OR_XFAILED = """\
import pytest
import responses

URL = "http://geo.invalid/where"


def test_caught_then_skipped():
    try:
        responses.RequestsMock().add(responses.GET, URL, body="OK")  # caught, then skipped
    except Exception:
        pytest.skip("no stub")


@pytest.mark.xfail(reason="the stub may not work")
def test_xfailed():
    responses.RequestsMock().add(responses.GET, URL, body="OK")  # in an xfail test
"""


def test_a_refusal_in_a_skipped_or_xfailed_test_must_fail_it(tmp_path: Path) -> None:
    write(tmp_path, {"conftest.py": REPORTS, "test_geo.py": SKIPPED_OR_XFAILED})
    child = pytest_child(tmp_path, "--junitxml=junit.xml")
    assert child.returncode == 1, child.stdout + child.stderr
    found = reports(tmp_path)
    skipped = found["test_geo.py::test_caught_then_skipped"]
    assert (skipped["when"], skipped["outcome"]) == ("call", "failed")
    marker = "# caught, then skipped"
    assert skipped["text"] == caught(f"test_geo.py:{line_of(SKIPPED_OR_XFAILED, marker)}")
    xfailed = found["test_geo.py::test_xfailed"]
    assert (xfailed["when"], xfailed["outcome"]) == ("call", "failed")
    marker = "# in an xfail test"
    assert xfailed["text"] == caught(f"test_geo.py:{line_of(SKIPPED_OR_XFAILED, marker)}")
    summary = child.stdout.strip().splitlines()[-1]
    assert summary.startswith("=") and " 2 failed in " in summary, summary
    # A CI reading JUnit XML sees two failures: pytest writes a failed report that still carries
    # `wasxfail` as skipped there.
    cases = ElementTree.parse(tmp_path / "junit.xml").getroot().iter("testcase")
    found_cases = {c.get("name"): [e.tag for e in c] for c in cases}
    assert found_cases == {"test_caught_then_skipped": ["failure"], "test_xfailed": ["failure"]}


CAUGHT_AT_IMPORT = """\
import responses

try:
    responses.add(responses.GET, "http://geo.invalid/where", body="OK")  # caught at import
except Exception:
    pass


def test_nothing():
    pass
"""


def test_a_refusal_caught_while_collecting_must_fail_the_session(tmp_path: Path) -> None:
    write(tmp_path, {"test_geo.py": CAUGHT_AT_IMPORT})
    child = pytest_child(tmp_path)
    assert child.returncode == 4, child.stdout + child.stderr
    site = f"test_geo.py:{line_of(CAUGHT_AT_IMPORT, '# caught at import')}"
    assert (
        "nmax: strict mode refused a stub while pytest collected the tests, and collection went "
        f"on: a refusal fails the session even when caught\n{refusal(site)}"
    ) in child.stderr


EARLY = """\
import responses
"""

EARLY_STUB = """\
import responses

responses.add(responses.GET, "http://geo.invalid/where", body="OK")
"""

STRAY = """\
import responses


def test_stray_stub():
    responses.add(responses.GET, "http://geo.invalid/where", body="OK")  # the stray stub
"""


def test_responses_imported_before_the_plugin_must_be_hooked(tmp_path: Path) -> None:
    write(tmp_path, {"early.py": EARLY, "test_geo.py": STRAY})
    child = pytest_child(tmp_path, path=tmp_path, before="early")
    assert child.returncode == 1, child.stdout + child.stderr
    site = f"test_geo.py:{line_of(STRAY, '# the stray stub')}"
    assert f"StrictModeError: {refusal(site)}" in child.stdout


def test_a_stub_registered_before_the_plugin_loaded_must_fail_the_session(tmp_path: Path) -> None:
    write(tmp_path, {"early.py": EARLY_STUB, "test_geo.py": STRAY})
    child = pytest_child(tmp_path, path=tmp_path, before="early")
    assert child.returncode == 4, child.stdout + child.stderr
    assert (
        "nmax: strict mode can't check responses 0.26.3: its default mock already holds 1 "
        "stub(s), registered before strict mode hooked it"
    ) in child.stderr


def edited_responses(root: Path, old: str, new: str, file: str = "__init__.py") -> Path:
    """A copy of the installed `responses` with `old` replaced by `new` once in `file`, in a
    directory to put first on `sys.path`."""
    copy = root / "shadow"
    _ = shutil.copytree(INSTALLED, copy / "responses")
    edited = copy / "responses" / file
    text = edited.read_text()
    assert text.count(old) == 1
    _ = edited.write_text(text.replace(old, new))
    return copy


# `add_callback` appending to the registry's list itself, around the hook point.
AROUND = (
    "        return self._registry.add(\n            CallbackResponse(",
    "        return self._registry.registered.append(\n            CallbackResponse(",
)

# A public method registering a stub around the hook point.
SNEAK = (
    '    def registered(self) -> List["BaseResponse"]:',
    (
        "    def sneak(self, url: str) -> None:\n"
        '        self._registry.registered.append(Response(method="GET", url=url, body="OK"))\n\n'
        '    def registered(self) -> List["BaseResponse"]:'
    ),
)

THROUGH_CALLBACK = """\
import requests
import responses

URL = "http://geo.invalid/where"


@responses.activate
def test_stub_around_the_hook():
    responses.add_callback(responses.GET, URL, callback=lambda request: (200, {}, "OK"))
    assert requests.get(URL).text == "OK"
"""

THROUGH_SNEAK = """\
import requests
import responses

URL = "http://geo.invalid/where"


@responses.activate
def test_stub_around_the_hook():
    responses.mock.sneak(URL)
    assert requests.get(URL).text == "OK"
"""


def test_the_self_test_must_fail_a_responses_whose_entry_point_bypasses_the_hook(
    tmp_path: Path,
) -> None:
    shadow = edited_responses(tmp_path, *AROUND)
    write(tmp_path, {"test_geo.py": THROUGH_CALLBACK})
    child = pytest_child(tmp_path, path=shadow)
    assert child.returncode == 2, child.stdout + child.stderr
    assert (
        "nmax: strict mode can't hook responses 0.26.3: `RequestsMock.add_callback` on a "
        "RequestsMock with FirstMatchRegistry registered a stub outside a stand-in's factory, "
        "and nmax didn't refuse it"
    ) in child.stdout


def test_the_inventory_must_fail_a_responses_with_a_member_it_doesnt_know(tmp_path: Path) -> None:
    shadow = edited_responses(tmp_path, *SNEAK)
    write(tmp_path, {"test_geo.py": THROUGH_SNEAK})
    child = pytest_child(tmp_path, path=shadow)
    assert child.returncode == 2, child.stdout + child.stderr
    assert (
        "nmax: responses 0.26.3 has `RequestsMock.sneak`, which nmax's strict mode doesn't "
        "cover; update nmax, or pin responses to a version it covers"
    ) in child.stdout


SWALLOWING = """\
try:
    import responses  # an optional import, as libraries write it
except Exception:
    pass
"""

STICKY_CASES = [
    # A conftest pytest loads before `pytest_configure`: the session is refused there.
    pytest.param("conftest.py", "test_geo.py", 4, id="initial-conftest"),
    # One it loads while collecting: the test module's own import fails.
    pytest.param("pkg/conftest.py", "pkg/test_geo.py", 2, id="collected-conftest"),
]


@pytest.mark.parametrize(("conftest", "module", "code"), STICKY_CASES)
def test_a_failed_check_must_fail_every_later_import_of_responses(
    tmp_path: Path, conftest: str, module: str, code: int
) -> None:
    shadow = edited_responses(tmp_path, *AROUND)
    write(tmp_path, {conftest: SWALLOWING, module: THROUGH_CALLBACK})
    child = pytest_child(tmp_path, path=shadow)
    assert child.returncode == code, child.stdout + child.stderr
    assert (
        "nmax: strict mode can't hook responses 0.26.3: `RequestsMock.add_callback` on a "
        "RequestsMock with FirstMatchRegistry registered a stub outside a stand-in's factory, "
        "and nmax didn't refuse it"
    ) in child.stdout + child.stderr


FOREIGN_FINDER = """\
import importlib.machinery
import sys


class Foreign:
    \"\"\"A finder ahead of nmax's, loading `responses` with the plain path loader.\"\"\"

    def find_spec(self, name, path, target=None):
        if name == "responses" or name.startswith("responses."):
            return importlib.machinery.PathFinder.find_spec(name, path)
        return None


sys.meta_path.insert(0, Foreign())
"""


def test_responses_loaded_past_nmaxs_finder_must_be_hooked_before_each_test(
    tmp_path: Path,
) -> None:
    write(tmp_path, {"conftest.py": REPORTS + FOREIGN_FINDER, "test_geo.py": STRAY})
    child = pytest_child(tmp_path)
    assert child.returncode == 1, child.stdout + child.stderr
    stray = reports(tmp_path)["test_geo.py::test_stray_stub"]
    assert (stray["when"], stray["outcome"]) == ("call", "failed")
    site = f"test_geo.py:{line_of(STRAY, '# the stray stub')}"
    assert f"StrictModeError: {refusal(site)}" in stray["text"]


IMPORTED_IN_THE_TEST = """\
def test_stray_stub():
    import responses

    responses.RequestsMock().add(responses.GET, "http://geo.invalid/where", body="OK")
"""


def test_responses_loaded_past_nmaxs_finder_during_a_test_must_fail_it(tmp_path: Path) -> None:
    write(tmp_path, {"conftest.py": REPORTS + FOREIGN_FINDER, "test_geo.py": IMPORTED_IN_THE_TEST})
    child = pytest_child(tmp_path)
    assert child.returncode == 1, child.stdout + child.stderr
    stray = reports(tmp_path)["test_geo.py::test_stray_stub"]
    assert (stray["when"], stray["outcome"]) == ("call", "failed")
    assert stray["text"] == (
        "nmax: responses was loaded during this test past strict mode's hook (a finder ahead of "
        "nmax's on `sys.meta_path`), so this test's stubs weren't refused; it is hooked from here "
        "on"
    )


REPLACED_IN_THE_TEST = """\
import pytest
import responses
import responses.registries


class Other(responses.registries.FirstMatchRegistry):
    pass


def test_replaced(monkeypatch):
    monkeypatch.setattr(responses.registries, "FirstMatchRegistry", Other)


def test_set_to_none(monkeypatch):
    monkeypatch.setattr(responses.registries, "FirstMatchRegistry", None)
"""


def test_a_registry_class_replaced_during_a_test_must_fail_it(tmp_path: Path) -> None:
    write(tmp_path, {"conftest.py": REPORTS, "test_geo.py": REPLACED_IN_THE_TEST})
    child = pytest_child(tmp_path)
    assert child.returncode == 1, child.stdout + child.stderr
    found = reports(tmp_path)
    replaced = found["test_geo.py::test_replaced"]
    assert (replaced["when"], replaced["outcome"]) == ("call", "failed")
    assert replaced["text"] == (
        "nmax: `responses.registries.FirstMatchRegistry` was replaced during this test, so this "
        "test's stubs weren't refused; the new class is hooked from here on"
    )
    to_none = found["test_geo.py::test_set_to_none"]
    assert (to_none["when"], to_none["outcome"]) == ("call", "failed")
    assert to_none["text"] == (
        "nmax: `responses.registries.FirstMatchRegistry` was replaced during this test with "
        "None, not a class, so strict mode couldn't hook it and this test's stubs weren't refused"
    )


REPLACED_FOR_GOOD = """\
import responses.registries


def test_sets_it_to_none():
    responses.registries.FirstMatchRegistry = None


def test_after():
    pass
"""


def test_a_registry_class_never_restored_must_name_the_test_that_replaced_it(
    tmp_path: Path,
) -> None:
    """Each later test still runs unhooked, so it fails, but naming the test that left it so."""
    write(tmp_path, {"conftest.py": REPORTS, "test_geo.py": REPLACED_FOR_GOOD})
    child = pytest_child(tmp_path)
    assert child.returncode == 1, child.stdout + child.stderr
    found = reports(tmp_path)
    replaced = found["test_geo.py::test_sets_it_to_none"]
    assert (replaced["when"], replaced["outcome"]) == ("call", "failed")
    assert replaced["text"] == (
        "nmax: `responses.registries.FirstMatchRegistry` was replaced during this test with "
        "None, not a class, so strict mode couldn't hook it and this test's stubs weren't refused"
    )
    after = found["test_geo.py::test_after"]
    assert (after["when"], after["outcome"]) == ("setup", "failed")
    assert after["text"] == (
        "nmax: `responses.registries.FirstMatchRegistry` is still None, not a class, as "
        "test_geo.py::test_sets_it_to_none left it, so strict mode couldn't hook it and this "
        "test's stubs weren't refused"
    )


REPLACED_TWICE = """\
import responses.registries


def test_first(monkeypatch):
    monkeypatch.setattr(responses.registries, "FirstMatchRegistry", None)


def test_between():
    pass


def test_second(monkeypatch):
    monkeypatch.setattr(responses.registries, "FirstMatchRegistry", None)
"""


def test_a_registry_class_replaced_and_restored_must_fail_each_test_that_replaces_it(
    tmp_path: Path,
) -> None:
    write(tmp_path, {"conftest.py": REPORTS, "test_geo.py": REPLACED_TWICE})
    child = pytest_child(tmp_path)
    assert child.returncode == 1, child.stdout + child.stderr
    found = reports(tmp_path)
    assert (found["test_geo.py::test_between"]["outcome"]) == "passed"
    for name in ("test_first", "test_second"):
        each = found[f"test_geo.py::{name}"]
        assert (each["when"], each["outcome"]) == ("call", "failed")
        assert each["text"] == (
            "nmax: `responses.registries.FirstMatchRegistry` was replaced during this test with "
            "None, not a class, so strict mode couldn't hook it and this test's stubs weren't "
            "refused"
        )


def test_responses_loaded_past_nmaxs_finder_must_be_checked_before_each_test(
    tmp_path: Path,
) -> None:
    shadow = edited_responses(tmp_path, *AROUND)
    write(tmp_path, {"conftest.py": REPORTS + FOREIGN_FINDER, "test_geo.py": THROUGH_CALLBACK})
    child = pytest_child(tmp_path, path=shadow)
    assert child.returncode == 1, child.stdout + child.stderr
    found = reports(tmp_path)["test_geo.py::test_stub_around_the_hook"]
    assert (found["when"], found["outcome"]) == ("setup", "failed")
    assert (
        "nmax: strict mode can't hook responses 0.26.3: `RequestsMock.add_callback` on a "
        "RequestsMock with FirstMatchRegistry registered a stub outside a stand-in's factory, "
        "and nmax didn't refuse it"
    ) in found["text"]


# A module-level function, exported, registering a stub around the hook point.
SNEAK_FUNCTION = (
    "__all__ = [",
    (
        "def sneak(url: str) -> None:\n"
        "    _default_mock._registry.registered.append(\n"
        '        Response(method="GET", url=url, body="OK")\n'
        "    )\n"
        "\n\n"
        '__all__ = [\n    "sneak",'
    ),
)

# A registry class that isn't a `FirstMatchRegistry`, its `add` its own.
SNEAK_REGISTRY = (
    "class OrderedRegistry(FirstMatchRegistry):",
    (
        "class SneakRegistry:\n"
        "    def __init__(self):\n"
        "        self.registered = []\n\n"
        "    def add(self, response):\n"
        "        self.registered.append(response)\n"
        "        return response\n\n\n"
        "class OrderedRegistry(FirstMatchRegistry):"
    ),
)

INVENTORY_CASES = [
    pytest.param(SNEAK_FUNCTION, "__init__.py", "`responses.sneak`, a module-level name", id="all"),
    pytest.param(
        SNEAK_REGISTRY, "registries.py", "`SneakRegistry`, a registry class", id="registry"
    ),
]


@pytest.mark.parametrize(("edit", "file", "unknown"), INVENTORY_CASES)
def test_the_inventory_must_fail_a_responses_with_a_name_it_doesnt_know(
    tmp_path: Path, edit: tuple[str, str], file: str, unknown: str
) -> None:
    shadow = edited_responses(tmp_path, *edit, file=file)
    write(tmp_path, {"test_geo.py": STRAY})
    child = pytest_child(tmp_path, path=shadow)
    assert child.returncode == 2, child.stdout + child.stderr
    assert (
        f"nmax: responses 0.26.3 has {unknown}, which nmax's strict mode doesn't cover; update "
        "nmax, or pin responses to a version it covers"
    ) in child.stdout


IMPORTORSKIP = """\
import pytest

responses = pytest.importorskip("responses", exc_type=ImportError)


def test_uses_responses():
    assert responses.mock is not None
"""


def test_a_failed_check_must_not_be_skipped_by_importorskip(tmp_path: Path) -> None:
    shadow = edited_responses(tmp_path, *AROUND)
    write(tmp_path, {"test_geo.py": IMPORTORSKIP})
    child = pytest_child(tmp_path, "-rs", path=shadow)
    assert child.returncode == 2, child.stdout + child.stderr
    assert "StrictModeError: nmax: strict mode can't hook responses 0.26.3" in child.stdout
    assert "skipped" not in child.stdout


IMPORTED_IN_A_FACTORY = """\
import nmax

URL = "http://geo.invalid/where"

GEO = nmax.subject(about="toy:geo over HTTP", real=lambda: URL, unreachable=lambda: URL)


@nmax.stand_in(GEO)
def stubbed_geo():
    import responses

    with responses.RequestsMock() as mock:
        mock.get(URL, body="OK")
        yield URL


geo = nmax.fixture(stubbed_geo)


def test_stand_in_stub(geo):
    import requests

    assert requests.get(geo).text == "OK"
"""


def test_responses_first_imported_in_a_factory_must_pass_its_check(tmp_path: Path) -> None:
    write(tmp_path, {"test_geo.py": IMPORTED_IN_A_FACTORY})
    child = pytest_child(tmp_path)
    assert child.returncode == 0, child.stdout + child.stderr
    assert "1 passed" in child.stdout
