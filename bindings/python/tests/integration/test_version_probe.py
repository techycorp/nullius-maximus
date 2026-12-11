"""The version probe in process (Decision 43, the counterpart of
bindings/node/ts/tests/integration/version-probe.test.ts): called once per real tier on the value
`real()` made, never on a perturbation's or in the fast tier, before the runs, inside what tears the
real value down; each red compared with its whole text up to the block, header included; after a red
check every planned run still runs; without a probe, a declared version is noted as not checked.

Reds (the plan's PY6), each a patch of `nmax/_real.py` applied and reverted: the probe never
called; the probe called after every run; the declared version not passed to the check."""

import re
from collections.abc import Callable, Iterator
from dataclasses import dataclass, field

import pytest

import nmax
from nmax import _declare

M = __name__
FILE = "tests/integration/test_version_probe.py"
STATEMENT = "the status is 200"
SCOPE = "a toy service in this test process"
PIN = "=2.1.339"
AT_LEAST = ">=2.1.339"

Probe = Callable[[object], object]


@dataclass(frozen=True)
class Svc:
    id: int
    status: int


@dataclass
class Log:
    """What a toy subject's factories, probe and teardowns saw, by value ID."""

    real: list[int] = field(default_factory=list[int])
    probed: list[int] = field(default_factory=list[int])
    perturbed: list[int] = field(default_factory=list[int])
    torn_down: list[int] = field(default_factory=list[int])
    ids: Iterator[int] = field(default_factory=lambda: iter(range(1, 1000)))

    def svc(self, status: int) -> Svc:
        return Svc(next(self.ids), status)


def equal(got: object, want: object) -> None:
    __tracebackhide__ = True
    if got != want:
        raise AssertionError(f"expected {want!r}, got {got!r}")


def body(v: Svc, t: nmax.Run) -> None:
    with t.asserting():
        equal(v.status, 200)


@dataclass(frozen=True)
class Toy:
    subject: nmax.Subject[object]
    ok: nmax.StandIn[object]
    log: Log


def toy(probe: Probe | None, real_fails: bool = False) -> Toy:
    """A toy service subject about `toy:svc`, its probe `probe` (logged), its real value torn
    down into the log."""
    log = Log()

    def real() -> Iterator[Svc]:
        if real_fails:
            raise ConnectionError("no credentials")
        s = log.svc(200)
        log.real.append(s.id)
        yield s
        log.torn_down.append(s.id)

    def probed(v: object) -> object:
        assert probe is not None
        log.probed.append(v.id if isinstance(v, Svc) else 0)
        return probe(v)

    s = _declare.subject(
        {
            "about": "toy:svc",
            "real": real,
            "unreachable": lambda: log.svc(503),
            "version_probe": None if probe is None else probed,
        }
    )

    def ok() -> Svc:
        return log.svc(200)

    return Toy(s, _declare.stand_in(s, ok, {}), log)


def make(
    name: str, version: object, probe: Probe | None, same: bool = False, real_fails: bool = False
) -> tuple[nmax.Claim[object], Log]:
    """A claim named `name` on a fresh toy subject: version `version`, its perturbation breaking
    it (`status_500`) or not (`same`)."""
    t = toy(probe, real_fails)

    def status_500(_r: Svc) -> Svc:
        s = t.log.svc(500)
        t.log.perturbed.append(s.id)
        return s

    def same_status(r: Svc) -> Svc:
        s = t.log.svc(r.status)
        t.log.perturbed.append(s.id)
        return s

    p = _declare.perturbation(t.subject, same_status if same else status_500, {})
    options: dict[str, object] = {
        "statement": STATEMENT,
        "scope": SCOPE,
        "version": version,
        "control": None,
        "faithful": [t.ok],
        "fails_if": [p],
    }
    return _declare.claim(t.subject, named(name), options, M), t.log


def named(name: str) -> Callable[[Svc, nmax.Run], None]:
    """`body` under the name `name`: a claim's ID is its body's name."""

    def renamed(v: Svc, t: nmax.Run) -> None:
        body(v, t)

    renamed.__name__ = name
    return renamed


def header(version: str) -> str:
    return f"{STATEMENT}\n  scope: {SCOPE}\n  version: {version}"


def red_text(message: str | None, name: str) -> str:
    """A red report's message before its block, a place in this file written `L`."""
    assert message is not None
    before = message.split(f"\nnmax: {M}::{name}: runs")[0]
    return re.sub(rf"{re.escape(FILE)}:\d+", f"{FILE}:L", before)


def outside(answer: str, declared: str) -> str:
    return (
        f"the version check failed:\n  toy:svc is {answer}, the claim says {declared}: read the "
        "changelog, then update the claim's version"
    )


# The version check's outcome.

MET = [
    pytest.param(PIN, "2.1.339.4", "toy:svc is 2.1.339.4; the claim says =2.1.339", id="pin"),
    pytest.param(
        AT_LEAST, "2.1.340", "toy:svc is 2.1.340; the claim says >=2.1.339", id="at-least"
    ),
    pytest.param(
        nmax.exact("sha256:a", "sha256:b"),
        "sha256:b",
        'toy:svc is "sha256:b"; the claim says exact("sha256:a", "sha256:b")',
        id="exact",
    ),
    pytest.param("any", "whatever", 'toy:svc is "whatever"; the claim says any', id="any"),
]


@pytest.mark.parametrize(("version", "answer", "note"), MET)
def test_a_met_version_must_be_green_with_the_version_found_in_its_note(
    version: object, answer: str, note: str
) -> None:
    c, log = make("met", version, lambda v: answer)
    report = nmax.run_claim(c, "real")
    assert report.message is None
    assert report.green
    assert report.version_note == f"nmax: {M}::met: version: {note}"
    assert len(log.probed) == 1


def test_an_answer_outside_a_range_or_every_exact_value_must_be_red_with_the_annotated_header() -> (
    None
):
    pin = nmax.run_claim(make("pin_outside", PIN, lambda v: "2.1.340")[0], "real")
    assert not pin.green
    assert red_text(pin.message, "pin_outside") == (
        f"{header('=2.1.339 (toy:svc is 2.1.340)')}\n{outside('2.1.340', '=2.1.339')}"
    )
    assert pin.version_note == (
        f"nmax: {M}::pin_outside: version: toy:svc is 2.1.340, the claim says =2.1.339: read the "
        "changelog, then update the claim's version"
    )
    at_least = nmax.run_claim(make("at_least_outside", AT_LEAST, lambda v: "2.1.338")[0], "real")
    assert red_text(at_least.message, "at_least_outside") == (
        f"{header('>=2.1.339 (toy:svc is 2.1.338)')}\n{outside('2.1.338', '>=2.1.339')}"
    )
    shas = nmax.exact("sha256:a", "sha256:b")
    exact = nmax.run_claim(make("exact_outside", shas, lambda v: "sha256:b\n")[0], "real")
    declared = 'exact("sha256:a", "sha256:b")'
    found = '"sha256:b\\n"'
    assert red_text(exact.message, "exact_outside") == (
        f"{header(f'{declared} (toy:svc is {found})')}\n{outside(found, declared)}"
    )


def _raises(_v: object) -> object:
    raise FileNotFoundError("no such file")


def _skips(_v: object) -> object:
    pytest.skip("no binary")


def _a_float(_v: object) -> object:
    return 2.1


def _none(_v: object) -> object:
    return None


FAILED = [
    pytest.param(
        _raises,
        f"toy:svc's version probe failed (FileNotFoundError: no such file) at {FILE}:L",
        id="raises",
    ),
    pytest.param(
        _a_float,
        "toy:svc's version probe failed (answered a float, not a string)",
        id="a-float",
    ),
    pytest.param(
        _none,
        "toy:svc's version probe failed (answered None, not a string)",
        id="none",
    ),
    pytest.param(
        _skips,
        (
            "toy:svc's version probe failed (pytest.skip inside a run: nmax runs can't be skipped "
            f"(Skipped: no binary)) at {FILE}:L"
        ),
        id="pytest-skip",
    ),
]


@pytest.mark.parametrize(("probe", "reason"), FAILED)
def test_a_probe_that_raises_or_answers_no_string_must_be_red(probe: Probe, reason: str) -> None:
    c, log = make("probe_failed", PIN, probe)
    report = nmax.run_claim(c, "real")
    assert not report.green
    assert red_text(report.message, "probe_failed") == (
        f"{header('=2.1.339 (its version probe failed)')}\nthe version check failed:\n  {reason}"
    )
    assert log.torn_down == log.real
    assert len(log.real) == 1


def test_a_probe_answering_no_version_must_be_red() -> None:
    c, _ = make("not_a_version", PIN, lambda v: "2.1.340 (uv)")
    report = nmax.run_claim(c, "real")
    annotated = header('=2.1.339 (its version probe answered "2.1.340 (uv)")')
    assert red_text(report.message, "not_a_version") == (
        f"{annotated}\n"
        'the version check failed:\n  toy:svc\'s version probe answered "2.1.340 (uv)", which '
        "isn't a version: `2.1.340 (uv)`: a space where none is allowed (only after `,` and "
        "between an operator and its version)"
    )


def test_a_claim_red_on_its_evidence_must_state_the_version_found_and_both_reds_version_first() -> (
    None
):
    evidence = (
        "the claim's evidence doesn't hold:\n  perturbation "
        f"{M}::same_status in the claim's process: needs an assertion failure, got a pass"
    )
    red = nmax.run_claim(make("evidence_red", AT_LEAST, lambda v: "2.1.340", same=True)[0], "real")
    assert red_text(red.message, "evidence_red") == (
        f"{header('>=2.1.339 (toy:svc is 2.1.340)')}\n{evidence}"
    )
    both = nmax.run_claim(make("both_red", PIN, lambda v: "2.1.340", same=True)[0], "real")
    assert red_text(both.message, "both_red") == (
        f"{header('=2.1.339 (toy:svc is 2.1.340)')}\n{outside('2.1.340', '=2.1.339')}\n{evidence}"
    )


# When the probe runs.


def test_the_probe_must_run_once_on_the_real_value_never_on_a_perturbation_s_nor_in_the_fast_tier() -> (  # noqa: E501
    None
):
    c, log = make("counted", AT_LEAST, lambda v: "2.1.340")
    assert nmax.run_claim(c, "fast").green
    assert log.probed == []
    assert nmax.run_claim(c, "real").green
    assert len(log.real) == 1
    assert len(log.perturbed) == 1
    assert log.probed == log.real


def test_a_probe_with_no_real_value_must_not_be_called_and_only_the_header_must_say_so() -> None:
    c, log = make("not_run", PIN, lambda v: "2.1.339", real_fails=True)
    report = nmax.run_claim(c, "real")
    twin = nmax.run_claim(make("not_run", PIN, None, real_fails=True)[0], "real")
    assert log.probed == []
    assert report.version_note is None
    assert report.message is not None
    assert report.message.startswith(
        f"{header('=2.1.339 (not probed: real() failed)')}\nthe claim's evidence doesn't hold:\n"
    )
    assert report.message.replace(" (not probed: real() failed)", "") == twin.message


def test_after_a_red_check_every_planned_run_must_still_run() -> None:
    t = toy(lambda v: "2.1.340")

    def broken() -> Svc:
        return t.log.svc(500)

    def status_500(_r: Svc) -> Svc:
        return t.log.svc(500)

    wrong = _declare.stand_in(t.subject, broken, {})
    common: dict[str, object] = {"statement": STATEMENT, "scope": SCOPE}
    control = _declare.claim(
        t.subject,
        named("full_control"),
        common | {"version": "any", "control": None, "faithful": [t.ok], "fails_if": [wrong]},
        M,
    )
    full = _declare.claim(
        t.subject,
        named("full"),
        common
        | {
            "version": PIN,
            "control": control,
            "fails_if": [_declare.perturbation(t.subject, status_500, {}), wrong],
        },
        M,
    )
    report = nmax.run_claim(full, "real")
    assert not report.green
    assert [r["run"]["kind"] for r in report.runs] == [
        "control",
        "real",
        "perturbation",
        "in_process",
    ]
    assert [r["result"]["kind"] for r in report.runs] == ["rows"] * 4
    assert report.block is not None
    lines = [
        line.split(" at ")[0] for line in report.block.splitlines() if re.match(r"^  \S", line)
    ]
    assert lines == [
        f"  control {control.id}: a pass",
        "  the real system: a pass",
        f"  perturbation {M}::status_500 in the claim's process: an assertion failure",
        f"  wrong-world stand-in {M}::broken in the claim's process: an assertion failure",
    ]


def test_what_ends_the_session_in_the_probe_must_tear_the_real_value_down_and_propagate() -> None:
    def interrupted(_v: object) -> object:
        raise KeyboardInterrupt

    c, log = make("interrupted", PIN, interrupted)
    with pytest.raises(KeyboardInterrupt):
        _ = nmax.run_claim(c, "real")
    assert len(log.real) == 1
    assert log.torn_down == log.real
    assert log.perturbed == []


# Without a probe.


def test_without_a_probe_a_declared_version_must_be_noted_as_not_checked_and_any_say_nothing() -> (
    None
):
    pinned = nmax.run_claim(make("no_probe", PIN, None)[0], "real")
    assert pinned.green
    assert pinned.version_note == (
        f"nmax: {M}::no_probe: version not checked: toy:svc has no version probe; the claim says "
        "=2.1.339"
    )
    any_version = nmax.run_claim(make("no_probe_any", "any", None)[0], "real")
    assert any_version.green
    assert any_version.version_note is None
    red = nmax.run_claim(make("no_probe_red", PIN, None, same=True)[0], "real")
    assert red_text(red.message, "no_probe_red") == (
        f"{header('=2.1.339')}\nthe claim's evidence doesn't hold:\n  perturbation "
        f"{M}::same_status in the claim's process: needs an assertion failure, got a pass"
    )
    fast = nmax.run_claim(make("no_probe_fast", PIN, None)[0], "fast")
    assert fast.version_note is None
