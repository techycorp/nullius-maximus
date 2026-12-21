"""Strict mode's checks and import hook in process (the plan's "Strict mode on `responses`"): the
self-test names each way an entry point can fail it, on a `responses` package whose
`RequestsMock` misbehaves (a subclass of the real one, the rest of the package as installed); the
inventory names a registry class it doesn't know; the finder finds nothing when `responses`
isn't installed, and its loader answers as the one it wraps; opening a session twice hooks once,
and a session nested in this one (an in-process pytest) leaves it hooked when it ends.
tests/integration/test_strict_session.py checks the same end to end."""

import importlib.metadata
import sys
from collections.abc import Callable
from importlib.machinery import ModuleSpec
from pathlib import Path
from types import ModuleType
from typing import cast

import pytest
import responses
import responses.registries
from responses.registries import FirstMatchRegistry
from strict_refusals import refused  # pyright: ignore[reportImplicitRelativeImport]

from nmax import StrictModeError, _strict, _strict_check
from nmax._allowance import allowed

VERSION = "0.26.3"


def package_with(**overrides: object) -> ModuleType:
    """The installed `responses`, as a new module object with `overrides` set on it."""
    package = ModuleType("responses")
    vars(package).update(vars(responses))
    vars(package).update(overrides)
    return package


def self_tested(package: ModuleType) -> str | None:
    """The self-test's answer; what escapes it, as text, so a crash fails the assertion."""
    try:
        return _strict_check.self_test(package, VERSION)
    except Exception as e:
        return f"the self-test raised {e!r}"


def hook_failures(entry: str, why: str) -> str:
    return "\n".join(
        (
            f"nmax: strict mode can't hook responses {VERSION}: `RequestsMock.{entry}` on a "
            f"RequestsMock with {registry} {why}"
        )
        for registry in ("FirstMatchRegistry", "OrderedRegistry")
    )


# Each a RequestsMock with one entry point misbehaving, as a later `responses` might.


class RaisingOutside(responses.RequestsMock):
    def delete(self, url: str) -> object:  # pyright: ignore[reportImplicitOverride]
        raise RuntimeError("down")


class RaisingInside(responses.RequestsMock):
    def head(self, url: str) -> object:  # pyright: ignore[reportImplicitOverride]
        if allowed():
            raise RuntimeError("inside")
        return self.add("HEAD", url)


class InstallingNothing(responses.RequestsMock):
    def options(self, url: str) -> object:  # pyright: ignore[reportImplicitOverride]
        return None if allowed() else self.add("OPTIONS", url)


class ChangingWhenRefused(responses.RequestsMock):
    def post(self, url: str) -> object:  # pyright: ignore[reportImplicitOverride]
        self.get_registry().registered.append(responses.Response("POST", "http://x.invalid/"))
        return self.add("POST", url)


SELF_TEST_CASES = [
    pytest.param(
        RaisingOutside,
        hook_failures(
            "delete", "raised RuntimeError: down outside a stand-in's factory, not nmax's refusal"
        ),
        id="raising-outside",
    ),
    pytest.param(
        RaisingInside,
        hook_failures(
            "head",
            "didn't install a stub inside a stand-in's factory: it raised RuntimeError: inside",
        ),
        id="raising-inside",
    ),
    pytest.param(
        InstallingNothing,
        hook_failures(
            "options",
            "didn't install a stub inside a stand-in's factory: the registry didn't change",
        ),
        id="installing-nothing",
    ),
    pytest.param(
        ChangingWhenRefused,
        hook_failures("post", "was refused, but changed the registry"),
        id="changing-when-refused",
    ),
]


@pytest.mark.parametrize(("mock", "failures"), SELF_TEST_CASES)
def test_the_self_test_must_name_each_way_an_entry_point_fails_it(
    mock: type[responses.RequestsMock], failures: str
) -> None:
    assert self_tested(package_with(RequestsMock=mock)) == failures


def test_the_self_test_must_pass_the_installed_responses() -> None:
    assert self_tested(responses) is None


class NewRegistry(FirstMatchRegistry):
    pass


def test_the_inventory_must_name_a_registry_class_it_doesnt_know() -> None:
    registries = ModuleType("responses.registries")
    vars(registries).update(vars(responses.registries))
    vars(registries).update({"NewRegistry": NewRegistry})
    assert _strict_check.inventory(package_with(registries=registries), VERSION) == (
        f"nmax: responses {VERSION} has `NewRegistry`, a registry class, which nmax's strict "
        "mode doesn't cover; update nmax, or pin responses to a version it covers"
    )


def finders() -> list[_strict._Finder]:  # pyright: ignore[reportPrivateUsage]
    return [f for f in sys.meta_path if isinstance(f, _strict._Finder)]  # pyright: ignore[reportPrivateUsage]


def test_the_finder_must_find_nothing_when_responses_isnt_installed(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    found = finders()
    assert len(found) == 1
    # No other finder: as if `responses` weren't installed.
    monkeypatch.setattr(sys, "meta_path", found)
    assert found[0].find_spec("responses", None) is None
    assert found[0].find_spec("requests", None) is None


def test_the_hooking_loader_must_answer_as_the_loader_it_wraps() -> None:
    loader = cast(ModuleSpec, cast(object, responses.__spec__)).loader
    assert type(loader).__name__ == "_Hooking"
    is_package = cast(Callable[[str], bool] | None, getattr(loader, "is_package", None))
    assert is_package is not None
    assert is_package("responses") is True


def test_opening_a_session_twice_must_hook_once() -> None:
    hooked = FirstMatchRegistry.add
    _strict.open_session(_strict_check.check)
    try:
        assert FirstMatchRegistry.add is hooked
        assert len(finders()) == 1
    finally:
        _strict.close_session()


def test_a_nested_session_must_leave_the_outer_one_hooked(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _ = (tmp_path / "test_inner.py").write_text("def test_inner():\n    pass\n")
    monkeypatch.setenv("PYTEST_DISABLE_PLUGIN_AUTOLOAD", "1")
    # In process, as `pytester.inline_run` runs it.
    assert pytest.main([str(tmp_path), "-p", "nmax", "-q", "-p", "no:cacheprovider"]) == 0
    mock = responses.RequestsMock(assert_all_requests_are_fired=False)
    with refused():
        _ = mock.get("http://geo.invalid/where", body="after the nested session")
    assert mock.registered() == []


def test_a_nested_session_must_leave_the_outer_tests_refusals(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    # Its own module name: two nested sessions' `test_inner` in one process would clash.
    _ = (tmp_path / "test_inner_record.py").write_text("def test_inner():\n    pass\n")
    monkeypatch.setenv("PYTEST_DISABLE_PLUGIN_AUTOLOAD", "1")
    try:
        _ = responses.RequestsMock().get("http://geo.invalid/where", body="caught")
    except StrictModeError as e:
        caught = str(e)
    else:
        pytest.fail("the stub wasn't refused")
    exit_code = pytest.main([str(tmp_path), "-p", "nmax", "-q", "-p", "no:cacheprovider"])
    # The outer test's refusal is still its own: neither the nested session's nor lost.
    found = _strict.refusals_taken()
    assert (exit_code, found) == (0, [caught])


def checked(package: ModuleType) -> str | None:
    """The check's answer; what escapes it, as text, so a crash fails the assertion."""
    try:
        return _strict_check.check(package)
    except Exception as e:
        return f"the check raised {e!r}"


def no_metadata(name: str) -> str:
    raise importlib.metadata.PackageNotFoundError(name)


def test_the_check_must_refuse_a_responses_without_package_metadata(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    # As a `responses` copied onto `sys.path` without its `.dist-info` would answer.
    monkeypatch.setattr(importlib.metadata, "version", no_metadata)
    assert checked(responses) == (
        "nmax: strict mode can't check responses: no installed distribution named `responses` "
        "has package metadata, so nmax can't tell its version; install responses with a "
        "package manager"
    )


def test_the_sessions_end_must_restore_every_registry_class_it_hooked() -> None:
    # As a reload of `responses.registries` leaves it: a second module, its own class.
    reloaded = ModuleType("responses.registries")
    fresh: type[FirstMatchRegistry] = type("FirstMatchRegistry", (FirstMatchRegistry,), {})
    vars(reloaded).update({"FirstMatchRegistry": fresh})
    hooked, original = FirstMatchRegistry.add, fresh.add
    _strict._hook(reloaded)  # pyright: ignore[reportPrivateUsage]
    assert fresh.add is not original
    _strict.close_session()
    try:
        assert fresh.add is original
        assert FirstMatchRegistry.add is not hooked
    finally:
        _strict.open_session(_strict_check.check)
    # The reopened session hooks again: a stub is refused.
    mock = responses.RequestsMock(assert_all_requests_are_fired=False)
    with refused():
        _ = mock.get("http://geo.invalid/where", body="after the reopen")
    assert mock.registered() == []
