from collections.abc import Sequence
from typing import TypedDict

from nmax._dto import (
    AssumptionDeclaration,
    Claim,
    ClaimDeclaration,
    Counted,
    FailureText,
    Header,
    Judged,
    Model,
    ModelClaim,
    Neighbourhood,
    PerturbationDeclaration,
    PlannedRun,
    Ratcheted,
    RealValue,
    Run,
    RunId,
    RunTable,
    Scheduled,
    SourceClaimData,
    SourceDeclaration,
    SourceJudged,
    StandInDeclaration,
    SubjectDeclaration,
    Tier,
    Validated,
    Verdict,
    VersionInput,
    Violation,
)

class _Version(TypedDict):
    version: str
    commit: str
    features: list[str]

class BindingError(Exception):
    """A refusal of the binding's input, raised with exactly the core's message."""

def version() -> _Version:
    """The crate's version, the commit it was built from and its Cargo features."""

def validate(neighbourhood: Neighbourhood) -> Validated:
    """The violations about the neighbourhood's claim, with their failure text."""

def plan(claim: Claim, tier: Tier) -> list[PlannedRun]:
    """The claim's runs in `tier`, in running order, with their names."""

def judge(neighbourhood: Neighbourhood, tier: Tier, runs: Sequence[Run]) -> Judged:
    """Judges the neighbourhood's claim on its runs in `tier`."""

def real_skip(neighbourhood: Neighbourhood, run: RunId, done: Sequence[Run]) -> Scheduled:
    """Whether the real tier runs `run`, given the runs `done` before it."""

def judge_real(
    neighbourhood: Neighbourhood, real: RealValue, runs: Sequence[Run], version: VersionInput
) -> Judged:
    """Judges the neighbourhood's claim on its real-tier runs and its version check."""

def validate_model(model: Model) -> list[Violation]:
    """Fixture-only: the unfiltered `validate` of a whole model."""

def verdict_table(table: RunTable, claim: ModelClaim, tier: Tier) -> Verdict:
    """Fixture-only: the verdict on a run table for one claim of a model."""

def table_of_runs(neighbourhood: Neighbourhood, runs: Sequence[Run]) -> RunTable:
    """Fixture-only: the run table `judge` records from these runs."""

def check_subject(declaration: SubjectDeclaration) -> list[str]:
    """A subject's refusals, in order; none means accepted."""

def check_stand_in(declaration: StandInDeclaration) -> list[str]:
    """A stand-in's refusals, in order; none means accepted."""

def check_perturbation(declaration: PerturbationDeclaration) -> list[str]:
    """A perturbation's refusals, in order; none means accepted."""

def check_claim(declaration: ClaimDeclaration) -> list[str]:
    """A claim's refusals, in order; none means accepted."""

def check_assumption(declaration: AssumptionDeclaration) -> list[str]:
    """An assumption's refusals, in order; none means accepted."""

def check_source(declaration: SourceDeclaration) -> list[str]:
    """A source claim's refusals, in order; none means accepted."""

def source_fast(claim: SourceClaimData, dir: str) -> SourceJudged:
    """A source claim's fast tier, network-free: the URL rules, then no source into the own repo
    of the git repository holding `dir`."""

def source_real(claim: SourceClaimData, dir: str) -> SourceJudged:
    """A source claim's real tier: every page fetched once per process, each quote matched, the
    block and the verdict; a pending signal whose handler raises ends it before the next fetch."""

def source_real_local(claim: SourceClaimData, dir: str, raw_base: str) -> SourceJudged:
    """`source_real` against a local server (the `local-network` build only): http allowed, no
    proxy, GitHub's raw files fetched from `raw_base`."""

def announce(claim: str, run: RunId) -> str:
    """The line naming a run before it starts."""

def red_text(header: Header, failure: FailureText, block: str | None) -> str:
    """A red claim's text: the header, the failure, then the block of runs when they ran."""

def assumption_report(about: str, statement: str, context: str) -> str:
    """An assumption's report, which its generated test shows."""

def strict_refusal(library: str, site: str) -> str:
    """Strict mode's refusal of a stub registered through `library` at `site`, outside a
    stand-in's factory."""

def ratchet_count(names: Sequence[str]) -> Counted:
    """The assumptions among a listing's test names, every name counted."""

def ratchet_judge(declared: int, file: str, text: str | None) -> Ratcheted:
    """The ratchet's verdict on `declared` assumptions against the count file `file` holding
    `text` (None: no file)."""
