"""nmax: claims about the outside systems a test relies on, checked (docs/product.md)."""

import sys

from nmax._interpreter import refuse_unsupported

# Before the extension loads: it may load on a Python pyo3 0.28.2 doesn't support.
refuse_unsupported(sys.version_info[:3])

from nmax import _core  # noqa: E402
from nmax._api import (  # noqa: E402
    SourcePair,
    Version,
    WrongWorld,
    assumption,
    claim,
    exact,
    fixture,
    own_code_stand_in,
    perturbation,
    source,
    stand_in,
    subject,
)
from nmax._errors import DeclarationError, NmaxRed, RunError, StrictModeError  # noqa: E402
from nmax._records import (  # noqa: E402
    Assumption,
    Claim,
    Exact,
    OwnCodeStandIn,
    Perturbation,
    SourceClaim,
    StandIn,
    Subject,
)
from nmax._run import ClauseOutcome, Run  # noqa: E402
from nmax._runner import ClaimReport, Tier, run_claim  # noqa: E402

__version__ = _core.version()["version"]

__all__ = [
    "Assumption",
    "Claim",
    "ClaimReport",
    "ClauseOutcome",
    "DeclarationError",
    "Exact",
    "NmaxRed",
    "OwnCodeStandIn",
    "Perturbation",
    "Run",
    "RunError",
    "SourceClaim",
    "SourcePair",
    "StandIn",
    "StrictModeError",
    "Subject",
    "Tier",
    "Version",
    "WrongWorld",
    "__version__",
    "assumption",
    "claim",
    "exact",
    "fixture",
    "own_code_stand_in",
    "perturbation",
    "run_claim",
    "source",
    "stand_in",
    "subject",
]
