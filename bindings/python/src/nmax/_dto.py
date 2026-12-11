"""The plain data that crosses the binding (`nmax._core`): dicts, typed here for the type
checkers; `bindings/python/src/dto.rs` reads and writes them (writer's call 19). Every key is
required, `None` included: a misspelt or missing key is refused, never read as absent. A tagged
dict's `kind` says which shape it is. Keys (`key`) are a declaration's integer handle, from 0 to
2**32 - 1; the core compares keys, never IDs, to tell declarations apart (writer's call 13).
"""

from __future__ import annotations

from typing import Literal, TypedDict

# Declarations as plain data.


class Interface(TypedDict):
    key: int
    about: str


class Dependency(TypedDict):
    id: str
    statement: str


class World(TypedDict):
    key: int
    id: str
    interface: Interface
    depends_on: list[Dependency]


class WrongWorldStandIn(TypedDict):
    kind: Literal["stand_in"]
    world: World


class WrongWorldPerturbation(TypedDict):
    kind: Literal["perturbation"]
    world: World


WrongWorld = WrongWorldStandIn | WrongWorldPerturbation


class NamedClause(TypedDict):
    name: str
    needs: list[str]
    fails_if: list[WrongWorld]


class FormStatement(TypedDict):
    kind: Literal["statement"]
    fails_if: list[WrongWorld]


class FormNamed(TypedDict):
    kind: Literal["named"]
    clauses: list[NamedClause]


Form = FormStatement | FormNamed


class ControlNone(TypedDict):
    kind: Literal["none"]


class ControlClaim(TypedDict):
    kind: Literal["claim"]
    key: int
    id: str


ControlRef = ControlNone | ControlClaim


class Claim(TypedDict):
    key: int
    id: str
    interface: Interface
    control: ControlRef
    faithful: list[World]
    form: Form


class Neighbourhood(TypedDict):
    claim: Claim
    control: Claim | None


class Violation(TypedDict):
    rule: str
    claim: str | None
    stand_in: str | None
    about: str | None
    control: str | None
    clause: str | None
    world: str | None
    perturbation: str | None
    text: str


class Validated(TypedDict):
    violations: list[Violation]
    failure: str | None


Tier = Literal["fast", "real"]

# Runs.


class RunFaithful(TypedDict):
    kind: Literal["faithful"]
    world: str


class RunWrongWorld(TypedDict):
    kind: Literal["wrong_world"]
    world: str


class RunUnreachable(TypedDict):
    kind: Literal["unreachable"]
    about: str


class RunControl(TypedDict):
    kind: Literal["control"]
    control: str


class RunReal(TypedDict):
    kind: Literal["real"]


class RunInProcess(TypedDict):
    kind: Literal["in_process"]
    world: str


class RunPerturbation(TypedDict):
    kind: Literal["perturbation"]
    perturbation: str


RunId = (
    RunFaithful
    | RunWrongWorld
    | RunUnreachable
    | RunControl
    | RunReal
    | RunInProcess
    | RunPerturbation
)


class PlannedRun(TypedDict):
    run: RunId
    name: str


class OutcomePassed(TypedDict):
    kind: Literal["passed"]


class OutcomeFailed(TypedDict):
    kind: Literal["failed"]
    cause: str
    at: str | None


EventOutcome = OutcomePassed | OutcomeFailed


class Event(TypedDict):
    clause: str
    site: str | None
    outcome: EventOutcome


class ErroredThrew(TypedDict):
    kind: Literal["threw"]
    message: str


class ErroredUnnamedAsserting(TypedDict):
    kind: Literal["unnamed_asserting"]


class ErroredOtherClaimsClause(TypedDict):
    kind: Literal["other_claims_clause"]
    clause: str
    of: str
    run_of: str


class ErroredUndeclaredClause(TypedDict):
    kind: Literal["undeclared_clause"]
    claim: str
    clause: str


class ErroredNestedClause(TypedDict):
    kind: Literal["nested_clause"]
    clause: str


class ErroredCause(TypedDict):
    kind: Literal["cause"]
    text: str


Errored = (
    ErroredThrew
    | ErroredUnnamedAsserting
    | ErroredOtherClaimsClause
    | ErroredUndeclaredClause
    | ErroredNestedClause
    | ErroredCause
)


class NoRowRealFailed(TypedDict):
    kind: Literal["real_failed"]
    message: str


class NoRowFactoryFailed(TypedDict):
    kind: Literal["factory_failed"]
    message: str


class NoRowFactoryEnded(TypedDict):
    kind: Literal["factory_ended"]
    message: str


class NoRowSkippedNoValue(TypedDict):
    kind: Literal["skipped_no_value"]


class NoRowSkippedControlFailed(TypedDict):
    kind: Literal["skipped_control_failed"]


NoRow = (
    NoRowRealFailed
    | NoRowFactoryFailed
    | NoRowFactoryEnded
    | NoRowSkippedNoValue
    | NoRowSkippedControlFailed
)


class ResultRows(TypedDict):
    kind: Literal["rows"]
    events: list[Event]
    errors: list[Errored]


class ResultNoRow(TypedDict):
    kind: Literal["no_row"]
    reason: NoRow


RunResult = ResultRows | ResultNoRow


class DisposeOk(TypedDict):
    kind: Literal["ok"]


class DisposeThrew(TypedDict):
    kind: Literal["threw"]
    message: str


Dispose = DisposeOk | DisposeThrew


class Run(TypedDict):
    run: RunId
    result: RunResult
    dispose: Dispose
    at: str | None
    backtrace: str | None


class ScheduledRun(TypedDict):
    kind: Literal["run"]


class ScheduledSkip(TypedDict):
    kind: Literal["skip"]
    reason: NoRow


Scheduled = ScheduledRun | ScheduledSkip


class RealMade(TypedDict):
    kind: Literal["made"]
    dispose: Dispose
    at: str | None
    backtrace: str | None


class RealFailed(TypedDict):
    kind: Literal["failed"]
    message: str
    at: str | None
    backtrace: str | None


RealValue = RealMade | RealFailed


class ProbedNoProbe(TypedDict):
    kind: Literal["no_probe"]


class ProbedNotRun(TypedDict):
    kind: Literal["not_run"]


class ProbedAnswered(TypedDict):
    kind: Literal["answered"]
    answer: str


class ProbedFailed(TypedDict):
    kind: Literal["failed"]
    message: str
    at: str | None


Probed = ProbedNoProbe | ProbedNotRun | ProbedAnswered | ProbedFailed


class VersionAny(TypedDict):
    kind: Literal["any"]


class VersionRange(TypedDict):
    kind: Literal["range"]
    text: str


class VersionExact(TypedDict):
    kind: Literal["exact"]
    values: list[str]


DeclaredVersion = VersionAny | VersionRange | VersionExact


class VersionInput(TypedDict):
    declared: DeclaredVersion
    probe: Probed


class FieldDeclared(TypedDict):
    kind: Literal["declared"]


class FieldObserved(TypedDict):
    kind: Literal["observed"]
    text: str


VersionField = FieldDeclared | FieldObserved


class FailureText(TypedDict):
    text: str
    version_field: VersionField


class Judged(TypedDict):
    green: bool
    failure: str | None
    block: str
    site_notes: list[str]
    fast_tier_notes: list[str]
    version_note: str | None
    version_field: VersionField


# Run tables.

Outcome = Literal["pass", "assert_fail", "error"]


class ClauseRow(TypedDict):
    claim: str
    clause: str
    world: str
    outcome: Outcome


class UnreachableRow(TypedDict):
    claim: str
    about: str
    outcome: Outcome


class RealRow(TypedDict):
    claim: str
    clause: str
    outcome: Outcome


class ControlRow(TypedDict):
    claim: str
    control: str
    outcome: Outcome


class RunTable(TypedDict):
    stand_in: list[ClauseRow]
    unreachable: list[UnreachableRow]
    real: list[RealRow]
    ctl: list[ControlRow]
    proc: list[ClauseRow]


class Verdict(TypedDict):
    green: bool
    reasons: list[str]


# Fixture-only: a whole model (spec/lean/fixtures), each claim a declaration or, for what no
# declaration can say, the model's own shape.


class Need(TypedDict):
    clause: str
    needs: str


class Listed(TypedDict):
    clause: str
    world: str


class EvidenceTested(TypedDict):
    kind: Literal["tested"]
    control: ControlRef
    faithful: list[str]
    fails_if: list[Listed]
    perturbs: list[Listed]


class EvidenceSource(TypedDict):
    kind: Literal["source"]


RawEvidence = EvidenceTested | EvidenceSource


class RawClaim(TypedDict):
    id: str
    about: str
    clauses: list[str]
    needs: list[Need]
    evidence: RawEvidence


class ModelDeclared(TypedDict):
    kind: Literal["declared"]
    claim: Claim


class ModelRaw(TypedDict):
    kind: Literal["raw"]
    claim: RawClaim


ModelClaim = ModelDeclared | ModelRaw


class Model(TypedDict):
    claims: list[ModelClaim]
    stand_ins: list[World]
    perturbations: list[World]
    unreachable: list[Interface]


# Declarations as the Python side found them, for the declaration checks: each value
# classified, with what was found (`found`) when it isn't the expected shape.


class TextAbsent(TypedDict):
    kind: Literal["absent"]


class TextGiven(TypedDict):
    kind: Literal["given"]
    text: str


class TextOther(TypedDict):
    kind: Literal["other"]
    found: str


Text = TextAbsent | TextGiven | TextOther


class CallableAbsent(TypedDict):
    kind: Literal["absent"]


class CallableFunction(TypedDict):
    kind: Literal["function"]


class CallableOther(TypedDict):
    kind: Literal["other"]
    found: str


Callable = CallableAbsent | CallableFunction | CallableOther


class OptionsAbsent(TypedDict):
    kind: Literal["absent"]


class OptionsGiven(TypedDict):
    kind: Literal["given"]
    keys: list[str]


class OptionsOther(TypedDict):
    kind: Literal["other"]
    found: str


Options = OptionsAbsent | OptionsGiven | OptionsOther

DeclKind = Literal[
    "subject",
    "stand_in",
    "own_code_stand_in",
    "perturbation",
    "claim",
    "assumption",
    "source",
    "other",
]


class Ref(TypedDict):
    kind: DeclKind
    label: str


class RefsAbsent(TypedDict):
    kind: Literal["absent"]


class RefsGiven(TypedDict):
    kind: Literal["given"]
    refs: list[Ref]


class RefsOther(TypedDict):
    kind: Literal["other"]
    found: str


Refs = RefsAbsent | RefsGiven | RefsOther


class ClauseText(TypedDict):
    name: str
    text: Text


class ClausesAbsent(TypedDict):
    kind: Literal["absent"]


class ClausesGiven(TypedDict):
    kind: Literal["given"]
    clauses: list[ClauseText]


class ClausesOther(TypedDict):
    kind: Literal["other"]
    found: str


ClausesValue = ClausesAbsent | ClausesGiven | ClausesOther


class NeedsEntry(TypedDict):
    clause: str
    needs: list[str]


class NeedsAbsent(TypedDict):
    kind: Literal["absent"]


class NeedsGiven(TypedDict):
    kind: Literal["given"]
    entries: list[NeedsEntry]


class NeedsOther(TypedDict):
    kind: Literal["other"]
    found: str


NeedsValue = NeedsAbsent | NeedsGiven | NeedsOther


class FailsIfEntry(TypedDict):
    clause: str
    refs: list[Ref]


class FailsIfAbsent(TypedDict):
    kind: Literal["absent"]


class FailsIfFlat(TypedDict):
    kind: Literal["flat"]
    refs: list[Ref]


class FailsIfKeyed(TypedDict):
    kind: Literal["keyed"]
    entries: list[FailsIfEntry]


class FailsIfOther(TypedDict):
    kind: Literal["other"]
    found: str


FailsIfValue = FailsIfAbsent | FailsIfFlat | FailsIfKeyed | FailsIfOther


class ControlValueAbsent(TypedDict):
    kind: Literal["absent"]


class ControlValueNone(TypedDict):
    kind: Literal["none"]


class ControlValueGiven(TypedDict):
    kind: Literal["given"]
    control: Ref


ControlValue = ControlValueAbsent | ControlValueNone | ControlValueGiven


class VersionValueAbsent(TypedDict):
    kind: Literal["absent"]


class VersionValueOther(TypedDict):
    kind: Literal["other"]
    found: str


VersionValue = VersionValueAbsent | VersionAny | VersionRange | VersionExact | VersionValueOther


class SubjectDeclaration(TypedDict):
    options: Options
    about: Text
    real: Callable
    unreachable: Callable
    version_probe: Callable


class StandInDeclaration(TypedDict):
    subject: Ref
    name: Text
    factory: Callable
    options: Options
    depends_on: Refs


class PerturbationDeclaration(TypedDict):
    subject: Ref
    name: Text
    factory: Callable
    options: Options


class ClaimDeclaration(TypedDict):
    subject: Ref
    name: Text
    options: Options
    statement: Text
    clauses: ClausesValue
    needs: NeedsValue
    scope: Text
    version: VersionValue
    depends_on: Refs
    control: ControlValue
    faithful: Refs
    fails_if: FailsIfValue
    body: Callable


class AssumptionDeclaration(TypedDict):
    name: Text
    options: Options
    about: Text
    statement: Text
    context: Text


class SourceGiven(TypedDict):
    kind: Literal["given"]
    keys: list[str]
    url: Text
    quote: Text


class SourceOther(TypedDict):
    kind: Literal["other"]
    found: str


SourceValue = SourceGiven | SourceOther


class SourcesAbsent(TypedDict):
    kind: Literal["absent"]


class SourcesGiven(TypedDict):
    kind: Literal["given"]
    sources: list[SourceValue]


class SourcesOther(TypedDict):
    kind: Literal["other"]
    found: str


SourcesValue = SourcesAbsent | SourcesGiven | SourcesOther


class SourceDeclaration(TypedDict):
    name: Text
    options: Options
    about: Text
    statement: Text
    scope: Text
    version: VersionValue
    depends_on: Refs
    sources: SourcesValue


# Reports.


class ClauseLine(TypedDict):
    name: str
    text: str


class StatedStatement(TypedDict):
    kind: Literal["statement"]
    statement: str


class StatedClauses(TypedDict):
    kind: Literal["clauses"]
    clauses: list[ClauseLine]


Stated = StatedStatement | StatedClauses


class Header(TypedDict):
    stated: Stated
    scope: str
    version: DeclaredVersion
    depends_on: list[Dependency]


class CountedCounted(TypedDict):
    kind: Literal["counted"]
    count: int


class CountedRefused(TypedDict):
    kind: Literal["refused"]
    message: str


Counted = CountedCounted | CountedRefused


class RatchetedOk(TypedDict):
    kind: Literal["ok"]
    line: str


class RatchetedRefused(TypedDict):
    kind: Literal["refused"]
    message: str


Ratcheted = RatchetedOk | RatchetedRefused


class SourceData(TypedDict):
    url: str
    quote: str


class SourceClaimData(TypedDict):
    """A declared source claim as its tiers read it."""

    id: str
    about: str
    header: Header
    sources: list[SourceData]


class SourceJudged(TypedDict):
    """A source claim's tier: green, or the red text; the real tier's block once fetched."""

    green: bool
    failure: str | None
    block: str | None
