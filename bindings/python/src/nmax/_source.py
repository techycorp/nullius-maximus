"""A source claim's tiers (TS's `run-source.ts`): through the binding, which runs the Rust claim's
sequencing in `nmax-source` with the GIL released: the URL rules and the own-repo rule asked of
git in the declaring module's directory; in the real tier, every page fetched once per process
and each quote matched."""

from __future__ import annotations

from dataclasses import dataclass

from nmax import _core
from nmax._dto import SourceClaimData
from nmax._plain import dependency
from nmax._records import SourceClaim
from nmax._runner import Tier


@dataclass(frozen=True)
class SourceReport:
    """A source claim's tier: green, or the red text (the header, then the failure); and the
    real tier's block once the sources were fetched."""

    green: bool
    message: str | None
    block: str | None


def source_data(s: SourceClaim) -> SourceClaimData:
    """A source claim as the binding's plain data."""
    return {
        "id": s.id,
        "about": s.about,
        "header": {
            "stated": {"kind": "statement", "statement": s.statement},
            "scope": s.scope,
            "version": s.version,
            "depends_on": [dependency(a) for a in s.depends_on],
        },
        "sources": [{"url": p.url, "quote": p.quote} for p in s.sources],
    }


def run_source(s: SourceClaim, tier: Tier, directory: str) -> SourceReport:
    """`s`'s `tier`, its own repo asked of git in `directory`: the fast tier network-free, the
    real tier against the web. The binding's calls are looked up when called, so nmax's own tests
    can stand `source_real_local` in for `source_real` in a child pytest's conftest."""
    data = source_data(s)
    fast, real = _core.source_fast, _core.source_real
    judged = fast(data, directory) if tier == "fast" else real(data, directory)
    return SourceReport(judged["green"], judged["failure"], judged["block"])
