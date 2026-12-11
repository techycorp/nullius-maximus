"""Strict mode on `responses` (the plan's "Strict mode on `responses`", PY8), per entry point, in
process: outside a stand-in's factory, registering a stub through each of `responses`' entry
points raises `nmax.StrictModeError` with the core's text, naming the line that called it, and
registers nothing; inside a stand-in's factory (and an own-code stand-in's) the same call
installs the stub, and `requests` gets its body. Each entry point on a `RequestsMock` of each
registry `responses` ships, and as the module-level function bound to the default mock."""

from collections.abc import Callable, Iterator
from dataclasses import dataclass
from pathlib import Path
from types import ModuleType
from typing import TypedDict

import pytest
import requests
import responses
from responses.registries import FirstMatchRegistry, OrderedRegistry
from strict_refusals import refused  # pyright: ignore[reportImplicitRelativeImport]

import nmax

FILE = "tests/integration/test_strict_entry_points.py"
URL = "http://geo.invalid/where"
BODY = "stubbed"
# Not a status a request to an unstubbed URL could get from `responses` (a ConnectionError).
STATUS = 203
OLD = "before the replace"

# What `_add_from_file` reads (responses' recorder's format).
YAML = f"""\
responses:
- response:
    method: GET
    url: {URL}
    body: {BODY}
    status: 203
    content_type: text/plain
    auto_calculate_content_length: false
"""

Target = responses.RequestsMock | ModuleType


class Stub(TypedDict):
    body: str
    status: int


STUB: Stub = {"body": BODY, "status": STATUS}


@dataclass(frozen=True)
class Entry:
    """An entry point: the HTTP method its stub answers, the call that registers the stub, on a
    line of its own (the refusal's site), and whether it needs a stub there first (`replace`)."""

    method: str
    register: Callable[[Target, Path], object]
    first: bool = False


def _callback(_: object) -> tuple[int, dict[str, str], str]:
    return STATUS, {}, BODY


# fmt: off
ENTRIES: dict[str, Entry] = {
    "add": Entry("GET", lambda r, _: r.add("GET", URL, **STUB)),
    "add(Response)": Entry("GET", lambda r, _: r.add(responses.Response("GET", URL, **STUB))),
    "delete": Entry("DELETE", lambda r, _: r.delete(URL, **STUB)),
    "get": Entry("GET", lambda r, _: r.get(URL, **STUB)),
    "head": Entry("HEAD", lambda r, _: r.head(URL, status=STATUS)),
    "options": Entry("OPTIONS", lambda r, _: r.options(URL, **STUB)),
    "patch": Entry("PATCH", lambda r, _: r.patch(URL, **STUB)),
    "post": Entry("POST", lambda r, _: r.post(URL, **STUB)),
    "put": Entry("PUT", lambda r, _: r.put(URL, **STUB)),
    "add_callback": Entry("GET", lambda r, _: r.add_callback("GET", URL, callback=_callback)),
    "upsert, adding": Entry("GET", lambda r, _: r.upsert("GET", URL, **STUB)),
    "upsert, replacing": Entry("GET", lambda r, _: r.upsert("GET", URL, **STUB), first=True),
    "replace": Entry("GET", lambda r, _: r.replace("GET", URL, **STUB), first=True),
    "_add_from_file": Entry("GET", lambda r, yaml: r._add_from_file(yaml)),  # pyright: ignore[reportPrivateUsage]
}
# fmt: on

NAMES = [pytest.param(name, id=name) for name in ENTRIES]
REGISTRIES = {"FirstMatchRegistry": FirstMatchRegistry, "OrderedRegistry": OrderedRegistry}
REGISTRY_NAMES = [pytest.param(name, id=name) for name in REGISTRIES]
KINDS = [pytest.param(kind, id=kind) for kind in ("stand_in", "own_code_stand_in")]


def refusal(entry: Entry) -> str:
    site = f"{FILE}:{entry.register.__code__.co_firstlineno}"
    return (
        f"nmax: strict mode refused a responses stub registered at {site}, outside a stand-in's "
        "factory: install it in a stand-in's factory (`@nmax.stand_in`), or an own-code "
        "stand-in's (`@nmax.own_code_stand_in`) for our own code"
    )


# Its values are whatever a test's factory yields.
GEO: nmax.Subject[object] = nmax.subject(
    about="toy:geo over HTTP", real=lambda: URL, unreachable=lambda: URL
)


@pytest.fixture
def yaml(tmp_path: Path) -> Path:
    path = tmp_path / "responses.yaml"
    _ = path.write_text(YAML)
    return path


@pytest.fixture(autouse=True)
def default_mock_reset() -> Iterator[None]:
    yield
    responses.mock.stop(allow_assert=False)
    responses.mock.reset()


def mock_of(registry: str) -> responses.RequestsMock:
    return responses.RequestsMock(
        assert_all_requests_are_fired=False, registry=REGISTRIES[registry]
    )


def first_stub(target: Target, entry: Entry) -> None:
    """`replace` needs a stub to replace: one registered inside an own-code stand-in's factory."""
    if not entry.first:
        return

    @nmax.own_code_stand_in
    def old() -> None:
        _ = target.add(entry.method, URL, body=OLD)

    with old.use():
        pass


def registered(target: Target) -> list[responses.BaseResponse]:
    return list(target.registered())


def assert_unchanged(
    after: list[responses.BaseResponse], before: list[responses.BaseResponse]
) -> None:
    assert len(after) == len(before)
    assert all(a is b for a, b in zip(after, before, strict=True))


@pytest.mark.parametrize("registry", REGISTRY_NAMES)
@pytest.mark.parametrize("name", NAMES)
def test_a_stub_outside_a_factory_must_be_refused_naming_its_line(
    name: str, registry: str, yaml: Path
) -> None:
    entry = ENTRIES[name]
    mock = mock_of(registry)
    first_stub(mock, entry)
    before = registered(mock)
    with refused() as refusal_raised:
        _ = entry.register(mock, yaml)
    assert str(refusal_raised.value) == refusal(entry)
    assert_unchanged(registered(mock), before)


@pytest.mark.parametrize("name", NAMES)
def test_a_module_level_stub_outside_a_factory_must_be_refused_naming_its_line(
    name: str, yaml: Path
) -> None:
    entry = ENTRIES[name]
    first_stub(responses, entry)
    before = registered(responses)
    with refused() as refusal_raised:
        _ = entry.register(responses, yaml)
    assert str(refusal_raised.value) == refusal(entry)
    assert_unchanged(registered(responses), before)


def assert_stubbed(method: str) -> None:
    answer = requests.request(method, URL, timeout=5)
    assert answer.status_code == STATUS
    assert answer.text == ("" if method == "HEAD" else BODY)


def factory_of(
    kind: str, stubbed: Callable[[], Iterator[object]]
) -> nmax.StandIn[object] | nmax.OwnCodeStandIn[object]:
    return nmax.stand_in(GEO)(stubbed) if kind == "stand_in" else nmax.own_code_stand_in(stubbed)


@pytest.mark.parametrize("kind", KINDS)
@pytest.mark.parametrize("registry", REGISTRY_NAMES)
@pytest.mark.parametrize("name", NAMES)
def test_a_stub_inside_a_factory_must_install(
    name: str, registry: str, kind: str, yaml: Path
) -> None:
    entry = ENTRIES[name]

    def stubbed() -> Iterator[object]:
        with mock_of(registry) as mock:
            first_stub(mock, entry)
            _ = entry.register(mock, yaml)
            yield mock

    with factory_of(kind, stubbed).use() as mock:
        assert isinstance(mock, responses.RequestsMock)
        assert len(mock.registered()) == 1
        assert_stubbed(entry.method)


@pytest.mark.parametrize("kind", KINDS)
@pytest.mark.parametrize("name", NAMES)
def test_a_module_level_stub_inside_a_factory_must_install(
    name: str, kind: str, yaml: Path
) -> None:
    entry = ENTRIES[name]

    def stubbed() -> Iterator[object]:
        responses.start()
        first_stub(responses, entry)
        _ = entry.register(responses, yaml)
        yield None
        responses.stop()

    with factory_of(kind, stubbed).use():
        assert len(responses.registered()) == 1
        assert_stubbed(entry.method)
