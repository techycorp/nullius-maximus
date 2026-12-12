# Claim:    under CPython 3.13.11, a `source_real` call made on a thread other than the main
#           thread isn't ended by a signal whose handler raises: every fetch runs and the call
#           returns its result, while the handler's exception is raised in the main thread.
# Scope:    pyo3 0.28.2, the gate's `local-network` build's `source_real_local`
#           (`source_real`'s code with a local fetcher) against a local server, in a child
#           Python under a 20 s limit; SIGINT sent with `signal.pthread_kill` to the main thread
#           from the server's handler, before it answers the first of three requests;
#           darwin-arm64 (macOS 15), and linux-x64 and linux-arm64 (ubuntu-24.04, glibc 2.39),
#           the (1) and (2) reds below seen on each (Linux in CI run 48912661476, 2026-12-12).
# Relied on by: product.md §8's Python (PY10) row: Ctrl-C ends a `source_real` call on the main
#           thread before its next fetch, and one on another thread only once it returns
#           (`src/source.rs`'s cancel check calls `check_signals`, which runs handlers only on
#           the main thread).
# Fails if: (1) a handler's exception reached the calling thread's cancel check (CPython running
#           handlers off the main thread, or pyo3's `check_signals` raising there): the call ends
#           after the first fetch, and the `hits` assertion sees one request, not three; seen
#           with a stand-in, the binding's cancel check made to cancel after one fetch.
#           (2) the exception reached the calling thread once the fetches were done (raised on
#           the call's return): all three requests arrive and the main thread gets its
#           `KeyboardInterrupt`, but the `worker` assertion sees the call raise, not return
#           green; seen with a stand-in, the binding made to raise `KeyboardInterrupt` after
#           the fetches.
# Control:  the `main` assertion plays two roles: it is the statement's last clause (the
#           handler's exception is raised in the main thread) and the control (the signal was
#           sent and handled, so the other two assertions don't pass for want of a signal). It
#           has no wrong world of its own here.

import json
import subprocess
import sys
from pathlib import Path
from typing import cast

import pytest

pytestmark = pytest.mark.child

# argv: a directory in no git repository. Prints a JSON object: what the worker's call returned
# or raised, what the main thread raised while joining it, and each path requested.
CHILD = """
import json, signal, sys, threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from nmax import _core

directory = sys.argv[1]
hits = []

class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        hits.append(self.path)
        if len(hits) == 1:
            signal.pthread_kill(threading.main_thread().ident, signal.SIGINT)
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
claim = {
    "id": "three",
    "about": "toy:docs",
    "header": {
        "stated": {"kind": "statement", "statement": "the words are there"},
        "scope": "a toy page",
        "version": {"kind": "any"},
        "depends_on": [],
    },
    "sources": [{"url": base + p, "quote": "the words"} for p in ["/a", "/b", "/c"]],
}
result = {"worker": None, "main": None}

def work():
    try:
        result["worker"] = {"green": _core.source_real_local(claim, directory, base)["green"]}
    except BaseException as e:
        result["worker"] = {"raised": type(e).__name__}

worker = threading.Thread(target=work)
# One signal is sent, only once the worker's first request reaches the server, so the handler
# can raise only inside this `try`.
try:
    worker.start()
    worker.join()
except KeyboardInterrupt as e:
    result["main"] = type(e).__name__
    worker.join()
result["hits"] = hits
print(json.dumps(result))
"""


def test_a_source_real_call_off_the_main_thread_must_run_every_fetch_despite_sigint(
    tmp_path: Path,
) -> None:
    done = subprocess.run(
        [sys.executable, "-c", CHILD, str(tmp_path)],
        capture_output=True,
        text=True,
        timeout=20,
        check=True,
    )
    got = cast(dict[str, object], json.loads(done.stdout))
    assert got["main"] == "KeyboardInterrupt", got
    assert got["hits"] == ["/a", "/b", "/c"], got
    assert got["worker"] == {"green": True}, got
