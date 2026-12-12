"""The wheel a consumer installs (P2's plan, 2.4): one stable-ABI wheel per platform.

`scripts/build-wheel` from HEAD's pyproject.toml, as the release builds it (`maturin build` with
scripts/remap-rustflags' flags; P2's plan, 2.6): a `cp310-abi3` wheel that any CPython from 3.10
imports, its metadata requiring 3.10, naming the repository, carrying LICENSE and
THIRD-PARTY-NOTICES under `.dist-info/licenses/`, and its extension holding no build-machine path
(scripts/path-check). build-wheel refuses CARGO_ENCODED_RUSTFLAGS, which cargo reads in place of
RUSTFLAGS.
"""

import os
import re
import subprocess
import sys
import zipfile
from email.message import Message
from email.parser import Parser
from pathlib import Path

import pytest

pytestmark = pytest.mark.child

CRATE = Path(__file__).resolve().parents[2]
ROOT = CRATE.parents[1]
BUILD_WHEEL = ROOT / "scripts" / "build-wheel"
REPOSITORY = "https://github.com/techycorp/nullius-maximus"


@pytest.fixture(scope="module")
def wheel(tmp_path_factory: pytest.TempPathFactory) -> Path:
    """The release build's wheel, built once for this module: a release compile takes minutes."""
    out = tmp_path_factory.mktemp("wheel")
    build = subprocess.run(
        [str(BUILD_WHEEL), sys.executable, "--out", str(out), "--interpreter", sys.executable],
        cwd=CRATE,
        capture_output=True,
        text=True,
        timeout=1800,
        check=False,
    )
    assert build.returncode == 0, build.stderr
    wheels = sorted(out.glob("*.whl"))
    assert len(wheels) == 1, wheels
    return wheels[0]


def dist_info(wheel: Path, name: str) -> str:
    """The text of `.dist-info/<name>` in `wheel`, which must hold exactly one."""
    with zipfile.ZipFile(wheel) as archive:
        pattern = rf"nmax-[^/]+\.dist-info/{re.escape(name)}"
        found = [entry for entry in archive.namelist() if re.fullmatch(pattern, entry)]
        assert len(found) == 1, (name, archive.namelist())
        return archive.read(found[0]).decode()


def headers(text: str) -> Message:
    return Parser().parsestr(text)


def test_the_wheel_must_ship_exactly_the_files_wheel_files_txt_lists(wheel: Path) -> None:
    version = headers(dist_info(wheel, "METADATA"))["Version"]
    assert version
    listed = (CRATE / "wheel-files.txt").read_text().replace("{version}", version).split()
    with zipfile.ZipFile(wheel) as archive:
        shipped = [entry for entry in archive.namelist() if not entry.endswith("/")]
    assert len(shipped) > 0
    assert sorted(shipped) == sorted(listed)


def test_the_wheel_must_be_tagged_cp310_abi3(wheel: Path) -> None:
    tags = headers(dist_info(wheel, "WHEEL")).get_all("Tag") or []
    assert len(tags) == 1, tags
    assert tags[0].startswith("cp310-abi3-"), tags
    assert "-cp310-abi3-" in wheel.name, wheel.name


def test_the_wheel_must_require_python_3_10(wheel: Path) -> None:
    assert headers(dist_info(wheel, "METADATA")).get_all("Requires-Python") == [">=3.10"]


def test_the_wheel_must_name_the_repository(wheel: Path) -> None:
    urls = headers(dist_info(wheel, "METADATA")).get_all("Project-URL") or []
    assert f"Repository, {REPOSITORY}" in urls, urls


@pytest.mark.parametrize(
    "name",
    [pytest.param("LICENSE", id="license"), pytest.param("THIRD-PARTY-NOTICES", id="notices")],
)
def test_the_wheel_must_carry_the_file_under_licenses(wheel: Path, name: str) -> None:
    assert dist_info(wheel, f"licenses/{name}") == (CRATE / name).read_text()


def test_the_wheel_extension_must_hold_remapped_paths_and_no_build_machine_path(
    wheel: Path, tmp_path: Path
) -> None:
    with zipfile.ZipFile(wheel) as archive:
        found = [entry for entry in archive.namelist() if entry.endswith("_core.abi3.so")]
        assert found == ["nmax/_core.abi3.so"], archive.namelist()
        extension = Path(archive.extract(found[0], tmp_path))
    check = subprocess.run(
        [
            str(ROOT / "scripts" / "path-check"),
            "--root",
            str(ROOT),
            "--expect-remapped",
            str(extension),
        ],
        capture_output=True,
        text=True,
        timeout=60,
        check=False,
    )
    assert check.stderr == ""
    assert check.stdout == "path-check: ok (1 file)\n"
    assert check.returncode == 0


def overridden(name: str) -> str:
    return (
        f"build-wheel: {name} is set, and the RUSTFLAGS this build sets would make cargo ignore "
        "it; unset it, or move its flags into RUSTFLAGS\n"
    )


REFUSALS = [
    pytest.param(
        "CARGO_ENCODED_RUSTFLAGS",
        (
            "build-wheel: CARGO_ENCODED_RUSTFLAGS is set, and cargo would read it in place of "
            "RUSTFLAGS, dropping the path remap; unset it\n"
        ),
        id="encoded",
    ),
    pytest.param("CARGO_BUILD_RUSTFLAGS", overridden("CARGO_BUILD_RUSTFLAGS"), id="build"),
    pytest.param(
        "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS",
        overridden("CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS"),
        id="target",
    ),
]


@pytest.mark.parametrize(("name", "message"), REFUSALS)
def test_build_wheel_must_refuse_a_rustflags_source_rustflags_would_drop(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, name: str, message: str
) -> None:
    monkeypatch.setenv(name, "--cfg=nmax_probe")
    refused = subprocess.run(
        [str(BUILD_WHEEL), sys.executable, "--out", str(tmp_path), "--interpreter", sys.executable],
        cwd=CRATE,
        capture_output=True,
        text=True,
        timeout=1800,
        check=False,
    )
    assert refused.stderr == message
    assert refused.returncode == 1
    assert list(tmp_path.glob("*.whl")) == []


def test_build_wheel_must_run_the_maturin_beside_the_python_it_is_given(tmp_path: Path) -> None:
    # `python -m maturin` runs the first maturin script in any sysconfig scheme, a user's
    # ~/.local/bin included, which can be another version than the venv's locked one.
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir()
    record = tmp_path / "maturin-args"
    _ = (bin_dir / "python").write_text("#!/bin/sh\nexit 3\n")
    _ = (bin_dir / "maturin").write_text(f'#!/bin/sh\nprintf "%s\\n" "$@" > {record}\n')
    for script in bin_dir.iterdir():
        script.chmod(0o755)
    ran = subprocess.run(
        [str(BUILD_WHEEL), str(bin_dir / "python"), "--out", str(tmp_path)],
        cwd=CRATE,
        capture_output=True,
        text=True,
        timeout=60,
        check=False,
    )
    assert record.exists(), ran.stderr
    assert record.read_text().split("\n")[:3] == ["build", "--release", "--locked"]
    assert ran.returncode == 0


def fake_bin(directory: Path, scripts: dict[str, str]) -> Path:
    """A directory of executable shell scripts, by name."""
    directory.mkdir()
    for name, body in scripts.items():
        _ = (directory / name).write_text(f"#!/bin/sh\n{body}\n")
        (directory / name).chmod(0o755)
    return directory


def build_wheel(
    python: str, out: Path, first_on_path: Path | None = None
) -> subprocess.CompletedProcess[str]:
    """build-wheel with PYTHON `python`, and `first_on_path` put before PATH's other directories."""
    env = (
        None
        if first_on_path is None
        else {**os.environ, "PATH": f"{first_on_path}:{os.environ['PATH']}"}
    )
    return subprocess.run(
        [str(BUILD_WHEEL), python, "--out", str(out)],
        cwd=CRATE,
        capture_output=True,
        text=True,
        timeout=60,
        check=False,
        env=env,
    )


def test_build_wheel_must_refuse_a_python_without_a_maturin_beside_it(tmp_path: Path) -> None:
    bin_dir = fake_bin(tmp_path / "bin", {"python": "exit 3"})
    refused = build_wheel(str(bin_dir / "python"), tmp_path)
    assert (
        refused.stderr == f"build-wheel: no maturin beside the python given, at {bin_dir}/maturin\n"
    )
    assert refused.returncode == 2


def test_build_wheel_must_find_a_bare_python_on_path(tmp_path: Path) -> None:
    record = tmp_path / "maturin-args"
    bin_dir = fake_bin(
        tmp_path / "bin", {"python": "exit 3", "maturin": f'printf "%s\\n" "$@" > {record}'}
    )
    ran = build_wheel("python", tmp_path, first_on_path=bin_dir)
    assert record.exists(), ran.stderr
    assert record.read_text().split("\n")[:3] == ["build", "--release", "--locked"]
    assert ran.returncode == 0


def test_build_wheel_must_refuse_a_bare_python_not_on_path(tmp_path: Path) -> None:
    refused = build_wheel("nmax-no-such-python", tmp_path)
    assert refused.stderr == "build-wheel: nmax-no-such-python isn't on PATH\n"
    assert refused.returncode == 2
