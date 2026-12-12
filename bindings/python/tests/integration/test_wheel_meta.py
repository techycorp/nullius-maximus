"""The wheel a consumer installs (P2's plan, 2.4): one stable-ABI wheel per platform.

`maturin build` from HEAD's pyproject.toml, as the release builds it: a `cp310-abi3` wheel that
any CPython from 3.10 imports, its metadata requiring 3.10, naming the repository, and carrying
LICENSE and THIRD-PARTY-NOTICES under `.dist-info/licenses/`.
"""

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
REPOSITORY = "https://github.com/techycorp/nullius-maximus"


@pytest.fixture(scope="module")
def wheel(tmp_path_factory: pytest.TempPathFactory) -> Path:
    """The release build's wheel, built once for this module: a release compile takes minutes."""
    out = tmp_path_factory.mktemp("wheel")
    build = subprocess.run(
        [
            sys.executable,
            "-m",
            "maturin",
            "build",
            "--release",
            "--locked",
            "--out",
            str(out),
            "--interpreter",
            sys.executable,
        ],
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
