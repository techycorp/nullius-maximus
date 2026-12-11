//! The plain data that crosses the binding: Python dicts, read into these
//! types and written back from them (writer's call 19), then mapped field
//! for field to `nmax_core::bind` (`map`). `src/nmax/_dto.py` types the
//! same dicts for Python's type checkers.
//!
//! pyo3 ignores dict keys a type doesn't read, so every field is required,
//! `None` included: structs derive `FromPyObject` with `from_item_all` and
//! no field has a default, so a misspelt or missing key is refused (pyo3's
//! `KeyError`), never read as absent. A tagged dict's `kind` names its
//! shape; `tagged!` reads and writes those the way pyo3's derive reads a
//! struct's fields (`item`). Keys arrive as Python ints and are refused
//! unless they are ints from 0 to `u32::MAX` (`Key`).

use pyo3::IntoPyObjectExt;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict};

/// A required key's value, read as pyo3's derive reads a struct's field:
/// an absent key is the mapping's own `KeyError`; a value that doesn't
/// convert is a `TypeError` naming `owner.name`, caused by the conversion's
/// error.
fn item<'py, T: FromPyObjectOwned<'py>>(
    obj: &Bound<'py, PyAny>,
    owner: &str,
    name: &str,
) -> PyResult<T> {
    let value = obj.get_item(name)?;
    value.extract::<T>().map_err(|e| {
        let wrapped = PyTypeError::new_err(format!("failed to extract field {owner}.{name}"));
        wrapped.set_cause(obj.py(), Some(e.into()));
        wrapped
    })
}

/// A tag naming no shape of `owner`.
fn unknown(owner: &str, what: &str, found: &str, expected: &[&str]) -> PyErr {
    let expected = expected
        .iter()
        .map(|k| format!("'{k}'"))
        .collect::<Vec<_>>()
        .join(", ");
    PyValueError::new_err(format!(
        "{owner}: unknown {what} '{found}', expected one of {expected}"
    ))
}

/// A tagged enum: its dict's `kind` names the variant, its other keys the
/// variant's fields. `[from]` reads it, `[into]` writes it.
macro_rules! tagged {
    ([$($dir:ident),+] $(#[$meta:meta])* pub enum $name:ident $body:tt) => {
        tagged!(@enum $(#[$meta])* $name $body);
        $( tagged!(@$dir $name $body); )+
    };
    (@enum $(#[$meta:meta])* $name:ident {
        $( $variant:ident $({ $($field:ident : $ty:ty),* $(,)? })? = $kind:literal ),* $(,)?
    }) => {
        $(#[$meta])*
        pub enum $name {
            $( $variant $({ $($field: $ty),* })? ),*
        }
    };
    (@from $name:ident {
        $( $variant:ident $({ $($field:ident : $ty:ty),* $(,)? })? = $kind:literal ),* $(,)?
    }) => {
        impl<'a, 'py> FromPyObject<'a, 'py> for $name {
            type Error = PyErr;

            fn extract(obj: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
                let obj = obj.to_owned();
                let kind: String = item(&obj, stringify!($name), "kind")?;
                match kind.as_str() {
                    $( $kind => Ok($name::$variant $({ $($field: item(&obj, stringify!($name), stringify!($field))?),* })?), )*
                    other => Err(unknown(stringify!($name), "kind", other, &[$($kind),*])),
                }
            }
        }
    };
    (@into $name:ident {
        $( $variant:ident $({ $($field:ident : $ty:ty),* $(,)? })? = $kind:literal ),* $(,)?
    }) => {
        impl<'py> IntoPyObject<'py> for $name {
            type Target = PyDict;
            type Output = Bound<'py, PyDict>;
            type Error = PyErr;

            fn into_pyobject(self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
                let dict = PyDict::new(py);
                match self {
                    $( $name::$variant $({ $($field),* })? => {
                        dict.set_item("kind", $kind)?;
                        $($( dict.set_item(stringify!($field), $field.into_bound_py_any(py)?)?; )*)?
                    } )*
                }
                Ok(dict)
            }
        }
    };
}

/// A string enum: the Python value is one of its strings.
macro_rules! strings {
    ([$($dir:ident),+] $(#[$meta:meta])* pub enum $name:ident $body:tt) => {
        strings!(@enum $(#[$meta])* $name $body);
        $( strings!(@$dir $name $body); )+
    };
    (@enum $(#[$meta:meta])* $name:ident { $( $variant:ident = $text:literal ),* $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy)]
        pub enum $name { $( $variant ),* }
    };
    (@from $name:ident { $( $variant:ident = $text:literal ),* $(,)? }) => {
        impl<'a, 'py> FromPyObject<'a, 'py> for $name {
            type Error = PyErr;

            fn extract(obj: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
                let text: String = obj.extract()?;
                match text.as_str() {
                    $( $text => Ok($name::$variant), )*
                    other => Err(unknown(stringify!($name), "value", other, &[$($text),*])),
                }
            }
        }
    };
    (@into $name:ident { $( $variant:ident = $text:literal ),* $(,)? }) => {
        impl<'py> IntoPyObject<'py> for $name {
            type Target = pyo3::types::PyString;
            type Output = Bound<'py, pyo3::types::PyString>;
            type Error = std::convert::Infallible;

            fn into_pyobject(self, py: Python<'py>) -> Result<Bound<'py, pyo3::types::PyString>, std::convert::Infallible> {
                Ok(pyo3::types::PyString::new(py, match self { $( $name::$variant => $text ),* }))
            }
        }
    };
}

/// A declaration's key as given: an `int` from 0 to `u32::MAX` (a `bool`
/// isn't one), or the refusal `map::key` raises. Never refused while
/// reading, so the refusal is the binding's, as JS's.
pub struct Key(pub Result<u32, String>);

impl<'a, 'py> FromPyObject<'a, 'py> for Key {
    type Error = PyErr;

    fn extract(obj: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        let int = match obj.cast::<PyBool>() {
            Ok(_) => None,
            Err(_) => obj.extract::<u32>().ok(),
        };
        Ok(Key(int.ok_or_else(|| {
            let shown = obj
                .repr()
                .map_or_else(|_| "an unprintable value".to_owned(), |r| r.to_string());
            format!(
                "nmax: a key must be an int from 0 to {}, not {shown}",
                u32::MAX
            )
        })))
    }
}

/// A count: an `int` from 0 up. A `bool` isn't one, though Python's `True`
/// is an `int`.
pub struct Count(pub usize);

impl<'a, 'py> FromPyObject<'a, 'py> for Count {
    type Error = PyErr;

    fn extract(obj: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        match obj.cast::<PyBool>() {
            Ok(b) => Err(PyTypeError::new_err(format!(
                "a count must be an int, not {}",
                if b.is_true() { "True" } else { "False" }
            ))),
            Err(_) => obj.extract().map(Count),
        }
    }
}

/// An interface (a subject): its key and its `about`.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct Interface {
    pub key: Key,
    pub about: String,
}

/// An assumption a stand-in depends on: its ID and statement.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct Dependency {
    pub id: String,
    pub statement: String,
}

/// A stand-in or a perturbation: its key, ID, interface, and the
/// assumptions it depends on (a perturbation has none).
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct World {
    pub key: Key,
    pub id: String,
    pub interface: Interface,
    pub depends_on: Vec<Dependency>,
}

tagged! {
    [from]
    /// A wrong world a claim lists under a clause.
    pub enum WrongWorld {
        StandIn { world: World } = "stand_in",
        Perturbation { world: World } = "perturbation",
    }
}

/// A named clause: its name, the clauses it needs, its wrong worlds.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct NamedClause {
    pub name: String,
    pub needs: Vec<String>,
    pub fails_if: Vec<WrongWorld>,
}

tagged! {
    [from]
    /// A claim's clauses: `statement` (the implicit clause) or named ones.
    pub enum Form {
        Statement { fails_if: Vec<WrongWorld> } = "statement",
        Named { clauses: Vec<NamedClause> } = "named",
    }
}

tagged! {
    [from]
    /// A claim's control: explicitly none, or the control's key and ID.
    pub enum ControlRef {
        None = "none",
        Claim { key: Key, id: String } = "claim",
    }
}

/// A claim's declaration as plain data.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct Claim {
    pub key: Key,
    pub id: String,
    pub interface: Interface,
    pub control: ControlRef,
    pub faithful: Vec<World>,
    pub form: Form,
}

/// A claim and its control's declaration, if it has one: present exactly
/// when the claim's `control` names one, with that key and ID.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct Neighbourhood {
    pub claim: Claim,
    pub control: Option<Claim>,
}

/// A broken rule: its name as the Lean fixtures write it, the IDs at
/// fault (each rule's own fields), and its text.
#[derive(IntoPyObject)]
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
#[derive(IntoPyObject)]
pub struct Validated {
    pub violations: Vec<Violation>,
    pub failure: Option<String>,
}

strings! {
    [from]
    pub enum Tier {
        Fast = "fast",
        Real = "real",
    }
}

tagged! {
    [from, into]
    /// One run of a claim's test.
    pub enum RunId {
        Faithful { world: String } = "faithful",
        WrongWorld { world: String } = "wrong_world",
        Unreachable { about: String } = "unreachable",
        Control { control: String } = "control",
        Real = "real",
        InProcess { world: String } = "in_process",
        Perturbation { perturbation: String } = "perturbation",
    }
}

/// A run `plan` names, and its name in reports.
#[derive(IntoPyObject)]
pub struct PlannedRun {
    pub run: RunId,
    pub name: String,
}

tagged! {
    [from]
    /// How one assertion came out: passed, or failed with its cause and, when
    /// known, where.
    pub enum EventOutcome {
        Passed = "passed",
        Failed { cause: String, at: Option<String> } = "failed",
    }
}

/// One assertion of a clause, at `site` when known.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct Event {
    pub clause: String,
    pub site: Option<String>,
    pub outcome: EventOutcome,
}

tagged! {
    [from]
    /// Why a run errored: a cause every wrapper detects, by kind, or a text
    /// the Python side makes (`cause`).
    pub enum Errored {
        Threw { message: String } = "threw",
        UnnamedAsserting = "unnamed_asserting",
        OtherClaimsClause { clause: String, of: String, run_of: String } = "other_claims_clause",
        UndeclaredClause { claim: String, clause: String } = "undeclared_clause",
        NestedClause { clause: String } = "nested_clause",
        Cause { text: String } = "cause",
    }
}

tagged! {
    [from, into]
    /// Why a run left no row, by kind (the value's end is `Run::dispose`).
    pub enum NoRow {
        RealFailed { message: String } = "real_failed",
        FactoryFailed { message: String } = "factory_failed",
        FactoryEnded { message: String } = "factory_ended",
        SkippedNoValue = "skipped_no_value",
        SkippedControlFailed = "skipped_control_failed",
    }
}

tagged! {
    [from]
    /// What a run came to: its assertion events in order and why it errored
    /// (none: it didn't), or no row and why.
    pub enum RunResult {
        Rows { events: Vec<Event>, errors: Vec<Errored> } = "rows",
        NoRow { reason: NoRow } = "no_row",
    }
}

tagged! {
    [from]
    /// How the run's own value ended: torn down, or its teardown raised,
    /// which leaves no row, after the run's own cause. A run with no value of
    /// its own (the control, the real run, a skipped run) gives `ok`.
    pub enum Dispose {
        Ok = "ok",
        Threw { message: String } = "threw",
    }
}

/// One run as the runner recorded it, where it ended, and the frames where
/// it last ended abnormally, when known.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct Run {
    pub run: RunId,
    pub result: RunResult,
    pub dispose: Dispose,
    pub at: Option<String>,
    pub backtrace: Option<String>,
}

tagged! {
    [into]
    /// Whether the real tier runs a planned run, or records it as skipped with
    /// no row and why.
    pub enum Scheduled {
        Run = "run",
        Skip { reason: NoRow } = "skip",
    }
}

tagged! {
    [from]
    /// What came of the real tier's real value: `real()` made it, and its
    /// teardown (after every run) went as `dispose` says; or `real()` raised
    /// `message`, so no run happened.
    pub enum RealValue {
        Made { dispose: Dispose, at: Option<String>, backtrace: Option<String> } = "made",
        Failed { message: String, at: Option<String>, backtrace: Option<String> } = "failed",
    }
}

tagged! {
    [from]
    /// What came of the subject's version probe on the real value (Decision
    /// 43): it has none; it has one but `real()` failed; it answered (a
    /// string, exactly as returned); or it raised or answered something
    /// other than a string, with its cause and its place, when known.
    pub enum Probed {
        NoProbe = "no_probe",
        NotRun = "not_run",
        Answered { answer: String } = "answered",
        Failed { message: String, at: Option<String> } = "failed",
    }
}

tagged! {
    [from]
    /// A declared, checked `version`: `"any"`, a range's text, or
    /// `nmax.exact(…)`'s values.
    pub enum DeclaredVersion {
        Any = "any",
        Range { text: String } = "range",
        Exact { values: Vec<String> } = "exact",
    }
}

/// The real tier's version check's inputs: the claim's declared version and
/// what its subject's probe came to.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct VersionInput {
    pub declared: DeclaredVersion,
    pub probe: Probed,
}

tagged! {
    [from, into]
    /// The header's version field of a red claim: the declared version as
    /// written, or annotated with what the version probe came to.
    pub enum VersionField {
        Declared = "declared",
        Observed { text: String } = "observed",
    }
}

/// A red claim's failure as `red_text` takes it: its text and the header's
/// version field.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct FailureText {
    pub text: String,
    pub version_field: VersionField,
}

/// A claim's judged runs: green, or the failure text (the reasons); the
/// block of runs; the site notes; the fast tier's notes; in the real tier,
/// the version note (before the block) and the header's version field.
#[derive(IntoPyObject)]
pub struct Judged {
    pub green: bool,
    pub failure: Option<String>,
    pub block: String,
    pub site_notes: Vec<String>,
    pub fast_tier_notes: Vec<String>,
    pub version_note: Option<String>,
    pub version_field: VersionField,
}

strings! {
    [from, into]
    pub enum Outcome {
        Pass = "pass",
        AssertFail = "assert_fail",
        Error = "error",
    }
}

/// A per-clause row of a stand-in or in-process table.
#[derive(FromPyObject, IntoPyObject)]
#[pyo3(from_item_all)]
pub struct ClauseRow {
    pub claim: String,
    pub clause: String,
    pub world: String,
    pub outcome: Outcome,
}

#[derive(FromPyObject, IntoPyObject)]
#[pyo3(from_item_all)]
pub struct UnreachableRow {
    pub claim: String,
    pub about: String,
    pub outcome: Outcome,
}

#[derive(FromPyObject, IntoPyObject)]
#[pyo3(from_item_all)]
pub struct RealRow {
    pub claim: String,
    pub clause: String,
    pub outcome: Outcome,
}

#[derive(FromPyObject, IntoPyObject)]
#[pyo3(from_item_all)]
pub struct ControlRow {
    pub claim: String,
    pub control: String,
    pub outcome: Outcome,
}

/// What the runs recorded, the verdict's input; a missing row is a run that
/// didn't happen.
#[derive(FromPyObject, IntoPyObject)]
#[pyo3(from_item_all)]
pub struct RunTable {
    pub stand_in: Vec<ClauseRow>,
    pub unreachable: Vec<UnreachableRow>,
    pub real: Vec<RealRow>,
    pub ctl: Vec<ControlRow>,
    pub proc: Vec<ClauseRow>,
}

/// Green, or the reasons in words.
#[derive(IntoPyObject)]
pub struct Verdict {
    pub green: bool,
    pub reasons: Vec<String>,
}

// Fixture-only: a whole model (spec/lean/fixtures), each claim either a
// declaration (`Claim`, the conversion `judge`'s neighbourhoods use) or,
// for what no declaration can say, the model's own shape.

/// `clause` needs `needs`.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct Need {
    pub clause: String,
    pub needs: String,
}

/// A wrong world's ID listed under a clause.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct Listed {
    pub clause: String,
    pub world: String,
}

tagged! {
    [from]
    pub enum RawEvidence {
        Tested {
            control: ControlRef,
            faithful: Vec<String>,
            fails_if: Vec<Listed>,
            perturbs: Vec<Listed>,
        } = "tested",
        Source = "source",
    }
}

/// A claim in the model's own shape: a source claim, or a tested claim
/// listing a wrong world or a need under a clause it doesn't declare.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct RawClaim {
    pub id: String,
    pub about: String,
    pub clauses: Vec<String>,
    pub needs: Vec<Need>,
    pub evidence: RawEvidence,
}

tagged! {
    [from]
    pub enum ModelClaim {
        Declared { claim: Claim } = "declared",
        Raw { claim: RawClaim } = "raw",
    }
}

/// A whole model: its claims in order, its stand-ins and perturbations, and
/// the interfaces with an unreachable stand-in.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct Model {
    pub claims: Vec<ModelClaim>,
    pub stand_ins: Vec<World>,
    pub perturbations: Vec<World>,
    pub unreachable: Vec<Interface>,
}

// Declarations as the Python side found them, for the declaration checks:
// each value arrives classified, with what was found (`found`, e.g. `a
// str`) when it isn't the expected shape. Python has no `timeout` (writer's
// call 7), so none is read.

tagged! {
    [from]
    /// A text given for a key: absent, a string, or another value.
    pub enum Text {
        Absent = "absent",
        Given { text: String } = "given",
        Other { found: String } = "other",
    }
}

tagged! {
    [from]
    /// A function given for a key or an argument: absent, a function, or
    /// another value.
    pub enum Callable {
        Absent = "absent",
        Function = "function",
        Other { found: String } = "other",
    }
}

tagged! {
    [from]
    /// The keyword arguments given: absent, a dict (its keys), or another
    /// value.
    pub enum Options {
        Absent = "absent",
        Given { keys: Vec<String> } = "given",
        Other { found: String } = "other",
    }
}

strings! {
    [from]
    /// What a value given where a declaration belongs turned out to be.
    pub enum DeclKind {
        Subject = "subject",
        StandIn = "stand_in",
        OwnCodeStandIn = "own_code_stand_in",
        Perturbation = "perturbation",
        Claim = "claim",
        Assumption = "assumption",
        Source = "source",
        Other = "other",
    }
}

/// A value given where a declaration belongs: its kind, and its name (a
/// declaration's ID, a subject's `about`) or, for `other`, what was found.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct Ref {
    pub kind: DeclKind,
    pub label: String,
}

tagged! {
    [from]
    /// A list of declarations: absent, a list, or another value.
    pub enum Refs {
        Absent = "absent",
        Given { refs: Vec<Ref> } = "given",
        Other { found: String } = "other",
    }
}

/// A clause's name and its text as found.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct ClauseText {
    pub name: String,
    pub text: Text,
}

tagged! {
    [from]
    /// `clauses`: absent, each clause's name and text, or another value.
    pub enum ClausesValue {
        Absent = "absent",
        Given { clauses: Vec<ClauseText> } = "given",
        Other { found: String } = "other",
    }
}

/// One `needs` entry: the needing clause and the clauses it needs.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct NeedsEntry {
    pub clause: String,
    pub needs: Vec<String>,
}

tagged! {
    [from]
    /// `needs`: absent, its entries, or a value of another shape.
    pub enum NeedsValue {
        Absent = "absent",
        Given { entries: Vec<NeedsEntry> } = "given",
        Other { found: String } = "other",
    }
}

/// One keyed `fails_if` entry: the clause and its wrong worlds.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct FailsIfEntry {
    pub clause: String,
    pub refs: Vec<Ref>,
}

tagged! {
    [from]
    /// `fails_if`: absent, a list (with `statement`), keyed by clause (with
    /// `clauses`), or a value of another shape.
    pub enum FailsIfValue {
        Absent = "absent",
        Flat { refs: Vec<Ref> } = "flat",
        Keyed { entries: Vec<FailsIfEntry> } = "keyed",
        Other { found: String } = "other",
    }
}

tagged! {
    [from]
    /// `control`: absent, `None`, or a value given for a claim.
    pub enum ControlValue {
        Absent = "absent",
        None = "none",
        Given { control: Ref } = "given",
    }
}

tagged! {
    [from]
    /// `version`: absent, `"any"`, a range's text, `nmax.exact(…)`'s values,
    /// or a value of another shape.
    pub enum VersionValue {
        Absent = "absent",
        Any = "any",
        Range { text: String } = "range",
        Exact { values: Vec<String> } = "exact",
        Other { found: String } = "other",
    }
}

/// `nmax.subject(about=…, real=…, unreachable=…, version_probe=…)` as found.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct SubjectDeclaration {
    pub options: Options,
    pub about: Text,
    pub real: Callable,
    pub unreachable: Callable,
    pub version_probe: Callable,
}

/// `@nmax.stand_in(subject, depends_on=[…])` on its factory, as found.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct StandInDeclaration {
    pub subject: Ref,
    pub name: Text,
    pub factory: Callable,
    pub options: Options,
    pub depends_on: Refs,
}

/// `@nmax.perturbation(subject)` on its factory, as found, with any keyword
/// arguments given.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct PerturbationDeclaration {
    pub subject: Ref,
    pub name: Text,
    pub factory: Callable,
    pub options: Options,
}

/// `@nmax.claim(subject, …)` on its body, as found.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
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
    pub body: Callable,
}

/// `nmax.assumption(name, about=…, statement=…, context=…)` as found.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct AssumptionDeclaration {
    pub name: Text,
    pub options: Options,
    pub about: Text,
    pub statement: Text,
    pub context: Text,
}

tagged! {
    [from]
    /// One source as found: a dict (its keys, its `url` and `quote`), or
    /// another value.
    pub enum SourceValue {
        Given { keys: Vec<String>, url: Text, quote: Text } = "given",
        Other { found: String } = "other",
    }
}

tagged! {
    [from]
    /// `sources`: absent, each source as found, or another value.
    pub enum SourcesValue {
        Absent = "absent",
        Given { sources: Vec<SourceValue> } = "given",
        Other { found: String } = "other",
    }
}

/// `nmax.source(name, about=…, statement=…, scope=…, version=…,
/// depends_on=…, sources=…)` as found.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct SourceDeclaration {
    pub name: Text,
    pub options: Options,
    pub about: Text,
    pub statement: Text,
    pub scope: Text,
    pub version: VersionValue,
    pub depends_on: Refs,
    pub sources: SourcesValue,
}

/// A clause's name and text, as a claim declared with clauses gives them.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct ClauseLine {
    pub name: String,
    pub text: String,
}

tagged! {
    [from]
    /// What a claim states: its `statement`, or its named clauses in
    /// declaration order.
    pub enum Stated {
        Statement { statement: String } = "statement",
        Clauses { clauses: Vec<ClauseLine> } = "clauses",
    }
}

/// A claim's header as declared: what it states, its scope, its version and
/// the assumptions it depends on.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct Header {
    pub stated: Stated,
    pub scope: String,
    pub version: DeclaredVersion,
    pub depends_on: Vec<Dependency>,
}

tagged! {
    [into]
    /// The ratchet's count of a listing's assumptions, or why it refused.
    pub enum Counted {
        Counted { count: usize } = "counted",
        Refused { message: String } = "refused",
    }
}

tagged! {
    [into]
    /// The ratchet's verdict: its ok line, or why it refused.
    pub enum Ratcheted {
        Ok { line: String } = "ok",
        Refused { message: String } = "refused",
    }
}

/// One source of a declared source claim: a page and an exact quote.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct Source {
    pub url: String,
    pub quote: String,
}

/// A declared source claim as its tiers read it: its ID, what it is
/// about, the report's header, and its sources in order.
#[derive(FromPyObject)]
#[pyo3(from_item_all)]
pub struct SourceClaim {
    pub id: String,
    pub about: String,
    pub header: Header,
    pub sources: Vec<Source>,
}

/// A source claim's tier: green, or the red text (the header, then the
/// failure); and the real tier's block once the sources were fetched.
#[derive(IntoPyObject)]
pub struct SourceJudged {
    pub green: bool,
    pub failure: Option<String>,
    pub block: Option<String>,
}
