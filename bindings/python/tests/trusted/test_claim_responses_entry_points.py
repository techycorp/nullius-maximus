# Claim:    In responses 0.26.3, every entry point that registers a stub (add with a method and
#           URL or with a Response, delete, get, head, options, patch, post, put, add_callback,
#           upsert adding and replacing, replace, _add_from_file), called on a RequestsMock with
#           FirstMatchRegistry or with OrderedRegistry, or as the module-level function bound to
#           the default mock, registers one stub, which reaches the mock's registered stubs
#           only through FirstMatchRegistry.add or FirstMatchRegistry.replace.
# Scope:    in process, in the gate's pytest session (nmax's plugin loaded; its hook on those two
#           methods replaced for each case by `monkeypatch`). The two methods are recorders that
#           do 0.26.3's list operations themselves (append; replace the first equal stub, else
#           ValueError), so the claim is the entry points' routing, not the registry's own
#           methods. No request is sent.
# Relied on by: nmax._strict's hook on FirstMatchRegistry.add and .replace, the one point where
#           strict mode refuses every entry point (the plan's "Strict mode on `responses`"); the
#           self-test's positive control relies on each entry point registering a stub.
# Fails if: (only through) an entry point writes the registered list without calling add or
#           replace (a later release's `self._registry.registered.append(...)`), or OrderedRegistry
#           overrides add without calling FirstMatchRegistry's: the new stub is one no recorded
#           call passed. Seen red, on that assertion, with each entry point, and then
#           OrderedRegistry.add, patched in this test to append to the list itself. (registers
#           one stub) an entry point that registers nothing: seen red, on the count, with each
#           entry point patched to a no-op.
#           Not modelled: OrderedRegistry.find's re-add after a mismatch (it calls `self.add`; a
#           source claim, and nmax's exemption is tested in test_strict_allowance.py); the
#           recorder (`responses._recorder`) adding what it records (not an entry point that
#           registers a stub; a recording is refused like any stub, a §8 row).
# Control:  a positive claim; a setup whose recorders never ran fails the "only through"
#           assertion, as its red worlds show.

from collections.abc import Callable, Iterator
from dataclasses import dataclass
from pathlib import Path
from types import ModuleType

import pytest
import responses
from responses import BaseResponse
from responses.registries import FirstMatchRegistry, OrderedRegistry

from nmax._allowance import allowing

URL = "http://geo.invalid/where"
YAML = f"""\
responses:
- response:
    method: GET
    url: {URL}
    body: stubbed
    status: 200
    content_type: text/plain
    auto_calculate_content_length: false
"""

Target = responses.RequestsMock | ModuleType


def _callback(_: object) -> tuple[int, dict[str, str], str]:
    return 200, {}, "stubbed"


@dataclass(frozen=True)
class Entry:
    register: Callable[[Target, Path], object]
    replaces: bool = False


ENTRIES: dict[str, Entry] = {
    "add": Entry(lambda r, _: r.add("GET", URL)),
    "add(Response)": Entry(lambda r, _: r.add(responses.Response("GET", URL))),
    "delete": Entry(lambda r, _: r.delete(URL)),
    "get": Entry(lambda r, _: r.get(URL)),
    "head": Entry(lambda r, _: r.head(URL)),
    "options": Entry(lambda r, _: r.options(URL)),
    "patch": Entry(lambda r, _: r.patch(URL)),
    "post": Entry(lambda r, _: r.post(URL)),
    "put": Entry(lambda r, _: r.put(URL)),
    "add_callback": Entry(lambda r, _: r.add_callback("GET", URL, callback=_callback)),
    "upsert, adding": Entry(lambda r, _: r.upsert("GET", URL)),
    "upsert, replacing": Entry(lambda r, _: r.upsert("GET", URL), replaces=True),
    "replace": Entry(lambda r, _: r.replace("GET", URL), replaces=True),
    "_add_from_file": Entry(lambda r, yaml: r._add_from_file(yaml)),  # pyright: ignore[reportPrivateUsage]
}
TARGETS = ["FirstMatchRegistry", "OrderedRegistry", "the default mock"]

CASES = [
    pytest.param(entry, target, id=f"{entry}-{target}") for entry in ENTRIES for target in TARGETS
]


@dataclass(frozen=True)
class Recorded:
    method: str
    response: BaseResponse


@pytest.fixture
def recorded(monkeypatch: pytest.MonkeyPatch) -> list[Recorded]:
    """FirstMatchRegistry.add and .replace as recorders doing 0.26.3's list operations."""
    calls: list[Recorded] = []

    def add(self: FirstMatchRegistry, response: BaseResponse) -> BaseResponse:
        calls.append(Recorded("add", response))
        self.registered.append(response)
        return response

    def replace(self: FirstMatchRegistry, response: BaseResponse) -> BaseResponse:
        calls.append(Recorded("replace", response))
        try:
            index = self.registered.index(response)
        except ValueError:
            raise ValueError(f"Response is not registered for URL {response.url}") from None
        self.registered[index] = response
        return response

    monkeypatch.setattr(FirstMatchRegistry, "add", add)
    monkeypatch.setattr(FirstMatchRegistry, "replace", replace)
    return calls


@pytest.fixture
def yaml(tmp_path: Path) -> Path:
    path = tmp_path / "responses.yaml"
    _ = path.write_text(YAML)
    return path


@pytest.fixture
def default_mock() -> Iterator[None]:
    responses.mock.reset()
    yield
    responses.mock.reset()


def target_of(name: str) -> Target:
    registries = {"FirstMatchRegistry": FirstMatchRegistry, "OrderedRegistry": OrderedRegistry}
    if name == "the default mock":
        return responses
    return responses.RequestsMock(assert_all_requests_are_fired=False, registry=registries[name])


@pytest.mark.usefixtures("default_mock")
@pytest.mark.parametrize(("entry", "target"), CASES)
def test_every_entry_point_must_register_only_through_add_or_replace(
    entry: str, target: str, recorded: list[Recorded], yaml: Path
) -> None:
    mock = target_of(target)
    case = ENTRIES[entry]
    if case.replaces:
        # A stub to replace, added through nmax's allowance (the gate's hook is replaced by the
        # recorders by now; the allowance keeps this independent of which is in place).
        with allowing():
            _ = mock.add("GET", URL, body="before")
        recorded.clear()
    before = list(mock.registered())
    _ = case.register(mock, yaml)
    after = list(mock.registered())
    new = [a for a in after if not any(a is b for b in before)]
    # Registers one stub.
    assert len(new) == 1
    # Only through add or replace: the new stub is one a recorded call passed.
    assert any(r.response is new[0] for r in recorded)
