"""A source claim's generated `nmax_real` (PY10; the counterpart of
bindings/node/ts/tests/integration/source-generated-real.test.ts), in child pytests under
`NMAX_REAL=1`:

- red, with the shipped `source_real` (https only): the fixture starts a local TCP server that
  speaks no TLS and drops each connection, so the fetch fails without leaving the machine; the
  item fails with the core's red text and the block, on stderr, shows the failed fetch;
- green: the fixture's conftest stands the `local-network` build's `source_real_local` in for
  `nmax._core.source_real` (a stand-in of nmax's own binding), which fetches a GitHub source's
  raw file from the fixture's local HTTP server; the block goes to the summary section.

The fixture directories are in no git repository."""

import os
import re
import subprocess
import sys
import tempfile
from collections.abc import Mapping
from pathlib import Path

import pytest

pytestmark = pytest.mark.child

SHA = "d64421a1fcd56d17b6a6347935246fbd22052b74"

GIT = {
    "GIT_CONFIG_GLOBAL": "/dev/null",
    "GIT_CONFIG_NOSYSTEM": "1",
    "GIT_CEILING_DIRECTORIES": os.path.realpath(tempfile.gettempdir()),
}

HEADER = "the docs say so\n  scope: a fixture\n  version: any"


def write(root: Path, files: Mapping[str, str]) -> None:
    for name, text in files.items():
        _ = (root / name).write_text(text)


def pytest_child(root: Path) -> subprocess.CompletedProcess[str]:
    clean = {k: v for k, v in os.environ.items() if not k.startswith("PYTEST_")}
    return subprocess.run(
        [sys.executable, "-m", "pytest", "-p", "nmax", "-p", "no:cacheprovider", "-rA"],
        cwd=root,
        env=clean | GIT | {"PYTEST_DISABLE_PLUGIN_AUTOLOAD": "1", "NMAX_REAL": "1"},
        capture_output=True,
        text=True,
        timeout=60,
    )


DROPPING = """\
import socket
import threading

import nmax

listener = socket.create_server(("127.0.0.1", 0))


def drop():
    while True:
        conn, _ = listener.accept()
        conn.close()


threading.Thread(target=drop, daemon=True).start()
PORT = listener.getsockname()[1]

docs_say_so = nmax.source(
    "docs_say_so",
    about="toy:docs",
    statement="the docs say so",
    scope="a fixture",
    version="any",
    sources=[{"url": f"https://127.0.0.1:{PORT}/docs", "quote": "the words"}],
)
"""


def test_nmax_real_must_be_red_with_the_header_and_show_the_failed_fetch_on_stderr(
    tmp_path: Path,
) -> None:
    write(tmp_path, {"test_s.py": DROPPING})
    child = pytest_child(tmp_path)
    out = child.stdout
    assert child.returncode == 1, out + child.stderr
    assert "PASSED test_s.py::docs_say_so::nmax_fast" in out
    assert f"FAILED test_s.py::docs_say_so::nmax_real - {HEADER.splitlines()[0]}" in out
    assert f"{HEADER}\nthe claim's evidence doesn't hold:\n" in out
    assert re.search(
        r"Captured stderr call -+\n(?:.*\n)*?  source 1: https://127\.0\.0\.1:\d+/docs\n"
        + r'    quote: "the words"\n    fetch failed at https://127\.0\.0\.1:\d+/docs: ',
        out,
    ), out


LOCAL = """\
import http.server
import threading

import nmax._core


class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        body = b"one\\nthe words\\nthree"
        self.send_response(200)
        self.send_header("Connection", "close")
        self.send_header("Content-Type", "text/plain")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *args):
        pass


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
threading.Thread(target=server.serve_forever, daemon=True).start()
RAW_BASE = f"http://127.0.0.1:{server.server_address[1]}"
local = nmax._core.source_real_local
nmax._core.source_real = lambda claim, directory: local(claim, directory, RAW_BASE)
"""

GREEN = f"""\
import nmax

docs_say_so = nmax.source(
    "docs_say_so",
    about="github:o/r",
    statement="the docs say so",
    scope="a fixture",
    version="any",
    sources=[{{"url": "https://github.com/o/r/blob/{SHA}/src/x.txt", "quote": "the words"}}],
)
"""


def test_nmax_real_must_put_a_green_block_in_the_summary_section(tmp_path: Path) -> None:
    write(tmp_path, {"conftest.py": LOCAL, "test_s.py": GREEN})
    child = pytest_child(tmp_path)
    out = child.stdout
    assert child.returncode == 0, out + child.stderr
    assert "PASSED test_s.py::docs_say_so::nmax_real" in out
    assert re.search(
        r"=+ nmax =+\n(?:.*\n)*?nmax: test_s::docs_say_so: the docs say so\n"
        + rf"  scope: a fixture\n  version: any\n  source 1: https://github\.com/o/r/blob/{SHA}"
        + rf"/src/x\.txt\n    fetched as http://127\.0\.0\.1:\d+/o/r/{SHA}/src/x\.txt\n"
        + rf'    quote: "the words"\n    found once, at https://github\.com/o/r/blob/{SHA}'
        + r"/src/x\.txt#L2\n",
        out,
    ), out
