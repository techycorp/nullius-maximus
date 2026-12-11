//! Ruby values read by hand into `nmax_core::bind`'s plain types (writer's
//! call 8). Values are Hashes with Symbol keys; a tagged union is a Hash
//! whose `:kind` is a Symbol naming its shape (`{ kind: :passed }`); a
//! string enum is a Symbol (`:fast`). Every reader fails closed, each with
//! an exact message: a missing key, an unknown key, a key that isn't a
//! Symbol, a value of the wrong type and an unknown tag are refused, and no
//! field defaults, `nil` included. A key is an Integer from 0 to
//! `u32::MAX`. The readers never call Ruby code: a Hash is walked with
//! `rb_hash_foreach` and read with `rb_hash_lookup2`, which skip `[]` and
//! default procs, and a value is told by its type, never by a method.

use magnus::r_hash::ForEach;
use magnus::value::{Qfalse, Qtrue};
use magnus::{Float, Integer, RArray, RHash, RString, Ruby, Symbol, Value, prelude::*};
use nmax_core::bind;
use nmax_core::events::{AssertFailure, Event};
use nmax_core::model::{About, ClaimId, ClauseId, WorldId};
use nmax_core::neighbourhood as nb;
use nmax_core::report::Dependency;
use nmax_core::run::{Outcome, RunId, Tier};
use nmax_core::version::{DeclaredVersion, Observed};

/// Why a value couldn't be read: of the wrong type where it was found
/// (`at`, an index path such as `[0]`), or refused with a whole message by
/// a nested reader.
pub enum Wrong {
    Type {
        at: String,
        expected: String,
        found: String,
    },
    Refused(String),
}

impl From<String> for Wrong {
    fn from(message: String) -> Self {
        Wrong::Refused(message)
    }
}

impl Wrong {
    fn of_type(expected: &str, v: Value) -> Self {
        Wrong::Type {
            at: String::new(),
            expected: expected.to_owned(),
            found: shown(v),
        }
    }

    /// This refusal for the value named `name` (`:key`, or an argument's
    /// name) of `owner`.
    pub fn message(self, owner: &str, name: &str) -> String {
        match self {
            Wrong::Type {
                at,
                expected,
                found,
            } => format!("nmax: {owner}: {name}{at} must be {expected}, not {found}"),
            Wrong::Refused(message) => message,
        }
    }
}

pub type Read<T> = Result<T, Wrong>;

/// A value as a refusal shows it, without calling Ruby code: `nil`, `true`
/// and `false` as written; an Integer, Float, String or Symbol with its
/// value (`the Integer 7`, `the String "x"`); anything else by its class
/// (`a Hash`, `an Array`).
pub fn shown(v: Value) -> String {
    if v.is_nil() {
        return "nil".to_owned();
    }
    if Qtrue::from_value(v).is_some() {
        return "true".to_owned();
    }
    if Qfalse::from_value(v).is_some() {
        return "false".to_owned();
    }
    if let Some(i) = Integer::from_value(v) {
        return match i.to_i128() {
            Ok(n) => format!("the Integer {n}"),
            Err(_) => "an Integer".to_owned(),
        };
    }
    if let Some(f) = Float::from_value(v) {
        return format!("the Float {:?}", f.to_f64());
    }
    if let Some(s) = RString::from_value(v) {
        return match s.to_string() {
            Ok(s) => format!("the String {s:?}"),
            Err(_) => "a String that isn't valid UTF-8".to_owned(),
        };
    }
    if let Some(s) = Symbol::from_value(v) {
        return match s.name() {
            Ok(name) => format!("the Symbol :{name}"),
            Err(_) => "a Symbol".to_owned(),
        };
    }
    // SAFETY: the class name is copied out at once.
    let class = unsafe { v.classname() }.into_owned();
    let article = match class.chars().next() {
        Some('A' | 'E' | 'I' | 'O' | 'U') => "an",
        _ => "a",
    };
    format!("{article} {class}")
}

/// A Symbol's name.
fn symbol_name(v: Value) -> Option<String> {
    Symbol::from_value(v).and_then(|s| s.name().ok().map(|n| n.into_owned()))
}

/// A Hash being read as `owner`: its keys, each a Symbol, read first, so
/// no lookup ever compares a key whose `eql?` is Ruby code.
pub struct Hash {
    owner: &'static str,
    hash: RHash,
    keys: Vec<String>,
}

impl Hash {
    fn new(owner: &'static str, v: Value) -> Read<Self> {
        let hash = RHash::from_value(v).ok_or_else(|| Wrong::of_type("a Hash", v))?;
        let mut keys = Vec::new();
        let mut refused = None;
        hash.foreach(|k: Value, _: Value| match symbol_name(k) {
            Some(name) => {
                keys.push(name);
                Ok(ForEach::Continue)
            }
            None => {
                refused = Some(format!(
                    "nmax: {owner}: a key must be a Symbol, not {}",
                    shown(k)
                ));
                Ok(ForEach::Stop)
            }
        })
        .map_err(|e| Wrong::Refused(format!("nmax: {owner}: internal: {e}")))?;
        match refused {
            Some(message) => Err(Wrong::Refused(message)),
            None => Ok(Hash { owner, hash, keys }),
        }
    }

    /// The Hash's values, once every key is one of `names`.
    fn fields(&self, names: &'static [&'static str]) -> Result<Fields<'_>, String> {
        if let Some(unknown) = self.keys.iter().find(|k| !names.contains(&k.as_str())) {
            return Err(format!("nmax: {}: unknown key :{unknown}", self.owner));
        }
        Ok(Fields { hash: self })
    }

    /// The tag of a tagged union: `:kind`, a Symbol naming one of `kinds`.
    fn kind(&self, kinds: &'static [&'static str]) -> Result<&'static str, String> {
        let v = self.lookup("kind")?;
        let Some(name) = symbol_name(v) else {
            return Err(Wrong::of_type("a Symbol", v).message(self.owner, ":kind"));
        };
        kinds.iter().copied().find(|k| *k == name).ok_or_else(|| {
            format!(
                "nmax: {}: unknown kind :{name}, expected one of {}",
                self.owner,
                symbols(kinds)
            )
        })
    }

    fn lookup(&self, name: &str) -> Result<Value, String> {
        if !self.keys.iter().any(|k| k == name) {
            return Err(format!("nmax: {}: missing key :{name}", self.owner));
        }
        let ruby = Ruby::get_with(self.hash);
        self.hash
            .get(ruby.sym_new(name))
            .ok_or_else(|| format!("nmax: {}: missing key :{name}", self.owner))
    }
}

/// A Hash's values, read by name.
pub struct Fields<'a> {
    hash: &'a Hash,
}

impl Fields<'_> {
    fn get<T: FromRuby>(&self, name: &str) -> Result<T, String> {
        let v = self.hash.lookup(name)?;
        T::read(v).map_err(|w| w.message(self.hash.owner, &format!(":{name}")))
    }
}

fn symbols(names: &[&str]) -> String {
    names
        .iter()
        .map(|n| format!(":{n}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A Symbol naming one of `names`.
fn symbol_of(v: Value, names: &'static [&'static str]) -> Read<&'static str> {
    let expected = format!("one of {}", symbols(names));
    symbol_name(v)
        .and_then(|name| names.iter().copied().find(|n| *n == name))
        .ok_or_else(|| Wrong::of_type(&expected, v))
}

/// A value read from Ruby.
pub trait FromRuby: Sized {
    fn read(v: Value) -> Read<Self>;
}

/// The argument `name` of the call `call`.
pub fn arg<T: FromRuby>(call: &str, name: &str, v: Value) -> Result<T, String> {
    T::read(v).map_err(|w| w.message(call, name))
}

impl FromRuby for String {
    fn read(v: Value) -> Read<Self> {
        RString::from_value(v)
            .ok_or_else(|| Wrong::of_type("a String", v))?
            .to_string()
            .map_err(|_| Wrong::of_type("a String in UTF-8", v))
    }
}

impl<T: FromRuby> FromRuby for Option<T> {
    fn read(v: Value) -> Read<Self> {
        if v.is_nil() {
            return Ok(None);
        }
        T::read(v).map(Some).map_err(|w| match w {
            Wrong::Type {
                at,
                expected,
                found,
            } if at.is_empty() => Wrong::Type {
                at,
                expected: format!("{expected} or nil"),
                found,
            },
            other => other,
        })
    }
}

impl<T: FromRuby> FromRuby for Vec<T> {
    fn read(v: Value) -> Read<Self> {
        let array = RArray::from_value(v).ok_or_else(|| Wrong::of_type("an Array", v))?;
        (0..array.len())
            .map(|i| {
                let item: Value = array
                    .entry(i as isize)
                    .map_err(|e| Wrong::Refused(format!("nmax: internal: {e}")))?;
                T::read(item).map_err(|w| match w {
                    Wrong::Type {
                        at,
                        expected,
                        found,
                    } => Wrong::Type {
                        at: format!("[{i}]{at}"),
                        expected,
                        found,
                    },
                    other => other,
                })
            })
            .collect()
    }
}

/// A declaration's key: an Integer from 0 to `u32::MAX`.
pub struct Key(pub u32);

impl FromRuby for Key {
    fn read(v: Value) -> Read<Self> {
        Integer::from_value(v)
            .and_then(|i| i.to_u32().ok())
            .map(Key)
            .ok_or_else(|| Wrong::of_type(&format!("an Integer from 0 to {}", u32::MAX), v))
    }
}

/// A count: an Integer from 0 up.
pub struct Count(pub usize);

impl FromRuby for Count {
    fn read(v: Value) -> Read<Self> {
        Integer::from_value(v)
            .and_then(|i| i.to_u64().ok())
            .and_then(|n| usize::try_from(n).ok())
            .map(Count)
            .ok_or_else(|| Wrong::of_type("a non-negative Integer", v))
    }
}

macro_rules! ids {
    ($($t:ty),*) => {$(
        impl FromRuby for $t {
            fn read(v: Value) -> Read<Self> {
                String::read(v).map(<$t>::new)
            }
        }
    )*};
}

ids!(ClaimId, ClauseId, WorldId, About);

impl FromRuby for Tier {
    fn read(v: Value) -> Read<Self> {
        Ok(match symbol_of(v, &["fast", "real"])? {
            "fast" => Tier::Fast,
            _ => Tier::Real,
        })
    }
}

impl FromRuby for Outcome {
    fn read(v: Value) -> Read<Self> {
        Ok(match symbol_of(v, &["pass", "assert_fail", "error"])? {
            "pass" => Outcome::Pass,
            "assert_fail" => Outcome::AssertFail,
            _ => Outcome::Error,
        })
    }
}

impl FromRuby for bind::DeclKind {
    fn read(v: Value) -> Read<Self> {
        use bind::DeclKind as D;
        Ok(
            match symbol_of(
                v,
                &[
                    "subject",
                    "stand_in",
                    "own_code_stand_in",
                    "perturbation",
                    "claim",
                    "assumption",
                    "source",
                    "other",
                ],
            )? {
                "subject" => D::Subject,
                "stand_in" => D::StandIn,
                "own_code_stand_in" => D::OwnCodeStandIn,
                "perturbation" => D::Perturbation,
                "claim" => D::Claim,
                "assumption" => D::Assumption,
                "source" => D::Source,
                _ => D::Other,
            },
        )
    }
}

/// A struct read from a Hash: `$owner` names it in refusals, and each field
/// is the key of its name.
macro_rules! record {
    ($t:ty, $owner:literal, |$f:ident| $body:expr, [$($name:literal),*]) => {
        impl FromRuby for $t {
            fn read(v: Value) -> Read<Self> {
                let h = Hash::new($owner, v)?;
                let $f = h.fields(&[$($name),*])?;
                Ok($body)
            }
        }
    };
}

/// A tagged union read from a Hash: its `:kind` names the variant, whose
/// fields are the Hash's other keys.
macro_rules! tagged {
    ($t:ty, $owner:literal, { $($kind:literal [$($name:literal),*] => |$f:ident| $body:expr),* $(,)? }) => {
        impl FromRuby for $t {
            fn read(v: Value) -> Read<Self> {
                let h = Hash::new($owner, v)?;
                match h.kind(&[$($kind),*])? {
                    $($kind => {
                        let $f = h.fields(&["kind" $(, $name)*])?;
                        Ok($body)
                    })*
                    _ => unreachable!("kind() returns one of the kinds"),
                }
            }
        }
    };
}

record!(
    nb::Interface<u32>,
    "interface",
    |f| nb::Interface {
        key: f.get::<Key>("key")?.0,
        about: f.get("about")?,
    },
    ["key", "about"]
);

record!(
    Dependency,
    "dependency",
    |f| Dependency {
        id: f.get("id")?,
        statement: f.get("statement")?,
    },
    ["id", "statement"]
);

record!(
    nb::World<u32>,
    "world",
    |f| nb::World {
        key: f.get::<Key>("key")?.0,
        id: f.get("id")?,
        interface: f.get("interface")?,
        depends_on: f.get("depends_on")?,
    },
    ["key", "id", "interface", "depends_on"]
);

tagged!(nb::WrongWorld<u32>, "wrong_world", {
    "stand_in" ["world"] => |f| nb::WrongWorld::StandIn(f.get("world")?),
    "perturbation" ["world"] => |f| nb::WrongWorld::Perturbation(f.get("world")?),
});

record!(
    nb::NamedClause<u32>,
    "named_clause",
    |f| nb::NamedClause {
        name: f.get("name")?,
        needs: f.get("needs")?,
        fails_if: f.get("fails_if")?,
    },
    ["name", "needs", "fails_if"]
);

tagged!(nb::Form<u32>, "form", {
    "statement" ["fails_if"] => |f| nb::Form::Statement { fails_if: f.get("fails_if")? },
    "named" ["clauses"] => |f| nb::Form::Named(f.get("clauses")?),
});

tagged!(bind::ControlRef, "control_ref", {
    "none" [] => |_f| bind::ControlRef::None,
    "claim" ["key", "id"] => |f| bind::ControlRef::Claim { key: f.get::<Key>("key")?.0, id: f.get("id")? },
});

record!(
    bind::Claim,
    "claim",
    |f| bind::Claim {
        key: f.get::<Key>("key")?.0,
        id: f.get("id")?,
        interface: f.get("interface")?,
        control: f.get("control")?,
        faithful: f.get("faithful")?,
        form: f.get("form")?,
    },
    ["key", "id", "interface", "control", "faithful", "form"]
);

record!(
    bind::Neighbourhood,
    "neighbourhood",
    |f| bind::Neighbourhood {
        claim: f.get("claim")?,
        control: f.get("control")?,
    },
    ["claim", "control"]
);

tagged!(RunId, "run_id", {
    "faithful" ["world"] => |f| RunId::Faithful(f.get("world")?),
    "wrong_world" ["world"] => |f| RunId::WrongWorld(f.get("world")?),
    "unreachable" ["about"] => |f| RunId::Unreachable(f.get("about")?),
    "control" ["control"] => |f| RunId::Control(f.get("control")?),
    "real" [] => |_f| RunId::Real,
    "in_process" ["world"] => |f| RunId::InProcess(f.get("world")?),
    "perturbation" ["perturbation"] => |f| RunId::Perturbation(f.get("perturbation")?),
});

/// An event's outcome: passed, or failed with its cause and place.
struct EventOutcome(Option<AssertFailure>);

tagged!(EventOutcome, "event_outcome", {
    "passed" [] => |_f| EventOutcome(None),
    "failed" ["cause", "at"] => |f| EventOutcome(Some(AssertFailure { cause: f.get("cause")?, at: f.get("at")? })),
});

record!(
    Event<String>,
    "event",
    |f| Event {
        clause: f.get("clause")?,
        site: f.get("site")?,
        failure: f.get::<EventOutcome>("outcome")?.0,
    },
    ["clause", "site", "outcome"]
);

tagged!(bind::Errored, "errored", {
    "threw" ["message"] => |f| bind::Errored::Threw { message: f.get("message")? },
    "unnamed_asserting" [] => |_f| bind::Errored::UnnamedAsserting,
    "other_claims_clause" ["clause", "of", "run_of"] => |f| bind::Errored::OtherClaimsClause {
        clause: f.get("clause")?,
        of: f.get("of")?,
        run_of: f.get("run_of")?,
    },
    "undeclared_clause" ["claim", "clause"] => |f| bind::Errored::UndeclaredClause {
        claim: f.get("claim")?,
        clause: f.get("clause")?,
    },
    "nested_clause" ["clause"] => |f| bind::Errored::NestedClause { clause: f.get("clause")? },
    "cause" ["text"] => |f| bind::Errored::Cause { text: f.get("text")? },
});

tagged!(bind::NoRow, "no_row", {
    "real_failed" ["message"] => |f| bind::NoRow::RealFailed { message: f.get("message")? },
    "factory_failed" ["message"] => |f| bind::NoRow::FactoryFailed { message: f.get("message")? },
    "factory_ended" ["message"] => |f| bind::NoRow::FactoryEnded { message: f.get("message")? },
    "skipped_no_value" [] => |_f| bind::NoRow::SkippedNoValue,
    "skipped_control_failed" [] => |_f| bind::NoRow::SkippedControlFailed,
});

tagged!(bind::RunResult, "run_result", {
    "rows" ["events", "errors"] => |f| bind::RunResult::Rows { events: f.get("events")?, errors: f.get("errors")? },
    "no_row" ["reason"] => |f| bind::RunResult::NoRow { reason: f.get("reason")? },
});

tagged!(bind::Dispose, "dispose", {
    "ok" [] => |_f| bind::Dispose::Ok,
    "threw" ["message"] => |f| bind::Dispose::Threw { message: f.get("message")? },
});

record!(
    bind::Run,
    "run",
    |f| bind::Run {
        run: f.get("run")?,
        result: f.get("result")?,
        dispose: f.get("dispose")?,
        at: f.get("at")?,
        backtrace: f.get("backtrace")?,
    },
    ["run", "result", "dispose", "at", "backtrace"]
);

tagged!(bind::RealValue, "real_value", {
    "made" ["dispose", "at", "backtrace"] => |f| bind::RealValue::Made {
        dispose: f.get("dispose")?,
        at: f.get("at")?,
        backtrace: f.get("backtrace")?,
    },
    "failed" ["message", "at", "backtrace"] => |f| bind::RealValue::Failed {
        message: f.get("message")?,
        at: f.get("at")?,
        backtrace: f.get("backtrace")?,
    },
});

tagged!(Observed, "probed", {
    "no_probe" [] => |_f| Observed::NoProbe,
    "not_run" [] => |_f| Observed::NotRun,
    "answered" ["answer"] => |f| Observed::Answered(f.get("answer")?),
    "failed" ["message", "at"] => |f| Observed::Failed { cause: f.get("message")?, at: f.get("at")? },
});

tagged!(DeclaredVersion, "declared_version", {
    "any" [] => |_f| DeclaredVersion::Any,
    "range" ["text"] => |f| DeclaredVersion::Range(f.get("text")?),
    "exact" ["values"] => |f| DeclaredVersion::Exact(f.get("values")?),
});

record!(
    bind::VersionInput,
    "version_input",
    |f| bind::VersionInput {
        declared: f.get("declared")?,
        probe: f.get("probe")?,
    },
    ["declared", "probe"]
);

tagged!(bind::VersionField, "version_field", {
    "declared" [] => |_f| bind::VersionField::Declared,
    "observed" ["text"] => |f| bind::VersionField::Observed { text: f.get("text")? },
});

record!(
    bind::FailureText,
    "failure_text",
    |f| bind::FailureText {
        text: f.get("text")?,
        version_field: f.get("version_field")?,
    },
    ["text", "version_field"]
);

record!(
    bind::ClauseRow,
    "clause_row",
    |f| bind::ClauseRow {
        claim: f.get("claim")?,
        clause: f.get("clause")?,
        world: f.get("world")?,
        outcome: f.get("outcome")?,
    },
    ["claim", "clause", "world", "outcome"]
);

record!(
    bind::UnreachableRow,
    "unreachable_row",
    |f| bind::UnreachableRow {
        claim: f.get("claim")?,
        about: f.get("about")?,
        outcome: f.get("outcome")?,
    },
    ["claim", "about", "outcome"]
);

record!(
    bind::RealRow,
    "real_row",
    |f| bind::RealRow {
        claim: f.get("claim")?,
        clause: f.get("clause")?,
        outcome: f.get("outcome")?,
    },
    ["claim", "clause", "outcome"]
);

record!(
    bind::ControlRow,
    "control_row",
    |f| bind::ControlRow {
        claim: f.get("claim")?,
        control: f.get("control")?,
        outcome: f.get("outcome")?,
    },
    ["claim", "control", "outcome"]
);

record!(
    bind::RunRows,
    "run_table",
    |f| bind::RunRows {
        stand_in: f.get("stand_in")?,
        unreachable: f.get("unreachable")?,
        real: f.get("real")?,
        ctl: f.get("ctl")?,
        proc: f.get("proc")?,
    },
    ["stand_in", "unreachable", "real", "ctl", "proc"]
);

// Fixture-only: a whole model (spec/lean/fixtures).

/// `clause` needs `needs`.
struct Need(ClauseId, ClauseId);

record!(
    Need,
    "need",
    |f| Need(f.get("clause")?, f.get("needs")?),
    ["clause", "needs"]
);

/// A wrong world's ID listed under a clause.
struct Listed(ClauseId, WorldId);

record!(
    Listed,
    "listed",
    |f| Listed(f.get("clause")?, f.get("world")?),
    ["clause", "world"]
);

fn pairs<A, B, T>(items: Vec<T>, pair: impl Fn(T) -> (A, B)) -> Vec<(A, B)> {
    items.into_iter().map(pair).collect()
}

tagged!(bind::RawEvidence, "raw_evidence", {
    "tested" ["control", "faithful", "fails_if", "perturbs"] => |f| bind::RawEvidence::Tested {
        control: f.get("control")?,
        faithful: f.get("faithful")?,
        fails_if: pairs(f.get::<Vec<Listed>>("fails_if")?, |l| (l.0, l.1)),
        perturbs: pairs(f.get::<Vec<Listed>>("perturbs")?, |l| (l.0, l.1)),
    },
    "source" [] => |_f| bind::RawEvidence::Source,
});

record!(
    bind::RawClaim,
    "raw_claim",
    |f| bind::RawClaim {
        id: f.get("id")?,
        about: f.get("about")?,
        clauses: f.get("clauses")?,
        needs: pairs(f.get::<Vec<Need>>("needs")?, |n| (n.0, n.1)),
        evidence: f.get("evidence")?,
    },
    ["id", "about", "clauses", "needs", "evidence"]
);

tagged!(bind::ModelClaim, "model_claim", {
    "declared" ["claim"] => |f| bind::ModelClaim::Declared(f.get("claim")?),
    "raw" ["claim"] => |f| bind::ModelClaim::Raw(f.get("claim")?),
});

record!(
    bind::Model,
    "model",
    |f| bind::Model {
        claims: f.get("claims")?,
        stand_ins: f.get("stand_ins")?,
        perturbations: f.get("perturbations")?,
        unreachable: f.get("unreachable")?,
    },
    ["claims", "stand_ins", "perturbations", "unreachable"]
);

// Declarations as the Ruby side found them, for the declaration checks:
// each value arrives classified, with what was found (`found`, e.g. `an
// Integer`) when it isn't the expected shape. Ruby has no `timeout`
// (writer's call 7), so none is read: the core gets `Millis::Absent`.

tagged!(bind::Text, "text", {
    "absent" [] => |_f| bind::Text::Absent,
    "given" ["text"] => |f| bind::Text::Given { text: f.get("text")? },
    "other" ["found"] => |f| bind::Text::Other { found: f.get("found")? },
});

tagged!(bind::Callable, "callable", {
    "absent" [] => |_f| bind::Callable::Absent,
    "function" [] => |_f| bind::Callable::Function,
    "other" ["found"] => |f| bind::Callable::Other { found: f.get("found")? },
});

tagged!(bind::Options, "options", {
    "absent" [] => |_f| bind::Options::Absent,
    "given" ["keys"] => |f| bind::Options::Given { keys: f.get("keys")? },
    "other" ["found"] => |f| bind::Options::Other { found: f.get("found")? },
});

record!(
    bind::Ref,
    "ref",
    |f| bind::Ref {
        kind: f.get("kind")?,
        label: f.get("label")?,
    },
    ["kind", "label"]
);

tagged!(bind::Refs, "refs", {
    "absent" [] => |_f| bind::Refs::Absent,
    "given" ["refs"] => |f| bind::Refs::Given { refs: f.get("refs")? },
    "other" ["found"] => |f| bind::Refs::Other { found: f.get("found")? },
});

record!(
    bind::ClauseText,
    "clause_text",
    |f| bind::ClauseText {
        name: f.get("name")?,
        text: f.get("text")?,
    },
    ["name", "text"]
);

tagged!(bind::ClausesValue, "clauses_value", {
    "absent" [] => |_f| bind::ClausesValue::Absent,
    "given" ["clauses"] => |f| bind::ClausesValue::Given { clauses: f.get("clauses")? },
    "other" ["found"] => |f| bind::ClausesValue::Other { found: f.get("found")? },
});

record!(
    bind::NeedsEntry,
    "needs_entry",
    |f| bind::NeedsEntry {
        clause: f.get("clause")?,
        needs: f.get("needs")?,
    },
    ["clause", "needs"]
);

tagged!(bind::NeedsValue, "needs_value", {
    "absent" [] => |_f| bind::NeedsValue::Absent,
    "given" ["entries"] => |f| bind::NeedsValue::Given { entries: f.get("entries")? },
    "other" ["found"] => |f| bind::NeedsValue::Other { found: f.get("found")? },
});

record!(
    bind::FailsIfEntry,
    "fails_if_entry",
    |f| bind::FailsIfEntry {
        clause: f.get("clause")?,
        refs: f.get("refs")?,
    },
    ["clause", "refs"]
);

tagged!(bind::FailsIfValue, "fails_if_value", {
    "absent" [] => |_f| bind::FailsIfValue::Absent,
    "flat" ["refs"] => |f| bind::FailsIfValue::Flat { refs: f.get("refs")? },
    "keyed" ["entries"] => |f| bind::FailsIfValue::Keyed { entries: f.get("entries")? },
    "other" ["found"] => |f| bind::FailsIfValue::Other { found: f.get("found")? },
});

tagged!(bind::ControlValue, "control_value", {
    "absent" [] => |_f| bind::ControlValue::Absent,
    "none" [] => |_f| bind::ControlValue::None,
    "given" ["control"] => |f| bind::ControlValue::Given { control: f.get("control")? },
});

tagged!(bind::VersionValue, "version_value", {
    "absent" [] => |_f| bind::VersionValue::Absent,
    "any" [] => |_f| bind::VersionValue::Any,
    "range" ["text"] => |f| bind::VersionValue::Range { text: f.get("text")? },
    "exact" ["values"] => |f| bind::VersionValue::Exact { values: f.get("values")? },
    "other" ["found"] => |f| bind::VersionValue::Other { found: f.get("found")? },
});

record!(
    bind::SubjectDeclaration,
    "subject_declaration",
    |f| bind::SubjectDeclaration {
        options: f.get("options")?,
        about: f.get("about")?,
        real: f.get("real")?,
        unreachable: f.get("unreachable")?,
        version_probe: f.get("version_probe")?,
    },
    ["options", "about", "real", "unreachable", "version_probe"]
);

record!(
    bind::StandInDeclaration,
    "stand_in_declaration",
    |f| bind::StandInDeclaration {
        subject: f.get("subject")?,
        name: f.get("name")?,
        factory: f.get("factory")?,
        options: f.get("options")?,
        depends_on: f.get("depends_on")?,
    },
    ["subject", "name", "factory", "options", "depends_on"]
);

record!(
    bind::PerturbationDeclaration,
    "perturbation_declaration",
    |f| bind::PerturbationDeclaration {
        subject: f.get("subject")?,
        name: f.get("name")?,
        factory: f.get("factory")?,
        options: f.get("options")?,
    },
    ["subject", "name", "factory", "options"]
);

record!(
    bind::ClaimDeclaration,
    "claim_declaration",
    |f| bind::ClaimDeclaration {
        subject: f.get("subject")?,
        name: f.get("name")?,
        options: f.get("options")?,
        statement: f.get("statement")?,
        clauses: f.get("clauses")?,
        needs: f.get("needs")?,
        scope: f.get("scope")?,
        version: f.get("version")?,
        depends_on: f.get("depends_on")?,
        control: f.get("control")?,
        faithful: f.get("faithful")?,
        fails_if: f.get("fails_if")?,
        timeout: bind::Millis::Absent,
        body: f.get("body")?,
    },
    [
        "subject",
        "name",
        "options",
        "statement",
        "clauses",
        "needs",
        "scope",
        "version",
        "depends_on",
        "control",
        "faithful",
        "fails_if",
        "body"
    ]
);

record!(
    bind::AssumptionDeclaration,
    "assumption_declaration",
    |f| bind::AssumptionDeclaration {
        name: f.get("name")?,
        options: f.get("options")?,
        about: f.get("about")?,
        statement: f.get("statement")?,
        context: f.get("context")?,
    },
    ["name", "options", "about", "statement", "context"]
);

tagged!(bind::SourceValue, "source_value", {
    "given" ["keys", "url", "quote"] => |f| bind::SourceValue::Given {
        keys: f.get("keys")?,
        url: f.get("url")?,
        quote: f.get("quote")?,
    },
    "other" ["found"] => |f| bind::SourceValue::Other { found: f.get("found")? },
});

tagged!(bind::SourcesValue, "sources_value", {
    "absent" [] => |_f| bind::SourcesValue::Absent,
    "given" ["sources"] => |f| bind::SourcesValue::Given { sources: f.get("sources")? },
    "other" ["found"] => |f| bind::SourcesValue::Other { found: f.get("found")? },
});

record!(
    bind::SourceDeclaration,
    "source_declaration",
    |f| bind::SourceDeclaration {
        name: f.get("name")?,
        options: f.get("options")?,
        about: f.get("about")?,
        statement: f.get("statement")?,
        scope: f.get("scope")?,
        version: f.get("version")?,
        depends_on: f.get("depends_on")?,
        sources: f.get("sources")?,
        timeout: bind::Millis::Absent,
    },
    [
        "name",
        "options",
        "about",
        "statement",
        "scope",
        "version",
        "depends_on",
        "sources"
    ]
);

/// A source claim as the source calls take it: its ID, its subject, the
/// header its report starts with, and its (url, quote) pairs.
pub struct SourceClaim {
    pub id: String,
    pub about: String,
    pub header: bind::Header,
    pub sources: Vec<SourcePair>,
}

pub struct SourcePair {
    pub url: String,
    pub quote: String,
}

impl SourceClaim {
    /// Its sources as `nmax-source` takes them.
    pub fn pairs(&self) -> Vec<(&str, &str)> {
        self.sources
            .iter()
            .map(|s| (s.url.as_str(), s.quote.as_str()))
            .collect()
    }
}

record!(
    SourceClaim,
    "source_claim",
    |f| SourceClaim {
        id: f.get("id")?,
        about: f.get("about")?,
        header: f.get("header")?,
        sources: f.get("sources")?,
    },
    ["id", "about", "header", "sources"]
);

record!(
    SourcePair,
    "source",
    |f| SourcePair {
        url: f.get("url")?,
        quote: f.get("quote")?,
    },
    ["url", "quote"]
);

/// A clause's name and text, as a claim declared with clauses gives them.
struct ClauseLine(String, String);

record!(
    ClauseLine,
    "clause_line",
    |f| ClauseLine(f.get("name")?, f.get("text")?),
    ["name", "text"]
);

tagged!(bind::Stated, "stated", {
    "statement" ["statement"] => |f| bind::Stated::Statement(f.get("statement")?),
    "clauses" ["clauses"] => |f| bind::Stated::Clauses(pairs(f.get::<Vec<ClauseLine>>("clauses")?, |c| (c.0, c.1))),
});

record!(
    bind::Header,
    "header",
    |f| bind::Header {
        stated: f.get("stated")?,
        scope: f.get("scope")?,
        version: f.get("version")?,
        depends_on: f.get("depends_on")?,
    },
    ["stated", "scope", "version", "depends_on"]
);
