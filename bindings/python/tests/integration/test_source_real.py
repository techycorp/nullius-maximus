"""A source claim's real tier through the binding (PY10; the counterpart of
bindings/node/ts/tests/integration/source-real.test.ts), against a local HTTP server on a thread of
this process, by the `local-network` build's `source_real_local`, which allows http and moves GitHub
raw fetches to the server; the sequencing is the Rust claim's (`nmax-source`). The server answers
only because the binding releases the GIL while it fetches. Each server serves under its own random
path prefix: the local fetcher is one per process, and keeps every URL's result."""

import tempfile
import threading
import uuid
from collections import Counter
from collections.abc import Callable, Iterator, Mapping
from dataclasses import dataclass
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import pytest

from nmax import _core
from nmax._dto import SourceClaimData, SourceData

SHA = "d64421a1fcd56d17b6a6347935246fbd22052b74"


@dataclass(frozen=True)
class Reply:
    status: int
    type: str | None = None
    body: str = ""
    location: str | None = None


@dataclass(frozen=True)
class Site:
    base: str
    hits: Counter[str]

    def url(self, path: str) -> str:
        return f"{self.base}{path}"


Serve = Callable[[Mapping[str, Reply]], Site]


@pytest.fixture
def serve() -> Iterator[Serve]:
    """Starts a local server answering routes (paths under its prefix), 404 otherwise, on a
    thread; each is shut down after the test."""
    servers: list[ThreadingHTTPServer] = []

    def start(routes: Mapping[str, Reply]) -> Site:
        prefix = f"/{uuid.uuid4()}"
        hits: Counter[str] = Counter()

        class Handler(BaseHTTPRequestHandler):
            def do_GET(self) -> None:
                path = self.path.removeprefix(prefix)
                hits[path] += 1
                found = routes.get(path) if self.path.startswith(prefix) else None
                reply = found or Reply(404)
                self.send_response(reply.status)
                self.send_header("Connection", "close")
                if reply.type is not None:
                    self.send_header("Content-Type", reply.type)
                if reply.location is not None:
                    self.send_header("Location", f"{prefix}{reply.location}")
                body = reply.body.encode()
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                _ = self.wfile.write(body)

            def log_message(self, format: str, *args: object) -> None:  # pyright: ignore[reportImplicitOverride]
                pass

        server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        servers.append(server)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        return Site(f"http://127.0.0.1:{server.server_address[1]}{prefix}", hits)

    yield start
    for server in servers:
        server.shutdown()
        server.server_close()


@pytest.fixture
def no_repo() -> Iterator[str]:
    """A directory in no git repository, so no own repo refuses anything."""
    with tempfile.TemporaryDirectory(prefix="nmax-py10-") as d:
        yield d


def claim_of(id: str, sources: list[SourceData]) -> SourceClaimData:
    return {
        "id": id,
        "about": "toy:docs",
        "header": {
            "stated": {"kind": "statement", "statement": "quota exhaustion is refused"},
            "scope": "a toy page served in this test process",
            "version": {"kind": "any"},
            "depends_on": [],
        },
        "sources": sources,
    }


HEADER = (
    "quota exhaustion is refused\n  scope: a toy page served in this test process\n  version: any"
)

DOCS = {
    f"/o/r/{SHA}/src/x.rs": Reply(200, "text/plain; charset=utf-8", "one\ntwo three\nfour\nfive"),
    "/docs": Reply(
        200, "text/html; charset=utf-8", "<html><body><p>over your quota</p></body></html>"
    ),
    "/moved": Reply(302, location="/docs"),
}


def test_source_real_local_must_print_the_block_with_fetched_redirected_and_lines(
    serve: Serve, no_repo: str
) -> None:
    site = serve(DOCS)
    blob = f"https://github.com/o/r/blob/{SHA}/src/x.rs"
    claim = claim_of(
        "geo_docs",
        [
            {"url": blob, "quote": "three four"},
            {"url": site.url("/moved"), "quote": "over your quota"},
        ],
    )
    judged = _core.source_real_local(claim, no_repo, site.url(""))
    assert judged["block"] == "\n".join(
        [
            f"nmax: geo_docs: {HEADER}",
            f"  source 1: {blob}",
            f"    fetched as {site.url(f'/o/r/{SHA}/src/x.rs')}",
            '    quote: "three four"',
            f"    found once, at {blob}#L2-L3",
            f"  source 2: {site.url('/moved')}",
            f"    redirected to {site.url('/docs')}",
            '    quote: "over your quota"',
            "    found once",
        ]
    )
    assert judged["green"] is True
    assert judged["failure"] is None


def test_source_real_local_must_be_red_with_the_header_and_each_failing_sources_reason(
    serve: Serve, no_repo: str
) -> None:
    site = serve(DOCS)
    claim = claim_of(
        "geo_docs",
        [
            {"url": site.url("/docs"), "quote": "over your quota"},
            {"url": site.url("/docs"), "quote": "under your quota"},
        ],
    )
    judged = _core.source_real_local(claim, no_repo, site.url(""))
    assert judged["green"] is False
    assert judged["failure"] == (
        f"{HEADER}\nthe claim's evidence doesn't hold:\n  the real system: needs a pass, got an "
        f'assertion failure ({site.url("/docs")}: quote not found: "under your quota")'
    )
    assert judged["block"] is not None
    assert (
        f'  source 2: {site.url("/docs")}\n    quote: "under your quota"\n    quote not found'
        in judged["block"]
    )


def test_source_real_local_must_fetch_a_url_once_per_process_across_claims(
    serve: Serve, no_repo: str
) -> None:
    site = serve({"/once": Reply(200, "text/plain", "the words, once")})
    first = _core.source_real_local(
        claim_of("first", [{"url": site.url("/once"), "quote": "the words"}]), no_repo, site.url("")
    )
    second = _core.source_real_local(
        claim_of("second", [{"url": site.url("/once"), "quote": "once"}]), no_repo, site.url("")
    )
    assert [first["green"], second["green"]] == [True, True]
    assert site.hits["/once"] == 1


def test_source_real_local_must_refuse_a_raw_base_that_isnt_a_url(no_repo: str) -> None:
    blob = f"https://github.com/o/r/blob/{SHA}/src/x.rs"
    with pytest.raises(_core.BindingError, match=r'^nmax: raw_base "not a url": '):
        _ = _core.source_real_local(
            claim_of("geo_docs", [{"url": blob, "quote": "x"}]), no_repo, "not a url"
        )


def test_the_no_repo_directory_must_be_outside_any_repository(no_repo: str) -> None:
    """The fixture's premise: the temp dir has no `.git` above it up to the root."""
    assert not any((p / ".git").exists() for p in [Path(no_repo), *Path(no_repo).parents])
