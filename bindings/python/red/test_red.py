"""crates/nmax-negative/src/red.rs in Python: claims whose evidence doesn't hold.
scripts/py-red-check.py runs each test named below alone, in a child pytest, and requires it to
fail with output holding these lines (`expect: <test> | <line>`) and none of the `never:` lines,
and the green one to pass. The lines are red.rs's, with Python's IDs (`<module>::<name>`, the
module this file's, `test_red`), places in red/, and Python's own words where its vocabulary
differs: a raised exception's cause is "raised: <TypeName>: <message>" (Rust: "panicked:
<message>"); `real()`'s failure and a version probe's are the exception's cause
("PermissionError: no credentials"), each at its place; and an assertion failure's cause,
pytest's rewritten message over several lines, follows the place, as Rust's does."""

# expect: wrong_passes::nmax_fast | an impossible address returns ZERO_RESULTS
# expect: wrong_passes::nmax_fast | wrong-world stand-in test_red::faithful_too: needs an assertion failure, got a pass
# expect: control_fails::nmax_real | a claim whose control fails on the real system
# expect: control_fails::nmax_real | control test_red::bad_control: needs a pass, got an assertion failure
# expect: control_fails::nmax_real | the real system: needs a pass, didn't run (skipped: the control failed)
# expect: real_errs::nmax_real | a claim whose real system can't be reached
# expect: real_errs::nmax_real | the real system: needs a pass, didn't run (real() failed: PermissionError: no credentials) at red/test_red.py:
# expect: version_outside::nmax_real | a claim whose subject's version moved on
# expect: version_outside::nmax_real |   version: =2.1.339 (toy:probed is 2.1.340)
# expect: version_outside::nmax_real | the version check failed:
# expect: version_outside::nmax_real |   toy:probed is 2.1.340, the claim says =2.1.339: read the changelog, then update the claim's version
# never: version_outside::nmax_real | the claim's evidence doesn't hold
# expect: version_probe_fails::nmax_real | a claim whose subject's version probe fails
# expect: version_probe_fails::nmax_real |   version: >=1 (its version probe failed)
# expect: version_probe_fails::nmax_real | the version check failed:
# expect: version_probe_fails::nmax_real |   toy:probe-fails's version probe failed (FileNotFoundError: no such file) at red/test_red.py:
# never: version_probe_fails::nmax_real | the claim's evidence doesn't hold
# expect: cross::nmax_fast | a claim naming a stand-in of another interface
# expect: cross::nmax_fast | about_via_faithful: stand-in test_red::faithful_unreached in claim test_red::cross's faithful has another about
# expect: noisy::nmax_fast | faithful stand-in test_red::down: needs a pass, got an error (raised: ConnectionError: connection refused) at red/toy.py:
# expect: noisy::nmax_fast |   faithful stand-in test_red::down: an error at red/toy.py:
# never: noisy::nmax_fast | caught inside the body
# expect: careless::nmax_fast | ZERO: an impossible address returns ZERO_RESULTS
# expect: careless::nmax_fast | KNOWN: a known address returns OK
# expect: careless::nmax_fast | wrong-world stand-in test_red::denied (for clause ZERO), clause KNOWN: needs a pass, got an assertion failure at red/test_red.py:
# expect: careless::nmax_fast |   wrong-world stand-in test_red::denied: an assertion failure
# expect: careless::nmax_fast |     clause ZERO: failed at red/test_red.py:
# expect: careless::nmax_fast |     clause KNOWN: failed at red/test_red.py:
# expect: unreached::nmax_fast | faithful stand-in test_red::faithful, clause KNOWN: needs a pass, got not reached
# expect: unreached::nmax_fast |     clause ZERO: passed
# expect: unreached::nmax_fast |     clause KNOWN: not reached
# expect: unreached::nmax_fast |   faithful stand-in test_red::faithful: a clause not reached
# never: unreached::nmax_fast | got an error
# expect: lively_unreachable::nmax_fast | unreachable stand-in of toy:lively: needs an assertion failure or an error, got a pass
# expect: cross_perturbed::nmax_fast | a claim naming a perturbation of another interface
# expect: cross_perturbed::nmax_fast | about_via_perturb: perturbation test_red::other_about in claim test_red::cross_perturbed's perturbs has another about
# expect: depends::nmax_fast | a red claim that depends on an assumption
# expect: depends::nmax_fast |   scope: the toy geocoder in this process: no real subject
# expect: depends::nmax_fast |   version: >=1.2, <2
# expect: depends::nmax_fast |   depends on assumption test_red_assumptions::quota_error: quota exhaustion returns OVER_QUERY_LIMIT
# expect: depends::nmax_fast |   wrong-world stand-in test_red::faithful_too: needs an assertion failure, got a pass
# expect: depends::nmax_fast |     depends on assumption test_red_assumptions::retry_after: a 429 carries Retry-After in seconds
# never: depends::nmax_fast | verified by
# never: depends::nmax_fast | proven by
# green: green::nmax_fast
from test_red_assumptions import quota_error, retry_after
from toy import GEO, Geo, geo

import nmax

SCOPE = "a toy subject in this test process: no real subject"


@nmax.stand_in(GEO)
def faithful() -> Geo:
    return geo("faithful")


@nmax.stand_in(GEO)
def faithful_too() -> Geo:
    """Answers like the real one: as a wrong-world stand-in it passes."""
    return geo("faithful")


@nmax.stand_in(GEO)
def denied() -> Geo:
    return geo("denied")


@nmax.stand_in(GEO)
def always_ok() -> Geo:
    return geo("always_ok")


@nmax.stand_in(GEO)
def always_zero() -> Geo:
    return geo("always_zero")


@nmax.stand_in(GEO, depends_on=[retry_after])
def denied_assumed() -> Geo:
    """A stand-in that depends on an assumption: every claim using it prints the dependency on
    its runs."""
    return geo("denied")


@nmax.stand_in(GEO)
def down() -> Geo:
    """Unreachable: the probe raises, an error inside the run."""
    return geo("down")


def zero_results(g: Geo, t: nmax.Run) -> None:
    status = g.geocode("nowhere")
    with t.asserting():
        assert status == "ZERO_RESULTS"


@nmax.claim(
    GEO,
    statement="an impossible address returns ZERO_RESULTS",
    scope=SCOPE,
    version="any",
    control=None,
    faithful=[faithful],
    fails_if=[denied, faithful_too],
)
def wrong_passes(g: Geo, t: nmax.Run) -> None:
    zero_results(g, t)


@nmax.claim(
    GEO,
    statement="the same claim, with honest stand-ins",
    scope=SCOPE,
    version="any",
    depends_on=[quota_error],
    control=None,
    faithful=[faithful],
    fails_if=[denied_assumed, always_ok],
)
def green(g: Geo, t: nmax.Run) -> None:
    """The green control: `depends_on` on a claim and on a stand-in changes no verdict."""
    zero_results(g, t)


@nmax.claim(
    GEO,
    statement="a red claim that depends on an assumption",
    scope="the toy geocoder in this process: no real subject",
    version=">=1.2, <2",
    depends_on=[quota_error],
    control=None,
    faithful=[faithful],
    fails_if=[denied_assumed, faithful_too],
)
def depends(g: Geo, t: nmax.Run) -> None:
    """Red: a wrong-world stand-in passes. Its report shows its scope, version and dependency
    under the statement."""
    zero_results(g, t)


@nmax.claim(
    GEO,
    statement="a claim whose faithful stand-in errors",
    scope=SCOPE,
    version="any",
    control=None,
    faithful=[down],
    fails_if=[denied],
)
def noisy(g: Geo, t: nmax.Run) -> None:
    """Each run raises twice: once caught by the body itself, then the faithful stand-in's
    error."""
    try:
        raise RuntimeError("caught inside the body")
    except RuntimeError:
        pass  # the body's own error, handled: no part of the run's outcome
    zero_results(g, t)


@nmax.claim(
    GEO,
    statement="a control that fails on the real system",
    scope=SCOPE,
    version="any",
    control=None,
    faithful=[faithful],
    fails_if=[always_ok],
)
def bad_control(g: Geo, t: nmax.Run) -> None:
    status = g.geocode("nowhere")
    with t.asserting():
        assert status == "OK"


@nmax.claim(
    GEO,
    statement="a claim whose control fails on the real system",
    scope=SCOPE,
    version="any",
    control=bad_control,
    faithful=[faithful],
    fails_if=[always_ok],
)
def control_fails(g: Geo, t: nmax.Run) -> None:
    zero_results(g, t)


def no_credentials() -> Geo:
    raise PermissionError("no credentials")


NO_CREDS = nmax.subject(
    about="toy:no-credentials", real=no_credentials, unreachable=lambda: geo("down")
)


@nmax.stand_in(NO_CREDS)
def faithful_unreached() -> Geo:
    return geo("faithful")


@nmax.stand_in(NO_CREDS)
def always_ok_unreached() -> Geo:
    return geo("always_ok")


@nmax.claim(
    NO_CREDS,
    statement="a claim whose real system can't be reached",
    scope=SCOPE,
    version="any",
    control=None,
    faithful=[faithful_unreached],
    fails_if=[always_ok_unreached],
)
def real_errs(g: Geo, t: nmax.Run) -> None:
    zero_results(g, t)


PROBED = nmax.subject(
    about="toy:probed",
    real=lambda: geo("faithful"),
    unreachable=lambda: geo("down"),
    version_probe=lambda g: "2.1.340",
)


@nmax.stand_in(PROBED)
def probed_faithful() -> Geo:
    return geo("faithful")


@nmax.stand_in(PROBED)
def probed_always_ok() -> Geo:
    return geo("always_ok")


@nmax.claim(
    PROBED,
    statement="a claim whose subject's version moved on",
    scope=SCOPE,
    version="=2.1.339",
    control=None,
    faithful=[probed_faithful],
    fails_if=[probed_always_ok],
)
def version_outside(g: Geo, t: nmax.Run) -> None:
    """The evidence holds; the probe answers a version outside the claim's."""
    zero_results(g, t)


def probe_fails(_g: Geo) -> str:
    raise FileNotFoundError("no such file")


PROBE_FAILS = nmax.subject(
    about="toy:probe-fails",
    real=lambda: geo("faithful"),
    unreachable=lambda: geo("down"),
    version_probe=probe_fails,
)


@nmax.stand_in(PROBE_FAILS)
def probe_fails_faithful() -> Geo:
    return geo("faithful")


@nmax.stand_in(PROBE_FAILS)
def probe_fails_always_ok() -> Geo:
    return geo("always_ok")


@nmax.claim(
    PROBE_FAILS,
    statement="a claim whose subject's version probe fails",
    scope=SCOPE,
    version=">=1",
    control=None,
    faithful=[probe_fails_faithful],
    fails_if=[probe_fails_always_ok],
)
def version_probe_fails(g: Geo, t: nmax.Run) -> None:
    """The evidence holds; the probe fails."""
    zero_results(g, t)


@nmax.claim(
    GEO,
    statement="a claim naming a stand-in of another interface",
    scope=SCOPE,
    version="any",
    control=None,
    faithful=[faithful_unreached],
    fails_if=[always_ok],
)
def cross(g: Geo, t: nmax.Run) -> None:
    zero_results(g, t)


@nmax.perturbation(NO_CREDS)
def other_about(_real: Geo) -> Geo:
    """Of the same type as GEO's values, but another subject's `about`."""
    return geo("always_ok")


@nmax.claim(
    GEO,
    statement="a claim naming a perturbation of another interface",
    scope=SCOPE,
    version="any",
    control=None,
    faithful=[faithful],
    fails_if=[denied, other_about],
)
def cross_perturbed(g: Geo, t: nmax.Run) -> None:
    zero_results(g, t)


BOTH = {"ZERO": "an impossible address returns ZERO_RESULTS", "KNOWN": "a known address returns OK"}


def both(g: Geo, t: nmax.Run) -> None:
    """ZERO: the impossible address; KNOWN: a known one."""
    nowhere, known = g.geocode("nowhere"), g.geocode("1600 Amphitheatre Parkway")
    with t.clause("ZERO"):
        assert nowhere == "ZERO_RESULTS"
    with t.clause("KNOWN"):
        assert known == "OK"


@nmax.claim(
    GEO,
    clauses=BOTH,
    scope=SCOPE,
    version="any",
    control=None,
    faithful=[faithful],
    fails_if={"ZERO": [denied], "KNOWN": [always_zero]},
)
def careless(g: Geo, t: nmax.Run) -> None:
    """`denied` breaks both clauses, filed under ZERO: isolation names KNOWN."""
    both(g, t)


@nmax.claim(
    GEO,
    clauses=BOTH,
    scope=SCOPE,
    version="any",
    control=None,
    faithful=[faithful],
    fails_if={"ZERO": [always_ok], "KNOWN": [always_zero]},
)
def unreached(g: Geo, t: nmax.Run) -> None:
    """KNOWN is never asserted."""
    nowhere = g.geocode("nowhere")
    with t.clause("ZERO"):
        assert nowhere == "ZERO_RESULTS"


LIVELY = nmax.subject(
    about="toy:lively", real=lambda: geo("faithful"), unreachable=lambda: geo("faithful")
)


@nmax.stand_in(LIVELY)
def lively_faithful() -> Geo:
    return geo("faithful")


@nmax.stand_in(LIVELY)
def lively_always_ok() -> Geo:
    return geo("always_ok")


@nmax.stand_in(LIVELY)
def lively_always_zero() -> Geo:
    return geo("always_zero")


@nmax.claim(
    LIVELY,
    clauses=BOTH,
    scope=SCOPE,
    version="any",
    control=None,
    faithful=[lively_faithful],
    fails_if={"ZERO": [lively_always_ok], "KNOWN": [lively_always_zero]},
)
def lively_unreachable(g: Geo, t: nmax.Run) -> None:
    """The unreachable stand-in passes every clause."""
    both(g, t)


# control_fails's control is a claim too; at its end so no place above moves.
# expect: bad_control::nmax_fast | faithful stand-in test_red::faithful: needs a pass, got an assertion failure at red/test_red.py:184
