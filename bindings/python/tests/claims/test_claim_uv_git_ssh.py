# Claim:    With uv 0.12.24 and a fresh uv cache, `uv add --dev` of
#           nmax @ git+ssh://git@github.com/techycorp/nullius-maximus.git@<sha>#subdirectory=bindings/python
#           into a new project on uv-managed Python 3.13.11 (A) fetches the repository over SSH;
#           (B) leaves exactly one git checkout of the dependency in the cache, at <sha>, with no
#           local changes; (D) builds with the committed Cargo.lock: the same install, from a local
#           git repo, of a commit whose Cargo.lock doesn't match its manifests fails with cargo's
#           "cannot update the lock file … because --locked was passed to prevent this".
# Scope:    this Mac (darwin-arm64), the user's SSH agent and gh login, rustc 1.99.1, Xcode CLT;
#           <sha> is this checkout's HEAD, which must be on GitHub; each install into a new
#           project with its own fresh uv cache under a temp dir; children run without nmax's own
#           environment: CARGO_TARGET_DIR, CARGO_BUILD_BUILD_DIR, PYO3_PYTHON, VIRTUAL_ENV, every
#           UV_* but the install's own UV_CACHE_DIR, and nmax_source::git::LOCATING_VARS unset.
#           D's stale commit is <sha> with nmax-py's patch version bumped and Cargo.lock left
#           behind, made each run in a clone of this checkout under the temp dir and installed from
#           that local git repo (git+file), not over SSH.
# Relied on by: the consumer install route (writer's call 4) and build.rs's commit (writer's call
#           16), Decision 46.
# Fails if: A, uv's git can't run SSH (`no_ssh`: GIT_SSH_COMMAND=false in the children); B, the
#           cache's checkout has no git data, so build.rs has no commit to read (`no_git_data`:
#           the checkout's `.git` moved out after the install); D, maturin lets cargo update a
#           stale lock (`unlocked`: the same stale commit with `[tool.maturin]`'s `locked = false`).
#           Each a perturbation of the real route, run in the claim's process in the real tier.
# Control:  A's install is D's control: the committed, consistent Cargo.lock installs.
"""The consumer install route (the archive's python-wrapper plan, PY1), declared as an nmax
claim (PY11): `nmax_real` runs it in `just real` under `nmax-real-guard`, never in the gate. The
claim has no faithful stand-in, so its fast tier runs only the unreachable route (a closed
loopback port, ssh in batch mode with a connect timeout, a short install limit), whose install
must not pass. Missing tools, credentials or network fail the
real value (`real() failed`), naming what is missing; it never skips.

D's stale commit is HEAD with only nmax-py's version bumped, so it installs HEAD's own
`[tool.maturin]` (`locked = true`); tests/integration/test_packaging.py also checks that in the
gate.

D's install over SSH is an assumption, `locked_over_ssh`, which the claim depends on.

Worlds considered and not modelled: uv building from a copy of the checkout rather than the
checkout itself (B says only what the cache holds; a copy without git data fails the install
through build.rs, so A's assertion sees it); a checkout at another commit than the rev (B asserts
the commit, but no setup makes uv check out another one). The plan's clause C stays dropped ("As
built: PY1")."""

from __future__ import annotations

import dataclasses
import os
import re
import shutil
import subprocess
import tempfile
from collections.abc import Generator, Iterator, Mapping, Sequence
from dataclasses import dataclass
from pathlib import Path

import pytest

import nmax

pytestmark = pytest.mark.child

REPO = "techycorp/nullius-maximus"
SUBDIRECTORY = "bindings/python"
UV_VERSION = "0.12.24"
PYTHON = "3.13.11"
# Clause D's world: HEAD with nmax-py's version bumped and Cargo.lock left behind, committed on a
# branch of a throwaway clone (a branch, not master, and a conventional message, so git hooks that
# guard master or messages accept it).
PACKAGE_VERSION = re.compile(r'^version = "(\d+)\.(\d+)\.(\d+)"$', re.MULTILINE)
LOCKED = "locked = true"
UNLOCKED = "locked = false"
FIXTURE_BRANCH = "nmax-fixture-stale-lock"
# The unreachable route: a closed loopback port, so no DNS (a resolver answering for any name) or
# `Host *` ProxyCommand can carry it on; ssh in batch mode, so nothing can prompt.
CLOSED_PORT = "127.0.0.1:1"
UNREACHABLE_SSH = "ssh -o BatchMode=yes -o ConnectTimeout=5"
UNREACHABLE_TIMEOUT = 120

INSTALL_TIMEOUT = 1800
TIMEOUT = 120

# nmax_source::git::LOCATING_VARS (crates/nmax-source/src/git.rs).
LOCATING_VARS = frozenset(
    {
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
# What nmax's justfile and `uv run` set, which a consumer's install doesn't have.
NMAX_ENVIRONMENT = frozenset(
    {"CARGO_TARGET_DIR", "CARGO_BUILD_BUILD_DIR", "PYO3_PYTHON", "VIRTUAL_ENV"}
)


def consumer_env(cache: Path, ssh_command: str | None = None) -> dict[str, str]:
    """This process's environment without nmax's own, with `cache` as uv's cache, and
    GIT_SSH_COMMAND as given."""
    kept = {
        name: value
        for name, value in os.environ.items()
        if name not in NMAX_ENVIRONMENT and name not in LOCATING_VARS and not name.startswith("UV_")
    }
    ssh = {} if ssh_command is None else {"GIT_SSH_COMMAND": ssh_command}
    return kept | {"UV_CACHE_DIR": str(cache)} | ssh


def run(
    args: Sequence[str], cwd: Path, env: Mapping[str, str], timeout: int = TIMEOUT
) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        args, cwd=cwd, env=env, capture_output=True, text=True, timeout=timeout, check=False
    )


def shown(result: subprocess.CompletedProcess[str]) -> str:
    return f"exit {result.returncode}\nstdout:\n{result.stdout}\nstderr:\n{result.stderr}"


def stdout_of(result: subprocess.CompletedProcess[str], failure: str) -> str:
    if result.returncode != 0:
        raise RuntimeError(f"{failure}:\n{shown(result)}")
    return result.stdout.strip()


@dataclass(frozen=True)
class Added:
    """One `uv add --dev` of nmax: the project, its uv cache, and uv's result."""

    project: Path
    cache: Path
    result: subprocess.CompletedProcess[str]


@dataclass(frozen=True)
class Route:
    """The install route as the claim drives it: `uv add --dev` of nmax at a rev, over SSH from
    `host`, each into a new project with its own fresh uv cache under `root`."""

    root: Path
    host: str
    sha: str
    # D's world keeps HEAD's `locked = true`; the `unlocked` perturbation sets it false.
    locked: bool = True
    ssh_command: str | None = None
    install_timeout: int = INSTALL_TIMEOUT
    # B's world: each checkout's `.git` moved out of the cache once an install succeeds.
    strip_git: bool = False

    def add(self, rev: str, source: str | None = None) -> Added:
        """`uv add --dev` of nmax at `rev` from `source` (default: over SSH from `host`)."""
        where = Path(tempfile.mkdtemp(prefix="install-", dir=self.root))
        project, cache = where / "consumer", where / "uv-cache"
        project.mkdir()
        env = consumer_env(cache, self.ssh_command)
        _ = stdout_of(
            run(
                [
                    "uv",
                    "init",
                    "--bare",
                    "--no-workspace",
                    "--name",
                    "consumer",
                    "--python",
                    PYTHON,
                ],
                project,
                env,
            ),
            "uv init of the consumer project failed",
        )
        source = source or f"git+ssh://git@{self.host}/{REPO}.git"
        requirement = f"nmax @ {source}@{rev}#subdirectory={SUBDIRECTORY}"
        result = run(
            ["uv", "add", "--dev", "--python", PYTHON, requirement],
            project,
            env,
            timeout=self.install_timeout,
        )
        if self.strip_git and result.returncode == 0:
            for checkout in checkouts(cache):
                _ = shutil.move(checkout / ".git", where / f"moved-git-{checkout.name}")
        return Added(project, cache, result)

    def stale(self) -> tuple[str, str]:
        """D's world: a clone of this checkout under `root`, with one commit on `sha` that bumps
        nmax-py's version and leaves Cargo.lock behind (and, for `unlocked`, sets `locked = false`).
        Its git+file URL and that commit."""
        repo = Path(tempfile.mkdtemp(prefix="stale-", dir=self.root)) / "repo"
        env = consumer_env(self.root / "unused-cache")
        top = stdout_of(
            run(["git", "rev-parse", "--show-toplevel"], Path(__file__).parent, env),
            "git rev-parse --show-toplevel failed",
        )
        _ = stdout_of(run(["git", "clone", "--quiet", top, str(repo)], self.root, env), "clone")
        _ = stdout_of(
            run(["git", "switch", "--quiet", "-c", FIXTURE_BRANCH, self.sha], repo, env), "switch"
        )
        bump_version(repo / SUBDIRECTORY / "Cargo.toml")
        if not self.locked:
            replace_once(repo / SUBDIRECTORY / "pyproject.toml", LOCKED, UNLOCKED)
        who = ["-c", "user.name=nmax fixture", "-c", "user.email=fixture@nmax.invalid"]
        commit = ["git", *who, "-c", "commit.gpgsign=false", "commit", "--quiet", "-am"]
        _ = stdout_of(run([*commit, "test: stale Cargo.lock fixture"], repo, env), "commit")
        rev = stdout_of(run(["git", "rev-parse", "HEAD"], repo, env), "rev-parse")
        return f"git+file://{repo}", rev


def bump_version(manifest: Path) -> None:
    """The package's own `version = \"x.y.z\"` line becomes x.y.(z+1), which Cargo.lock doesn't hold
    and which is a valid Python version too, so maturin gets as far as cargo."""
    text = manifest.read_text()
    found = list(PACKAGE_VERSION.finditer(text))
    if len(found) != 1:
        raise RuntimeError(f"{manifest} has {len(found)} package version lines, not one")
    major, minor, patch = (found[0].group(i) for i in (1, 2, 3))
    bumped = f'version = "{major}.{minor}.{int(patch) + 1}"'
    _ = manifest.write_text(PACKAGE_VERSION.sub(bumped, text))


def replace_once(path: Path, old: str, new: str) -> None:
    text = path.read_text()
    if text.count(old) != 1:
        raise RuntimeError(f"{path} holds {old!r} {text.count(old)} times, not once")
    _ = path.write_text(text.replace(old, new))


def checkouts(cache: Path) -> list[Path]:
    """The git checkouts in uv's cache. uv 0.12.24 keeps them at
    git-v1/checkouts/<repository>/<short commit>/, each beside a `<short commit>.ok` file."""
    return sorted(path for path in (cache / "git-v1" / "checkouts").glob("*/*") if path.is_dir())


def require_tools(*names: str) -> None:
    missing = [name for name in names if shutil.which(name) is None]
    if missing:
        raise RuntimeError(f"the install route's claim needs {', '.join(missing)} on PATH")


def real_route() -> Iterator[Route]:
    """The route to GitHub at this checkout's HEAD, once the tools, gh's access and the commit on
    GitHub are confirmed."""
    require_tools("uv", "git", "gh", "ssh", "cargo")
    here = Path(__file__).parent
    with tempfile.TemporaryDirectory(prefix="nmax-install-route-") as root:
        env = consumer_env(Path(root) / "unused-cache")
        sha = stdout_of(run(["git", "rev-parse", "HEAD"], here, env), "git rev-parse HEAD failed")
        on_github = stdout_of(
            run(["gh", "api", f"repos/{REPO}/commits/{sha}", "--jq", ".sha"], here, env),
            f"GitHub has no commit {sha} in {REPO} (push it first), or gh, auth or network fails",
        )
        if on_github != sha:
            raise RuntimeError(f"GitHub answers {on_github!r} for HEAD {sha}")
        yield Route(Path(root), "github.com", sha)


def unreachable_route() -> Generator[Route]:
    with tempfile.TemporaryDirectory(prefix="nmax-install-route-") as root:
        yield Route(
            Path(root),
            CLOSED_PORT,
            "0" * 40,
            ssh_command=UNREACHABLE_SSH,
            install_timeout=UNREACHABLE_TIMEOUT,
        )


def uv_version(route: Route) -> str:
    """uv's version, from `uv --version` ("uv 0.12.24 (<commit> <date>)")."""
    out = stdout_of(
        run(["uv", "--version"], route.root, consumer_env(route.root / "unused-cache")),
        "uv --version failed",
    )
    return out.split()[1]


UV_OVER_SSH = nmax.subject(
    about="uv over SSH",
    real=real_route,
    unreachable=unreachable_route,
    version_probe=uv_version,
)


locked_over_ssh = nmax.assumption(
    "locked_over_ssh",
    about="uv over SSH",
    statement=(
        "a consumer's `uv add` of nmax over git+ssh builds with the committed Cargo.lock, as "
        "the same install from a local git repo does (clause D)"
    ),
    context=(
        "maturin and cargo build from uv's checkout whatever transport fetched it; formed "
        "2026-12-11 with uv 0.12.24 from D's green runs over SSH on the archive's fixture "
        "branches (the archive's python-wrapper plan, 'As built: PY1') and D's runs from "
        "a local repo here; no fixture branch is pushed to this repo, so nothing tests it over SSH"
    ),
)


@nmax.perturbation(UV_OVER_SSH)
def no_ssh(real: Route) -> Route:
    return dataclasses.replace(real, ssh_command="false")


@nmax.perturbation(UV_OVER_SSH)
def no_git_data(real: Route) -> Route:
    return dataclasses.replace(real, strip_git=True)


@nmax.perturbation(UV_OVER_SSH)
def unlocked(real: Route) -> Route:
    return dataclasses.replace(real, locked=False)


@nmax.claim(
    UV_OVER_SSH,
    clauses={
        "A": (
            f"`uv add --dev` of nmax over git+ssh at a commit, into a new project on uv-managed "
            f"Python {PYTHON}, fetches the repository over SSH"
        ),
        "B": (
            "it leaves exactly one git checkout of the dependency in the fresh cache, at the "
            "commit, with no local changes"
        ),
        "D": (
            "it builds with the committed Cargo.lock: the same install, from a local git repo, "
            "of a commit whose Cargo.lock doesn't match its manifests fails with cargo's "
            "--locked refusal"
        ),
    },
    scope=(
        "this Mac (darwin-arm64), the user's SSH agent and gh login, rustc 1.99.1, Xcode CLT; "
        "the commit is this checkout's HEAD, on GitHub; each install into a new project with its "
        "own fresh uv cache under a temp dir, without nmax's own environment; D's stale commit "
        "made each run in a clone under the temp dir and installed from it, not over SSH"
    ),
    version=f"={UV_VERSION}",
    control=None,
    fails_if={"A": [no_ssh], "B": [no_git_data], "D": [unlocked]},
    needs={"B": ["A"], "D": ["A"]},
    depends_on=[locked_over_ssh],
)
def installs_over_ssh(route: Route, t: nmax.Run) -> None:
    added = route.add(route.sha)
    with t.clause("A") as fetched:
        assert added.result.returncode == 0, f"uv add over git+ssh failed:\n{shown(added.result)}"
        python = added.project / ".venv" / "bin" / "python"
        env = consumer_env(added.cache)
        probe = "import sys; print(sys.version.split()[0]); print(sys.base_prefix)"
        ran = run([str(python), "-c", probe], added.project, env)
        version, base = stdout_of(ran, "the consumer's Python can't run").split("\n")
        assert version == PYTHON
        managed = stdout_of(run(["uv", "python", "dir"], added.project, env), "uv python dir")
        assert Path(base).is_relative_to(managed), f"{base} isn't uv-managed ({managed})"
    if not fetched.passed:
        return
    with t.clause("B"):
        found = checkouts(added.cache)
        assert len(found) == 1, f"expected exactly one git checkout, found {found}"
        # The ceiling keeps git from finding a repository above the checkout.
        git_env = consumer_env(added.cache) | {"GIT_CEILING_DIRECTORIES": str(found[0].parent)}
        head = run(["git", "rev-parse", "HEAD"], found[0], git_env)
        assert (head.returncode, head.stdout.strip()) == (0, route.sha), shown(head)
        status = run(["git", "status", "--porcelain"], found[0], git_env)
        assert (status.returncode, status.stdout) == (0, ""), shown(status)
    source, stale_rev = route.stale()
    stale = route.add(stale_rev, source).result
    with t.clause("D"):
        assert stale.returncode != 0, f"the stale Cargo.lock installed:\n{shown(stale)}"
        assert "cannot update the lock file" in stale.stderr, shown(stale)
        assert "because --locked was passed to prevent this" in stale.stderr, shown(stale)


def test_the_unreachable_route_must_be_refused_by_ssh_without_dns_or_a_prompt() -> None:
    """The fast tier's install must end at ssh's own refusal: a closed loopback port (no DNS, so
    no resolver that answers for `.invalid` and no `Host *` ProxyCommand can carry it on), in
    batch mode (no prompt). Runs in the weekly slow-python (a `child` module)."""
    made = unreachable_route()
    try:
        route = next(made)
        added = route.add(route.sha)
    finally:
        made.close()
    assert added.result.returncode != 0, shown(added.result)
    assert "ssh: connect to host 127.0.0.1 port 1: Connection refused" in added.result.stderr, (
        shown(added.result)
    )
    assert route.ssh_command is not None
    assert "BatchMode=yes" in route.ssh_command.split()
