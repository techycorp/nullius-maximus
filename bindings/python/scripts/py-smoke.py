"""`just py-smoke [<sha>]` (PY12, lesson 20): nmax installed from the pushed rev into a throwaway
consumer, with a fresh uv cache, once on Python 3.13.11 and once on the latest uv-managed 3.10,
then used there as a consumer uses it, never from the build tree:

1. `uv add --dev` over git+ssh at the rev; the venv's Python is the one asked for, uv-managed;
2. `nmax._core.version()`'s commit is the rev, the build has no `local-network`, and nmax loads
   from the consumer's venv;
3. a toy claim's `nmax_fast` passes, and its red twin (a wrong world that passes) fails with
   nmax's red text;
4. an assumption made in a module-level list comprehension is refused: at declaration on 3.10
   and 3.11 (the comprehension's own `<listcomp>` frame), at the end of collection on 3.12 and
   later (PEP 709 inlines it, so it is left unbound);
5. `nmax-ratchet` counts the consumer's two assumptions against its count file;
6. `nmax-real-guard` runs the toy claim's real tier, which passes and prints the real value;
7. `nmax-real-guard` runs a tokio source claim in the installed build: both quotes fetched over
   https, each found once.

`<sha>` defaults to this checkout's HEAD, which must be on GitHub; a branch or tag is refused
("full sha required"), a prefix GitHub expands to a commit is taken. Each child runs without
nmax's own environment (the gate's CARGO_*, PYO3_PYTHON, VIRTUAL_ENV, UV_*, PYTEST_*, NMAX_* and
git's locating variables), in its own process group, under a time limit: TERM, then KILL after
a grace. Prints "py-smoke: ok: ..." per check; the first failure prints "py-smoke: FAILED: ..."
with the child's output and exits 1."""

from __future__ import annotations

import json
import os
import re
import signal
import subprocess
import sys
import tempfile
from collections.abc import Callable, Mapping, Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import cast

REPO = "techycorp/nullius-maximus"
SUBDIRECTORY = "bindings/python"
PYTHONS = ("3.13.11", "3.10")
INSTALL_LIMIT = 1800
LIMIT = 300
# After a time limit, how long the child's process group gets after TERM before KILL.
GRACE = 10
# ssh for the installs: no prompt (a host key, a passphrase) can stall the smoke.
SSH = "ssh -o BatchMode=yes"

# What nmax's justfile and `uv run` set, which a consumer doesn't have; and git's variables that
# locate a repository (nmax_source::git::LOCATING_VARS).
DROPPED = frozenset(
    {
        "CARGO_TARGET_DIR",
        "CARGO_BUILD_BUILD_DIR",
        "PYO3_PYTHON",
        "VIRTUAL_ENV",
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_NAMESPACE",
        "GIT_PREFIX",
        "GIT_CONFIG",
        "GIT_CONFIG_PARAMETERS",
        "GIT_CONFIG_COUNT",
    }
)
DROPPED_PREFIXES = ("UV_", "PYTEST_", "NMAX_")

GREEN_SUMMARY = "1 passed, 2 skipped"
GREEN_LINE = re.compile(
    r"^=+ 1 passed, 2 skipped in [0-9.]+s( \(\d+:\d\d:\d\d\))? =+$", re.MULTILINE
)
RED_WORLD = (
    "wrong-world stand-in test_toy_red::faithful_too: needs an assertion failure, got a pass"
)
LISTCOMP_NAME = "in_a_listcomp"
AT_DECLARATION = f"nmax.assumption: `{LISTCOMP_NAME}` is declared in `<listcomp>` at"
AT_COLLECTION_END = "wasn't collected: it isn't bound to its own name in its module"
# The core's red text, as nmax's plugin fails the item with it.
RED_TEXT = "the claim's evidence doesn't hold:"
RATCHET_OK = "nmax-ratchet: ok (2 assumptions)"
GUARD_OK = "nmax-real-guard: ok (1 real-tier test ran)\n"
REAL_PASSED = "the real system: a pass"
# What the toy claim's body prints in the real tier: only `real_geo` makes this value.
REAL_SEEN = "geocoder: real"
SHA = re.compile(r"^[0-9a-f]{7,40}$")
FULL_SHA = re.compile(r"^[0-9a-f]{40}$")
TOKIO = "d64421a1fcd56d17b6a6347935246fbd22052b74"
ONESHOT = f"https://github.com/tokio-rs/tokio/blob/{TOKIO}/tokio/src/sync/oneshot.rs"
FOUND = [f"    found once, at {ONESHOT}#L7", f"    found once, at {ONESHOT}#L622"]

TOY = """\
import nmax


def answer(kind: str, address: str) -> str:
    print(f"geocoder: {{kind}}")
    if kind == "down":
        raise ConnectionError("connection refused")
    return "ZERO_RESULTS" if kind == "always_zero" or address == "nowhere" else "OK"


def real_geo() -> str:
    return "real"


def geo_down() -> str:
    return "down"


GEO = nmax.subject(about="toy:geocoder", real=real_geo, unreachable=geo_down)


@nmax.stand_in(GEO)
def faithful_geo() -> str:
    return "faithful"


@nmax.stand_in(GEO)
def faithful_too() -> str:
    return "faithful"


@nmax.stand_in(GEO)
def always_zero_geo() -> str:
    return "always_zero"


@nmax.claim(
    GEO,
    statement="a known address returns OK",
    scope="a toy subject in the smoke's consumer: no real subject",
    version="any",
    control=None,
    faithful=[faithful_geo],
    fails_if=[{wrong}],
)
def {name}(geo: str, t: nmax.Run) -> None:
    status = answer(geo, "1600 Amphitheatre Parkway")
    with t.asserting():
        assert status == "OK"
"""

ASSUMED = """\
import nmax

geocoder_quota = nmax.assumption(
    "geocoder_quota",
    about="toy:geocoder",
    statement="the free tier allows 50 requests a second",
    context="read on the provider's pricing page; a smoke consumer's example",
)
geocoder_region = nmax.assumption(
    "geocoder_region",
    about="toy:geocoder",
    statement="the geocoder serves every region from one endpoint",
    context="a smoke consumer's example",
)
"""

IN_A_LISTCOMP = f'''\
import nmax

ASSUMED = [
    nmax.assumption(
        "{LISTCOMP_NAME}",
        about="toy:geocoder",
        statement="declared in a comprehension",
        context="a smoke consumer's example",
    )
    for _ in range(1)
]
'''

SOURCE = f"""\
import nmax

ONESHOT = "{ONESHOT}"

oneshot_sender_doc = nmax.source(
    "oneshot_sender_doc",
    about="github:tokio-rs/tokio",
    statement="a tokio oneshot Sender is the producer's handle, and send takes it by value",
    scope="tokio's source at one commit, quoted by a smoke consumer",
    version=nmax.exact("{TOKIO}"),
    sources=[
        {{
            "url": ONESHOT,
            "quote": "The `Sender` handle is used by the producer to send the value.",
        }},
        {{"url": ONESHOT, "quote": "pub fn send(mut self, t: T) -> Result<(), T> {{"}},
    ],
)
"""

FILES = {
    "tests/test_toy.py": TOY.format(wrong="always_zero_geo", name="known_address"),
    "tests/test_assumed.py": ASSUMED,
    "red/test_toy_red.py": TOY.format(wrong="faithful_too", name="known_address_red"),
    "tests_listcomp/test_listcomp.py": IN_A_LISTCOMP,
    "tests_source/test_source.py": SOURCE,
    "nmax-assumptions": "2\n",
}


@dataclass(frozen=True)
class Ran:
    """A child's exit code, its stdout and its stderr."""

    code: int
    stdout: str
    stderr: str = ""

    @property
    def out(self) -> str:
        """stdout then stderr."""
        return self.stdout + self.stderr


def version_problem(ran: Ran, rev: str, venv: Path) -> str | None:
    """Whether the installed nmax is the rev's build, without `local-network`, from `venv`."""
    lines = ran.stdout.strip().splitlines()
    if ran.code != 0 or not lines:
        return "the consumer's Python couldn't import nmax"
    got = cast(dict[str, object], json.loads(lines[-1]))
    if got.get("commit") != rev:
        return f"nmax's commit is {got.get('commit')!r}, not the rev {rev}"
    features = got.get("features")
    if not isinstance(features, list) or "local-network" in features:
        return f"the installed build's features are {features!r}: it has local-network"
    file = got.get("file")
    if not isinstance(file, str) or not Path(file).is_relative_to(venv):
        return f"nmax loaded from {file!r}, not from the consumer's venv {venv}"
    return None


def fast_problem(green: Ran, red: Ran) -> str | None:
    """Whether the green claim's `nmax_fast` passed and its red twin's failed, red."""
    if green.code != 0 or GREEN_LINE.search(green.out) is None:
        return f"the green claim's run didn't end with {GREEN_SUMMARY!r} and exit 0"
    red_texts = (RED_TEXT, RED_WORLD, "known_address_red::nmax_fast")
    if red.code != 1 or not all(text in red.out for text in red_texts):
        return f"the red twin's nmax_fast didn't fail with nmax's red text ({RED_WORLD!r})"
    return None


def listcomp_problem(minor: int, ran: Ran) -> str | None:
    """Whether the comprehension's assumption was refused where Python 3.`minor` refuses it."""
    if ran.code == 0:
        return f"pytest exited 0 on {LISTCOMP_NAME}"
    if minor < 12:
        expected, other = AT_DECLARATION, AT_COLLECTION_END
        where = "at declaration (its own <listcomp> frame)"
    else:
        expected, other = AT_COLLECTION_END, AT_DECLARATION
        where = "at the end of collection, not bound (PEP 709 inlines it)"
    if expected not in ran.out or other in ran.out:
        return f"3.{minor} should refuse {LISTCOMP_NAME} {where}"
    return None


def ratchet_problem(ran: Ran) -> str | None:
    if ran.code != 0 or ran.out.strip().splitlines()[-1:] != [RATCHET_OK]:
        return f"nmax-ratchet didn't print {RATCHET_OK!r}"
    return None


def guard_problem(ran: Ran) -> str | None:
    if ran.code != 0 or not ran.out.endswith(GUARD_OK) or REAL_PASSED not in ran.out:
        return f"nmax-real-guard didn't pass the toy claim's real tier ({GUARD_OK.strip()!r})"
    if REAL_SEEN not in ran.out:
        return f"the real tier didn't run the real value ({REAL_SEEN!r} not printed)"
    return None


def sha_problem(rev: str, answer: Ran) -> str | None:
    """Whether `rev` is a commit's sha (full, or a prefix GitHub expands to one): `answer` is
    `gh api repos/<repo>/commits/<rev> --jq .sha`'s."""
    if SHA.match(rev) is None:
        return f"{rev!r}: full sha required (a commit's hex sha, not a branch or tag)"
    full = answer.stdout.strip()
    if answer.code != 0 or FULL_SHA.match(full) is None or not full.startswith(rev):
        return f"GitHub has no commit {rev} in {REPO} (push it first), or gh or network fails"
    return None


def lock_problem(lock: str, rev: str) -> str | None:
    """Whether the consumer's uv.lock takes nmax from `rev` over SSH."""
    source = (
        f'source = {{ git = "ssh://git@github.com/{REPO}.git'
        f'?subdirectory={SUBDIRECTORY.replace("/", "%2F")}&rev={rev}#{rev}" }}'
    )
    if source not in lock.splitlines():
        return f"the consumer's uv.lock has no `{source}`"
    return None


def source_problem(ran: Ran) -> str | None:
    """Whether nmax-real-guard passed the tokio source claim, each quote found once."""
    lines = ran.out.splitlines()
    if ran.code != 0 or not ran.out.endswith(GUARD_OK) or not all(f in lines for f in FOUND):
        return "nmax-real-guard didn't pass the tokio source claim with both quotes found once"
    return None


def consumer_env(cache: Path) -> dict[str, str]:
    kept = {
        name: value
        for name, value in os.environ.items()
        if name not in DROPPED and not name.startswith(DROPPED_PREFIXES)
    }
    return kept | {"UV_CACHE_DIR": str(cache), "GIT_SSH_COMMAND": SSH}


def signal_group(pgid: int, sig: signal.Signals) -> None:
    """`sig` to the group `pgid`. The group may be gone (ESRCH), or hold only the child, dead and
    not yet reaped (macOS answers EPERM for a group of zombies): either way there is nothing we
    can signal."""
    try:
        os.killpg(pgid, sig)
    except (ProcessLookupError, PermissionError):
        pass


def end_group(child: subprocess.Popen[str], grace: int) -> tuple[str, str]:
    """Ends `child`'s process group (its own session): TERM, then KILL after `grace` seconds, so
    nothing it started (cargo, rustc, ssh) outlives it. Gives what it printed."""
    signal_group(child.pid, signal.SIGTERM)
    try:
        out, err = child.communicate(timeout=grace)
    except subprocess.TimeoutExpired:
        signal_group(child.pid, signal.SIGKILL)
        out, err = read_within(child, grace)
    signal_group(child.pid, signal.SIGKILL)
    return out, err


def read_within(child: subprocess.Popen[str], grace: int) -> tuple[str, str]:
    """What `child` printed, read for at most `grace` seconds more. A descendant that left the
    group (sccache's server, ssh's ControlPersist master) can hold the pipes open past the kill;
    then the pipes are closed and what was read is given."""
    try:
        return child.communicate(timeout=grace)
    except subprocess.TimeoutExpired as e:
        if child.stdout is not None:
            child.stdout.close()
        if child.stderr is not None:
            child.stderr.close()
        return decoded(cast(bytes | None, e.output)), decoded(e.stderr)


def decoded(partial: bytes | str | None) -> str:
    """A timed-out read's partial output, which subprocess gives as bytes even in text mode."""
    return partial.decode(errors="replace") if isinstance(partial, bytes) else (partial or "")


Wait = Callable[[subprocess.Popen[str], int], tuple[str, str]]


def communicate_within(child: subprocess.Popen[str], limit: int) -> tuple[str, str]:
    """What `child` printed once it ended, or `subprocess.TimeoutExpired` after `limit` s."""
    return child.communicate(timeout=limit)


def run(
    args: Sequence[str],
    cwd: Path,
    env: Mapping[str, str],
    limit: int = LIMIT,
    grace: int = GRACE,
    wait: Wait = communicate_within,
) -> Ran:
    """`args` in its own process group, stdin closed, for at most `limit` seconds: `wait`
    raising `subprocess.TimeoutExpired` ends the group. (Tests pass a `wait` that expires on a
    state they await, not on the clock.)"""
    with subprocess.Popen(
        args,
        cwd=cwd,
        env=env,
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        start_new_session=True,
    ) as child:
        try:
            out, err = wait(child, limit)
        except subprocess.TimeoutExpired:
            out, err = end_group(child, grace)
            return Ran(-1, out, f"{err}\n(stopped after {limit} s)")
        return Ran(child.returncode, out, err)


def fail(text: str, ran: Ran | None = None) -> None:
    print(f"py-smoke: FAILED: {text}", file=sys.stderr)
    if ran is not None:
        print("\n".join(ran.out.splitlines()[-60:]), file=sys.stderr)
    sys.exit(1)


def ok(text: str) -> None:
    print(f"py-smoke: ok: {text}", flush=True)


def checked(problem: str | None, ran: Ran, text: str) -> None:
    if problem is not None:
        fail(problem, ran)
    ok(text)


def stdout_of(ran: Ran, failure: str) -> str:
    if ran.code != 0:
        fail(failure, ran)
    return ran.out.strip()


def rev_on_github(argv: list[str], here: Path) -> str:
    env = consumer_env(here / "unused-cache")
    if argv:
        rev = argv[0]
    else:
        rev = stdout_of(run(["git", "rev-parse", "HEAD"], here, env), "git rev-parse HEAD failed")
    found = run(["gh", "api", f"repos/{REPO}/commits/{rev}", "--jq", ".sha"], here, env)
    problem = sha_problem(rev, found)
    if problem is not None:
        fail(problem, found)
    return found.stdout.strip()


def install(python: str, rev: str, root: Path) -> tuple[Path, dict[str, str], int]:
    """A new consumer project with its own uv cache, nmax added at `rev`: the project, its
    environment and the venv's Python minor version."""
    project, cache = root / "consumer", root / "uv-cache"
    project.mkdir()
    env = consumer_env(cache)
    init = ["uv", "init", "--bare", "--no-workspace", "--name", "consumer", "--python", python]
    _ = stdout_of(run(init, project, env), "uv init failed")
    source = f"git+ssh://git@github.com/{REPO}.git"
    requirement = f"nmax @ {source}@{rev}#subdirectory={SUBDIRECTORY}"
    add = ["uv", "add", "--dev", "--python", python, requirement]
    _ = stdout_of(run(add, project, env, INSTALL_LIMIT), f"uv add of nmax at {rev} failed")
    locked = lock_problem((project / "uv.lock").read_text(), rev)
    if locked is not None:
        fail(locked)
    venv_python = str(project / ".venv" / "bin" / "python")
    probe = "import sys; print(sys.version.split()[0]); print(sys.base_prefix)"
    version, base = stdout_of(run([venv_python, "-c", probe], project, env), "no venv").split("\n")
    managed = stdout_of(run(["uv", "python", "dir"], project, env), "uv python dir failed")
    if not version.startswith(f"{python}.") and version != python:
        fail(f"the consumer's Python is {version}, not {python}")
    if not Path(base).is_relative_to(managed):
        fail(f"the consumer's Python ({base}) isn't uv-managed ({managed})")
    ok(f"uv added nmax at {rev} into a throwaway consumer on uv-managed Python {version}")
    return project, env, int(version.split(".")[1])


def write(project: Path) -> None:
    for name, text in FILES.items():
        path = project / name
        path.parent.mkdir(parents=True, exist_ok=True)
        _ = path.write_text(text)


def checks(project: Path, env: dict[str, str], rev: str, minor: int) -> None:
    venv = project / ".venv"
    python, bin_dir = str(venv / "bin" / "python"), venv / "bin"
    probe = (
        "import json, nmax, nmax._core as c; "
        "print(json.dumps({**c.version(), 'file': nmax.__file__}))"
    )
    probed = run([python, "-c", probe], project, env)
    checked(
        version_problem(probed, rev, venv),
        probed,
        "nmax's commit is the rev, its build has no local-network, and it loads from the venv",
    )
    green = run([python, "-m", "pytest", "tests"], project, env)
    red = run([python, "-m", "pytest", "red/test_toy_red.py"], project, env)
    problem = fast_problem(green, red)
    checked(
        problem,
        red if problem and "red twin" in problem else green,
        "a toy claim's nmax_fast passes; its red twin fails with nmax's red text",
    )
    listcomp = run([python, "-m", "pytest", "tests_listcomp"], project, env)
    checked(
        listcomp_problem(minor, listcomp),
        listcomp,
        f"an assumption made in a list comprehension is refused, as 3.{minor} makes it",
    )
    ratchet = run([str(bin_dir / "nmax-ratchet"), "--", "tests"], project, env)
    checked(ratchet_problem(ratchet), ratchet, f"nmax-ratchet prints {RATCHET_OK!r}")
    guard = [str(bin_dir / "nmax-real-guard"), "--", "tests/test_toy.py", "-rA"]
    guarded = run(guard, project, env)
    checked(
        guard_problem(guarded),
        guarded,
        "nmax-real-guard passes the toy claim's real tier on `real`",
    )
    sourced = run([str(bin_dir / "nmax-real-guard"), "--", "tests_source", "-rA"], project, env)
    checked(
        source_problem(sourced),
        sourced,
        "nmax-real-guard passes tokio's source claim: both quotes fetched over https, found once",
    )


def main(argv: list[str]) -> None:
    here = Path(__file__).resolve().parent
    rev = rev_on_github(argv, here)
    for python in PYTHONS:
        with tempfile.TemporaryDirectory(prefix="nmax-py-smoke-") as tmp:
            project, env, minor = install(python, rev, Path(tmp).resolve())
            write(project)
            checks(project, env, rev, minor)
    print(f"py-smoke: all checks passed for nmax at {rev} on {', '.join(PYTHONS)}")


if __name__ == "__main__":
    main(sys.argv[1:])
