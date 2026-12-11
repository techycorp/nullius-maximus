"""A source claim's real tier and Python's signals (PY10), each in a child Python under a hard
limit, so an interrupt can't reach the gate's session and a hang fails instead of blocking:

- Ctrl-C ends the call before the next fetch: the local server's handler, on the first request,
  sends SIGINT to the main thread and only then answers, so the signal is pending when the first
  fetch returns, whatever the scheduling; the call raises `KeyboardInterrupt` and the server saw
  exactly one request.
- A call on the main thread returns while git runs and its exit raises SIGCHLD, a Python handler
  for SIGCHLD installed (RB9's livelock on Ruby, where SIGCHLD's handler interrupted the call):
  a handler that doesn't raise doesn't end the call, and nothing retries it."""

import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import cast

import pytest

pytestmark = pytest.mark.child

GIT = {
    "GIT_CONFIG_GLOBAL": "/dev/null",
    "GIT_CONFIG_NOSYSTEM": "1",
    "GIT_CEILING_DIRECTORIES": os.path.realpath(tempfile.gettempdir()),
}

# argv: the directory the claim is declared in, then the mode: "interrupt" (SIGINT), "alarm"
# (SIGALRM, its handler raising TimeoutError), "alarm-base" (its handler raising a BaseException
# subclass, as pytest-timeout's signal method raises pytest's `Failed`) or "sigchld". Prints a
# JSON object: what the call raised as "<type>: <message>" (or None), whether it came back green,
# and each path requested.
CHILD = """
import json, signal, sys, threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from nmax import _core

directory, mode = sys.argv[1], sys.argv[2]
hits = []
SIGNALS = {"interrupt": signal.SIGINT, "alarm": signal.SIGALRM, "alarm-base": signal.SIGALRM}


class Expired(BaseException):
    pass


def alarm(signum, frame):
    raise TimeoutError("the test's time is up")


def alarm_base(signum, frame):
    raise Expired("the test's time is up")


if mode == "alarm":
    signal.signal(signal.SIGALRM, alarm)
if mode == "alarm-base":
    signal.signal(signal.SIGALRM, alarm_base)

class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        hits.append(self.path)
        if mode in SIGNALS and len(hits) == 1:
            signal.pthread_kill(threading.main_thread().ident, SIGNALS[mode])
        body = b"the words"
        self.send_response(200)
        self.send_header("Connection", "close")
        self.send_header("Content-Type", "text/plain")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *args):
        pass

server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
threading.Thread(target=server.serve_forever, daemon=True).start()
base = f"http://127.0.0.1:{server.server_address[1]}"
if mode == "sigchld":
    signal.signal(signal.SIGCHLD, lambda *_: None)
paths = ["/a", "/b", "/c"] if mode in SIGNALS else ["/b"]
claim = {
    "id": "three",
    "about": "toy:docs",
    "header": {
        "stated": {"kind": "statement", "statement": "the words are there"},
        "scope": "a toy page",
        "version": {"kind": "any"},
        "depends_on": [],
    },
    "sources": [{"url": base + p, "quote": "the words"} for p in paths],
}
result = {"raised": None, "green": None}
try:
    result["green"] = _core.source_real_local(claim, directory, base)["green"]
except BaseException as e:
    result["raised"] = f"{type(e).__name__}: {e}"
result["hits"] = hits
print(json.dumps(result))
"""


def child(directory: Path, mode: str) -> dict[str, object]:
    done = subprocess.run(
        [sys.executable, "-c", CHILD, str(directory), mode],
        env=os.environ | GIT,
        capture_output=True,
        text=True,
        timeout=20,
        check=True,
    )
    return cast(dict[str, object], json.loads(done.stdout))


def test_source_real_must_raise_a_pending_keyboard_interrupt_before_the_next_fetch(
    tmp_path: Path,
) -> None:
    assert child(tmp_path, "interrupt") == {
        "raised": "KeyboardInterrupt: ",
        "green": None,
        "hits": ["/a"],
    }


@pytest.mark.parametrize(
    ("mode", "raised"),
    [
        pytest.param("alarm", "TimeoutError: the test's time is up", id="timeout-error"),
        pytest.param("alarm-base", "Expired: the test's time is up", id="base-exception"),
    ],
)
def test_source_real_must_raise_a_signal_handlers_own_exception_before_the_next_fetch(
    tmp_path: Path, mode: str, raised: str
) -> None:
    """A test timeout's SIGALRM handler (pytest-timeout's signal method) raises its own exception:
    the call raises that one, unwrapped, not a `KeyboardInterrupt`."""
    assert child(tmp_path, mode) == {"raised": raised, "green": None, "hits": ["/a"]}


def test_source_real_must_return_on_the_main_thread_though_git_raises_sigchld(
    tmp_path: Path,
) -> None:
    _ = subprocess.run(
        ["git", "init", "-q"], cwd=tmp_path, env=os.environ | GIT, timeout=60, check=True
    )
    _ = subprocess.run(
        ["git", "remote", "add", "origin", "git@github.com:o/r.git"],
        cwd=tmp_path,
        env=os.environ | GIT,
        timeout=60,
        check=True,
    )
    assert child(tmp_path, "sigchld") == {"raised": None, "green": True, "hits": ["/b"]}
