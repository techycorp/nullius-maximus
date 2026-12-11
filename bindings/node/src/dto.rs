//! The plain data that crosses the binding: napi objects, converted to the
//! core's types in `convert` (writer's call 6: no `serde`, no callbacks).
//! Each declaration and interface carries an integer key the JS side gives
//! it when it is declared; the core compares keys, never IDs, to tell
//! declarations apart (writer's call 4). Keys arrive as JS numbers and are
//! refused unless they are integers from 0 to `u32::MAX`.
//!
//! napi-rs ignores keys it doesn't know, so every field that decides an
//! outcome is required, and its absence is told by a tagged value (`kind`),
//! never by a missing key: a misspelt key is refused as a missing field.
//! The optional fields left only place or name things: `Event::site`,
//! `EventOutcome::Failed::at`, `Run::at`, and `Neighbourhood::control`,
//! which must agree with the claim's required `control`.

use napi_derive::napi;

/// An interface (a subject): its key and its `about`.
#[napi(object)]
pub struct Interface {
    pub key: f64,
    pub about: String,
}

/// An assumption a stand-in depends on: its ID and statement.
#[napi(object)]
pub struct Dependency {
    pub id: String,
    pub statement: String,
}

/// A stand-in or a perturbation: its key, ID, interface, and the
/// assumptions it depends on (a perturbation has none).
#[napi(object)]
pub struct World {
    pub key: f64,
    pub id: String,
    pub interface: Interface,
    pub depends_on: Vec<Dependency>,
}

/// A wrong world a claim lists under a clause.
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum WrongWorld {
    StandIn { world: World },
    Perturbation { world: World },
}

/// A named clause: its name, the clauses it needs, its wrong worlds.
#[napi(object)]
pub struct NamedClause {
    pub name: String,
    pub needs: Vec<String>,
    pub fails_if: Vec<WrongWorld>,
}

/// A claim's clauses: `statement` (the implicit clause) or named ones.
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum Form {
    Statement { fails_if: Vec<WrongWorld> },
    Named { clauses: Vec<NamedClause> },
}

/// A claim's control: explicitly none, or the control's key and ID.
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum ControlRef {
    None,
    Claim { key: f64, id: String },
}

/// A claim's declaration as plain data.
#[napi(object)]
pub struct Claim {
    pub key: f64,
    pub id: String,
    pub interface: Interface,
    pub control: ControlRef,
    pub faithful: Vec<World>,
    pub form: Form,
}

/// A claim and its control's declaration, if it has one: present exactly
/// when the claim's `control` names one, with that key and ID.
#[napi(object)]
pub struct Neighbourhood {
    pub claim: Claim,
    pub control: Option<Claim>,
}

/// A broken rule: its name as the Lean fixtures write it, the IDs at
/// fault (each rule's own fields), and its text.
#[napi(object)]
pub struct Violation {
    pub rule: String,
    pub claim: Option<String>,
    pub stand_in: Option<String>,
    pub about: Option<String>,
    pub control: Option<String>,
    pub clause: Option<String>,
    pub world: Option<String>,
    pub perturbation: Option<String>,
    pub text: String,
}

/// The violations about a claim, and the failure text when there are any.
#[napi(object)]
pub struct Validated {
    pub violations: Vec<Violation>,
    pub failure: Option<String>,
}

#[napi(string_enum = "lowercase")]
pub enum Tier {
    Fast,
    Real,
}

/// One run of a claim's test.
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum RunId {
    Faithful { world: String },
    WrongWorld { world: String },
    Unreachable { about: String },
    Control { control: String },
    Real,
    InProcess { world: String },
    Perturbation { perturbation: String },
}

/// A run `plan` names, and its name in reports.
#[napi(object)]
pub struct PlannedRun {
    pub run: RunId,
    pub name: String,
}

/// How one assertion came out: passed, or failed with its cause and, when
/// known, where.
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum EventOutcome {
    Passed,
    Failed { cause: String, at: Option<String> },
}

/// One assertion of a clause, at `site` when known.
#[napi(object)]
pub struct Event {
    pub clause: String,
    pub site: Option<String>,
    pub outcome: EventOutcome,
}

/// Why a run errored: a cause both wrappers detect, by kind, or a text the
/// JS side makes (`cause`).
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum Errored {
    Threw {
        message: String,
    },
    UnnamedAsserting,
    OtherClaimsClause {
        clause: String,
        of: String,
        run_of: String,
    },
    UndeclaredClause {
        claim: String,
        clause: String,
    },
    NestedClause {
        clause: String,
    },
    Cause {
        text: String,
    },
}

/// Why a run left no row, by kind (the value's end is `Run::dispose`).
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum NoRow {
    RealFailed { message: String },
    FactoryFailed { message: String },
    FactoryEnded { message: String },
    SkippedNoValue,
    SkippedControlFailed,
}

/// What a run came to: its assertion events in order and why it errored
/// (none: it didn't), or no row and why.
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum RunResult {
    Rows {
        events: Vec<Event>,
        errors: Vec<Errored>,
    },
    NoRow {
        reason: NoRow,
    },
}

/// How the run's own value ended: disposed, or its dispose threw, which
/// leaves no row, after the run's own cause. A run with no value of its
/// own (the control, the real run, a skipped run) gives `ok`.
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum Dispose {
    Ok,
    Threw { message: String },
}

/// One run as the runner recorded it, and where it ended, when known.
#[napi(object)]
pub struct Run {
    pub run: RunId,
    pub result: RunResult,
    pub dispose: Dispose,
    pub at: Option<String>,
    /// The frames where the run last ended abnormally, one per line;
    /// shown under an errored run that made the claim red.
    pub backtrace: Option<String>,
}

/// Whether the real tier runs a planned run, or records it as skipped with
/// no row and why (the core's `real_tier::skipped`).
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum Scheduled {
    Run,
    Skip { reason: NoRow },
}

/// What came of the real tier's real value: `real()` made it, and its
/// dispose (after every run) went as `dispose` says; or `real()` threw or
/// rejected with `message`, so no run happened. `at` and `backtrace` are
/// where the dispose or `real()` threw, when known.
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum RealValue {
    Made {
        dispose: Dispose,
        at: Option<String>,
        backtrace: Option<String>,
    },
    Failed {
        message: String,
        at: Option<String>,
        backtrace: Option<String>,
    },
}

/// What came of the subject's version probe on the real value (Decision
/// 43): it has none; it has one but `real()` failed; it answered (a string,
/// exactly as returned); or it threw, rejected or answered something other
/// than a string, with its cause and its place, when known.
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum Probed {
    NoProbe,
    NotRun,
    Answered { answer: String },
    Failed { message: String, at: Option<String> },
}

/// The real tier's version check's inputs: the claim's declared version
/// and what its subject's probe came to.
#[napi(object)]
pub struct VersionInput {
    pub declared: DeclaredVersion,
    pub probe: Probed,
}

/// The header's version field of a red claim: the declared version as
/// written, or annotated with what the version probe came to (a failure
/// that carries the check).
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum VersionField {
    Declared,
    Observed { text: String },
}

/// A red claim's failure as `redText` takes it: its text and the header's
/// version field.
#[napi(object)]
pub struct FailureText {
    pub text: String,
    pub version_field: VersionField,
}

/// A claim's judged runs: green, or the failure text (the reasons); the
/// block of runs; the site notes; the fast tier's notes; in the real tier,
/// the version note (before the block) and the header's version field.
#[napi(object)]
pub struct Judged {
    pub green: bool,
    pub failure: Option<String>,
    pub block: String,
    pub site_notes: Vec<String>,
    pub fast_tier_notes: Vec<String>,
    pub version_note: Option<String>,
    pub version_field: VersionField,
}

#[napi(string_enum = "snake_case")]
pub enum Outcome {
    Pass,
    AssertFail,
    Error,
}

/// A per-clause row of a stand-in or in-process table.
#[napi(object)]
pub struct ClauseRow {
    pub claim: String,
    pub clause: String,
    pub world: String,
    pub outcome: Outcome,
}

#[napi(object)]
pub struct UnreachableRow {
    pub claim: String,
    pub about: String,
    pub outcome: Outcome,
}

#[napi(object)]
pub struct RealRow {
    pub claim: String,
    pub clause: String,
    pub outcome: Outcome,
}

#[napi(object)]
pub struct ControlRow {
    pub claim: String,
    pub control: String,
    pub outcome: Outcome,
}

/// What the runs recorded, the verdict's input; a missing row is a run
/// that didn't happen.
#[napi(object)]
pub struct RunTable {
    pub stand_in: Vec<ClauseRow>,
    pub unreachable: Vec<UnreachableRow>,
    pub real: Vec<RealRow>,
    pub ctl: Vec<ControlRow>,
    pub proc: Vec<ClauseRow>,
}

/// Green, or the reasons in words.
#[napi(object)]
pub struct Verdict {
    pub green: bool,
    pub reasons: Vec<String>,
}

// Fixture-only: a whole model (spec/lean/fixtures), each claim either a
// declaration (`Claim`, the conversion `judge`'s neighbourhoods use) or,
// for what no declaration can say, the model's own shape.

/// `clause` needs `needs`.
#[napi(object)]
pub struct Need {
    pub clause: String,
    pub needs: String,
}

/// A wrong world's ID listed under a clause.
#[napi(object)]
pub struct Listed {
    pub clause: String,
    pub world: String,
}

#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum RawEvidence {
    Tested {
        control: ControlRef,
        faithful: Vec<String>,
        fails_if: Vec<Listed>,
        perturbs: Vec<Listed>,
    },
    Source,
}

/// A claim in the model's own shape: a source claim, or a tested claim
/// listing a wrong world or a need under a clause it doesn't declare.
#[napi(object)]
pub struct RawClaim {
    pub id: String,
    pub about: String,
    pub clauses: Vec<String>,
    pub needs: Vec<Need>,
    pub evidence: RawEvidence,
}

#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum ModelClaim {
    Declared { claim: Claim },
    Raw { claim: RawClaim },
}

/// A whole model: its claims in order, its stand-ins and perturbations,
/// and the interfaces with an unreachable stand-in.
#[napi(object)]
pub struct Model {
    pub claims: Vec<ModelClaim>,
    pub stand_ins: Vec<World>,
    pub perturbations: Vec<World>,
    pub unreachable: Vec<Interface>,
}

// Declarations as the JS side found them, for the declaration checks
// (`check`). Types are erased, so a plain-JS caller can pass anything: each
// value arrives classified, with what was found when it isn't the expected
// shape, and every key's absence is a tagged value, never a missing field.

/// A text given for a key: absent, a string, or another JS value (`found`
/// describes it, e.g. `a number`).
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum Text {
    Absent,
    Given { text: String },
    Other { found: String },
}

/// A number of milliseconds given for a key: absent, a number (`text`
/// spells it as JS does, e.g. `NaN`), or another JS value.
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum Millis {
    Absent,
    Given { ms: f64, text: String },
    Other { found: String },
}

/// A function given for a key or an argument: absent, a function, or
/// another JS value.
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum Callable {
    Absent,
    Function,
    Other { found: String },
}

/// An options argument: absent, an object (its own keys), or another JS
/// value.
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum Options {
    Absent,
    Given { keys: Vec<String> },
    Other { found: String },
}

/// What a value given where a declaration belongs turned out to be.
#[napi(string_enum = "camelCase")]
pub enum DeclKind {
    Subject,
    StandIn,
    Perturbation,
    Claim,
    Assumption,
    Source,
    Other,
}

/// A value given where a declaration belongs: its kind, and its name (a
/// declaration's ID, a subject's `about`) or, for `other`, what was found.
#[napi(object)]
pub struct Ref {
    pub kind: DeclKind,
    pub label: String,
}

/// A list of declarations: absent, a list, or another JS value.
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum Refs {
    Absent,
    Given { refs: Vec<Ref> },
    Other { found: String },
}

/// A clause's name and its text as found.
#[napi(object)]
pub struct ClauseText {
    pub name: String,
    pub text: Text,
}

/// `clauses`: absent, each clause's name and text, or another JS value.
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum ClausesValue {
    Absent,
    Given { clauses: Vec<ClauseText> },
    Other { found: String },
}

/// One `needs` entry: the needing clause and the clauses it needs.
#[napi(object)]
pub struct NeedsEntry {
    pub clause: String,
    pub needs: Vec<String>,
}

/// `needs`: absent, its entries, or a JS value of another shape.
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum NeedsValue {
    Absent,
    Given { entries: Vec<NeedsEntry> },
    Other { found: String },
}

/// One keyed `failsIf` entry: the clause and its wrong worlds.
#[napi(object)]
pub struct FailsIfEntry {
    pub clause: String,
    pub refs: Vec<Ref>,
}

/// `failsIf`: absent, a list (with `statement`), keyed by clause (with
/// `clauses`), or a JS value of another shape.
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum FailsIfValue {
    Absent,
    Flat { refs: Vec<Ref> },
    Keyed { entries: Vec<FailsIfEntry> },
    Other { found: String },
}

/// `control`: absent, `"none"`, or a value given for a claim.
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum ControlValue {
    Absent,
    None,
    Given { control: Ref },
}

/// `version`: absent, `"any"`, a range's text, `exact(…)`'s values, or a
/// JS value of another shape.
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum VersionValue {
    Absent,
    Any,
    Range { text: String },
    Exact { values: Vec<String> },
    Other { found: String },
}

/// `subject({ about, real, unreachable, versionProbe })` as found.
#[napi(object)]
pub struct SubjectDeclaration {
    pub options: Options,
    pub about: Text,
    pub real: Callable,
    pub unreachable: Callable,
    pub version_probe: Callable,
}

/// `standIn(subject, name, factory, { dependsOn })` as found.
#[napi(object)]
pub struct StandInDeclaration {
    pub subject: Ref,
    pub name: Text,
    pub factory: Callable,
    pub options: Options,
    pub depends_on: Refs,
}

/// `perturbation(subject, name, factory)` as found, with any options
/// argument given after the factory.
#[napi(object)]
pub struct PerturbationDeclaration {
    pub subject: Ref,
    pub name: Text,
    pub factory: Callable,
    pub options: Options,
}

/// `claim(subject, name, options, body)` as found.
#[napi(object)]
pub struct ClaimDeclaration {
    pub subject: Ref,
    pub name: Text,
    pub options: Options,
    pub statement: Text,
    pub clauses: ClausesValue,
    pub needs: NeedsValue,
    pub scope: Text,
    pub version: VersionValue,
    pub depends_on: Refs,
    pub control: ControlValue,
    pub faithful: Refs,
    pub fails_if: FailsIfValue,
    pub timeout: Millis,
    pub body: Callable,
}

/// `assumption(name, { about, statement, context })` as found.
#[napi(object)]
pub struct AssumptionDeclaration {
    pub name: Text,
    pub options: Options,
    pub about: Text,
    pub statement: Text,
    pub context: Text,
}

/// A clause's name and text, as a claim declared with clauses gives them.
#[napi(object)]
pub struct ClauseLine {
    pub name: String,
    pub text: String,
}

/// What a claim states: its `statement`, or its named clauses in
/// declaration order.
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum Stated {
    Statement { statement: String },
    Clauses { clauses: Vec<ClauseLine> },
}

/// A declared, checked `version`: `"any"`, a range's text, or `exact(…)`'s
/// values.
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum DeclaredVersion {
    Any,
    Range { text: String },
    Exact { values: Vec<String> },
}

/// A claim's header as declared: what it states, its scope, its version
/// and the assumptions it depends on.
#[napi(object)]
pub struct Header {
    pub stated: Stated,
    pub scope: String,
    pub version: DeclaredVersion,
    pub depends_on: Vec<Dependency>,
}

/// The ratchet's count of a listing's assumptions, or why it refused.
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum Counted {
    Counted { count: u32 },
    Refused { message: String },
}

/// The ratchet's verdict: its ok line, or why it refused.
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum Ratcheted {
    Ok { line: String },
    Refused { message: String },
}

// Source claims (T7).

/// One source as found: an object (its own keys, its `url` and `quote`),
/// or another JS value.
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum SourceValue {
    Given {
        keys: Vec<String>,
        url: Text,
        quote: Text,
    },
    Other {
        found: String,
    },
}

/// `sources`: absent, each source as found, or another JS value.
#[napi(discriminant = "kind", discriminant_case = "camelCase")]
pub enum SourcesValue {
    Absent,
    Given { sources: Vec<SourceValue> },
    Other { found: String },
}

/// `source(name, { about, statement, scope, version, dependsOn, sources,
/// timeout })` as found.
#[napi(object)]
pub struct SourceDeclaration {
    pub name: Text,
    pub options: Options,
    pub about: Text,
    pub statement: Text,
    pub scope: Text,
    pub version: VersionValue,
    pub depends_on: Refs,
    pub sources: SourcesValue,
    pub timeout: Millis,
}

/// A source: a page and an exact quote from it.
#[napi(object)]
pub struct Source {
    pub url: String,
    pub quote: String,
}

/// A declared, checked source claim: its ID, `about`, header and sources.
#[napi(object)]
pub struct SourceClaim {
    pub id: String,
    pub about: String,
    pub header: Header,
    pub sources: Vec<Source>,
}

/// A source claim's tier: green, or its red text (the header, then the
/// failure); and, when the sources were fetched, the printed block.
#[napi(object)]
pub struct SourceJudged {
    pub green: bool,
    pub failure: Option<String>,
    pub block: Option<String>,
}
