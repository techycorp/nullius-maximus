//! Declarations as a binding found them, and the checks over them. Types
//! are erased at a binding, so each value arrives classified, with what was
//! found (`found`, in the binding's language's words, e.g. `a number`) when
//! it isn't the expected shape, and every key's absence is a tagged value.
//! The rules are the core's (`declare`, `version`, `assumption`, `quote`);
//! the rest are the checks Rust's types make at compile time (a position
//! given the wrong kind of declaration, a key of the wrong shape), worded
//! here through the [`Vocabulary`].

use crate::assumption::{self, Field};
use crate::declare::{self, Decl, Key, Vocabulary};
use crate::quote::{Schemes, check_sources};
use crate::version;

use super::words::{Words, words};

/// A text given for a key: absent, a string, or a value of another kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Text {
    Absent,
    Given { text: String },
    Other { found: String },
}

/// A number of milliseconds given for a key: absent, a number (`text`
/// spells it as the language does, e.g. `NaN`), or a value of another kind.
#[derive(Clone, Debug, PartialEq)]
pub enum Millis {
    Absent,
    Given { ms: f64, text: String },
    Other { found: String },
}

/// A function given for a key or an argument: absent, a function, or a
/// value of another kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Callable {
    Absent,
    Function,
    Other { found: String },
}

/// An options argument: absent, a map (its own keys), or a value of
/// another kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Options {
    Absent,
    Given { keys: Vec<String> },
    Other { found: String },
}

/// What a value given where a declaration belongs turned out to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeclKind {
    Subject,
    StandIn,
    /// A stand-in for our own code (S4 a): no subject, no claims, so never
    /// a claim's faithful stand-in, wrong world or control.
    OwnCodeStandIn,
    Perturbation,
    Claim,
    Assumption,
    Source,
    Other,
}

/// A value given where a declaration belongs: its kind, and its name (a
/// declaration's ID, a subject's `about`) or, for `Other`, what was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ref {
    pub kind: DeclKind,
    pub label: String,
}

/// A list of declarations: absent, a list, or a value of another kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refs {
    Absent,
    Given { refs: Vec<Ref> },
    Other { found: String },
}

/// A clause's name and its text as found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClauseText {
    pub name: String,
    pub text: Text,
}

/// `clauses`: absent, each clause's name and text, or a value of another
/// kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClausesValue {
    Absent,
    Given { clauses: Vec<ClauseText> },
    Other { found: String },
}

/// One `needs` entry: the needing clause and the clauses it needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeedsEntry {
    pub clause: String,
    pub needs: Vec<String>,
}

/// `needs`: absent, its entries, or a value of another shape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NeedsValue {
    Absent,
    Given { entries: Vec<NeedsEntry> },
    Other { found: String },
}

/// One keyed `fails_if` entry: the clause and its wrong worlds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailsIfEntry {
    pub clause: String,
    pub refs: Vec<Ref>,
}

/// `fails_if`: absent, a list (with `statement`), keyed by clause (with
/// `clauses`), or a value of another shape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FailsIfValue {
    Absent,
    Flat { refs: Vec<Ref> },
    Keyed { entries: Vec<FailsIfEntry> },
    Other { found: String },
}

/// `control`: absent, none, or a value given for a claim.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ControlValue {
    Absent,
    None,
    Given { control: Ref },
}

/// `version`: absent, `"any"`, a range's text, `exact(…)`'s values, or a
/// value of another shape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VersionValue {
    Absent,
    Any,
    Range { text: String },
    Exact { values: Vec<String> },
    Other { found: String },
}

/// A subject's declaration as found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubjectDeclaration {
    pub options: Options,
    pub about: Text,
    pub real: Callable,
    pub unreachable: Callable,
    pub version_probe: Callable,
}

/// A stand-in's declaration as found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StandInDeclaration {
    pub subject: Ref,
    pub name: Text,
    pub factory: Callable,
    pub options: Options,
    pub depends_on: Refs,
}

/// A perturbation's declaration as found, with any options given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PerturbationDeclaration {
    pub subject: Ref,
    pub name: Text,
    pub factory: Callable,
    pub options: Options,
}

/// A claim's declaration as found.
#[derive(Clone, Debug, PartialEq)]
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

/// An assumption's declaration as found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssumptionDeclaration {
    pub name: Text,
    pub options: Options,
    pub about: Text,
    pub statement: Text,
    pub context: Text,
}

/// One source as found: a map (its own keys, its `url` and `quote`), or a
/// value of another kind.
#[derive(Clone, Debug, PartialEq, Eq)]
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

/// `sources`: absent, each source as found, or a value of another kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourcesValue {
    Absent,
    Given { sources: Vec<SourceValue> },
    Other { found: String },
}

/// A source claim's declaration as found.
#[derive(Clone, Debug, PartialEq)]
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

/// The refusals found so far, in order, and the words they are written in.
struct Refusals<'v> {
    v: &'v Vocabulary,
    w: &'static Words,
    out: Vec<String>,
}

impl<'v> Refusals<'v> {
    fn new(v: &'v Vocabulary) -> Self {
        Self {
            v,
            w: words(v.syntax),
            out: Vec::new(),
        }
    }

    fn add(&mut self, who: &str, rule: impl AsRef<str>) {
        self.out.push(format!("{who}: {}", rule.as_ref()));
    }

    fn core(&mut self, result: Result<(), declare::DeclareError>) {
        if let Err(e) = result {
            self.out.push(e.message(self.v));
        }
    }

    /// A declaration's name: a non-empty string.
    fn name(&mut self, who: &str, name: &Text) {
        match name {
            Text::Given { text } if text.trim().is_empty() => self.add(who, "the name is empty"),
            Text::Given { .. } => {}
            Text::Absent => match self.w.no_name {
                Some(text) => self.add(who, text),
                None => {
                    let (name, absent) = (self.w.name, self.w.absent);
                    self.add(who, format!("the name is {name}, not {absent}"));
                }
            },
            Text::Other { found } => {
                let name = self.w.name;
                self.add(who, format!("the name is {name}, not {found}"));
            }
        }
    }

    /// The first argument: a subject.
    fn subject_arg(&mut self, who: &str, r: &Ref) {
        if r.kind != DeclKind::Subject {
            let makes = self.w.makes_subject;
            self.add(
                who,
                format!(
                    "the first argument is a subject (made by `{makes}`), not {}",
                    named(r)
                ),
            );
        }
    }

    /// A callable given for a key: `what` names it.
    fn function(&mut self, who: &str, what: &str, c: &Callable) {
        self.callable(who, what, self.w.function, c);
    }

    /// A factory or a body: `what` names it.
    fn block(&mut self, who: &str, what: &str, c: &Callable) {
        if matches!(c, Callable::Absent) {
            self.add(who, format!("{what} {}", self.w.no_block));
        } else {
            self.callable(who, what, self.w.block, c);
        }
    }

    /// A callable, `is` what it must be, e.g. `a function`.
    fn callable(&mut self, who: &str, what: &str, is: &str, c: &Callable) {
        match c {
            Callable::Function => {}
            Callable::Absent => {
                let absent = self.w.absent;
                self.add(who, format!("{what} is {is}, not {absent}"));
            }
            Callable::Other { found } => self.add(who, format!("{what} is {is}, not {found}")),
        }
    }

    /// The options' keys, each one of `expected`; the options themselves a
    /// map (or absent when `optional`). False when they aren't, so their
    /// keys aren't read.
    fn keys(&mut self, who: &str, o: &Options, expected: &[&str], optional: bool) -> bool {
        let map = self.w.map;
        match o {
            Options::Absent if optional => true,
            Options::Absent => {
                let absent = self.w.absent;
                self.add(who, format!("the options are {map}, not {absent}"));
                false
            }
            Options::Other { found } => {
                self.add(who, format!("the options are {map}, not {found}"));
                false
            }
            Options::Given { keys } => {
                let list = match expected {
                    [one] => (*one).to_owned(),
                    [rest @ .., last] => format!("{} or {last}", rest.join(", ")),
                    [] => String::new(),
                };
                for k in keys.iter().filter(|k| !expected.contains(&k.as_str())) {
                    self.add(who, format!("unknown key `{k}`; expected {list}"));
                }
                true
            }
        }
    }

    /// A list of declarations, each of `kinds`.
    fn refs(&mut self, who: &str, key: &str, rs: &Refs, kinds: &[DeclKind], lists: &str) {
        match rs {
            Refs::Absent => {}
            Refs::Other { found } => {
                let list = self.w.list;
                self.add(who, format!("`{key}` is {list}, not {found}"));
            }
            Refs::Given { refs } => {
                for r in refs.iter().filter(|r| !kinds.contains(&r.kind)) {
                    self.add(who, format!("`{key}` lists {lists}, not {}", named(r)));
                }
            }
        }
    }

    fn depends_on(&mut self, who: &str, rs: &Refs) {
        let key = self.w.depends_on;
        self.refs(who, key, rs, &[DeclKind::Assumption], "assumptions");
    }

    /// A text key that must be a string when given.
    fn string(&mut self, who: &str, key: &str, t: &Text) -> Option<String> {
        match t {
            Text::Absent => None,
            Text::Given { text } => Some(text.clone()),
            Text::Other { found } => {
                let is = self.w.text;
                self.add(who, format!("`{key}` is {is}, not {found}"));
                None
            }
        }
    }

    /// `timeout`: the generated test's timeout, a positive finite number of
    /// milliseconds.
    fn timeout(&mut self, who: &str, t: &Millis) {
        let found = match t {
            Millis::Absent => return,
            Millis::Given { ms, .. } if ms.is_finite() && *ms > 0.0 => return,
            Millis::Given { text, .. } => text,
            Millis::Other { found } => found,
        };
        self.add(
            who,
            format!("`timeout` is a positive number of milliseconds, not {found}"),
        );
    }

    /// `version`'s grammar, through the core's parser.
    fn version(&mut self, who: &str, v: &VersionValue) {
        let result = match v {
            VersionValue::Absent | VersionValue::Any => Ok(()),
            VersionValue::Range { text } => version::parse_range(text).map(|_| ()),
            VersionValue::Exact { values } => {
                version::check_exact(&values.iter().map(String::as_str).collect::<Vec<_>>())
            }
            VersionValue::Other { found } => {
                let (any, exact) = (self.w.any, self.w.exact);
                self.add(
                    who,
                    format!(
                        "`version` is a range (`\">=1.2, <2\"`), `{any}`, or `{exact}(\"…\", …)`, not {found}"
                    ),
                );
                Ok(())
            }
        };
        if let Err(e) = result {
            self.add(who, format!("`version`: {e}"));
        }
    }

    /// `fails_if`'s entries: wrong worlds only.
    fn wrong_worlds(&mut self, f: &FailsIfValue) {
        let who = self.v.claim;
        let fails_if = Key::FailsIf.name(self.v.syntax);
        let lists = "wrong worlds, each a stand-in or a perturbation";
        let all: Vec<&Ref> = match f {
            FailsIfValue::Flat { refs } => refs.iter().collect(),
            FailsIfValue::Keyed { entries } => entries.iter().flat_map(|e| &e.refs).collect(),
            FailsIfValue::Absent => vec![],
            FailsIfValue::Other { found } => {
                let (list, map, lists) = (self.w.list, self.w.map, self.w.lists);
                self.add(
                    who,
                    format!(
                        "`{fails_if}` is {list} of wrong worlds or {map} of clause names to {lists} of them, not {found}"
                    ),
                );
                vec![]
            }
        };
        for r in all
            .into_iter()
            .filter(|r| !matches!(r.kind, DeclKind::StandIn | DeclKind::Perturbation))
        {
            self.add(who, format!("`{fails_if}` lists {lists}, not {}", named(r)));
        }
    }

    /// The core's form rules over `form`; a form that couldn't be read,
    /// once the checks before it found nothing, is refused as nmax's own
    /// fault.
    fn form_rules(&mut self, form: Option<declare::Form>) {
        match form {
            Some(f) => self.core(declare::check_form(&f).map(|_| ())),
            None => {
                let who = self.v.claim;
                self.add(who, UNREAD_FORM);
            }
        }
    }
}

/// How a refusal names a declaration given in the wrong place.
fn named(r: &Ref) -> String {
    match r.kind {
        DeclKind::Subject => format!("the subject `{}`", r.label),
        DeclKind::StandIn => format!("the stand-in `{}`", r.label),
        DeclKind::OwnCodeStandIn => format!("the own-code stand-in `{}`", r.label),
        DeclKind::Perturbation => format!("the perturbation `{}`", r.label),
        DeclKind::Claim => format!("the claim `{}`", r.label),
        DeclKind::Assumption => format!("the assumption `{}`", r.label),
        DeclKind::Source => format!("the source claim `{}`", r.label),
        DeclKind::Other => r.label.clone(),
    }
}

const fn given(t: &Text) -> bool {
    !matches!(t, Text::Absent)
}

/// A subject's refusals, in order; none means accepted.
///
/// # Panics
///
/// With `Vocabulary::RUST`: Rust's declarations are checked by its
/// macros, never through a binding.
pub fn check_subject(d: &SubjectDeclaration, v: &Vocabulary) -> Vec<String> {
    let mut out = Refusals::new(v);
    let who = out.w.subject;
    if !out.keys(who, &d.options, out.w.subject_keys, false) {
        return out.out;
    }
    match &d.about {
        Text::Absent => out.add(who, "`about` is required"),
        t => {
            out.string(who, "about", t);
        }
    }
    out.function(who, "`real`", &d.real);
    out.function(who, "`unreachable`", &d.unreachable);
    if !matches!(d.version_probe, Callable::Absent) {
        let probe = format!("`{}`", out.w.version_probe);
        out.function(who, &probe, &d.version_probe);
    }
    out.out
}

/// A stand-in's refusals, in order; none means accepted.
///
/// # Panics
///
/// With `Vocabulary::RUST`: Rust's declarations are checked by its
/// macros, never through a binding.
pub fn check_stand_in(d: &StandInDeclaration, v: &Vocabulary) -> Vec<String> {
    let mut out = Refusals::new(v);
    let who = out.w.stand_in;
    out.subject_arg(who, &d.subject);
    out.name(who, &d.name);
    out.block(who, "the factory", &d.factory);
    if !out.keys(who, &d.options, out.w.stand_in_keys, true) {
        return out.out;
    }
    out.depends_on(who, &d.depends_on);
    out.out
}

/// A perturbation's refusals, in order; none means accepted.
///
/// # Panics
///
/// With `Vocabulary::RUST`: Rust's declarations are checked by its
/// macros, never through a binding.
pub fn check_perturbation(d: &PerturbationDeclaration, v: &Vocabulary) -> Vec<String> {
    let mut out = Refusals::new(v);
    let who = out.w.perturbation;
    out.subject_arg(who, &d.subject);
    out.name(who, &d.name);
    out.block(who, "the factory", &d.factory);
    let depends_on = out.w.depends_on;
    match &d.options {
        Options::Absent => {}
        Options::Given { keys } if keys.iter().any(|k| k == depends_on) => out.add(
            who,
            format!(
                "a perturbation has no `{depends_on}`: it is the real subject set up differently; the claims listing it can declare their own"
            ),
        ),
        _ => out.add(who, "a perturbation takes no options"),
    }
    out.out
}

/// An assumption's refusals, in order; none means accepted.
///
/// # Panics
///
/// With `Vocabulary::RUST`: Rust's declarations are checked by its
/// macros, never through a binding.
pub fn check_assumption(d: &AssumptionDeclaration, v: &Vocabulary) -> Vec<String> {
    let mut out = Refusals::new(v);
    let who = out.w.assumption;
    out.name(who, &d.name);
    if !out.keys(who, &d.options, &["about", "statement", "context"], false) {
        return out.out;
    }
    for (field, t) in [
        (Field::About, &d.about),
        (Field::Statement, &d.statement),
        (Field::Context, &d.context),
    ] {
        let key = field.name();
        match t {
            Text::Absent => {
                let assign = out.w.assign;
                out.add(who, format!("`{key}` is required (`{key}{assign}\"…\"`)"));
            }
            t => {
                if let Some(text) = out.string(who, key, t)
                    && let Err(e) = assumption::check_field(field, &text)
                {
                    out.add(who, e.to_string());
                }
            }
        }
    }
    out.out
}

/// The clause keys as the core's form, when every one has its shape.
fn form(d: &ClaimDeclaration) -> Option<declare::Form> {
    let labels = |rs: &[Ref]| rs.iter().map(|r| r.label.clone()).collect::<Vec<_>>();
    Some(declare::Form {
        statement: given(&d.statement),
        clauses: match &d.clauses {
            ClausesValue::Absent => None,
            ClausesValue::Given { clauses } => Some(
                clauses
                    .iter()
                    .map(|c| match &c.text {
                        Text::Given { text } => Some((c.name.clone(), text.clone())),
                        _ => None,
                    })
                    .collect::<Option<Vec<_>>>()?,
            ),
            ClausesValue::Other { .. } => return None,
        },
        needs: match &d.needs {
            NeedsValue::Absent => None,
            NeedsValue::Given { entries } => Some(
                entries
                    .iter()
                    .map(|e| (e.clause.clone(), e.needs.clone()))
                    .collect(),
            ),
            NeedsValue::Other { .. } => return None,
        },
        fails_if: match &d.fails_if {
            FailsIfValue::Flat { refs } => declare::FailsIf::Flat(labels(refs)),
            FailsIfValue::Keyed { entries } => declare::FailsIf::Keyed(
                entries
                    .iter()
                    .map(|e| (e.clause.clone(), labels(&e.refs)))
                    .collect(),
            ),
            FailsIfValue::Absent | FailsIfValue::Other { .. } => return None,
        },
    })
}

/// A claim's refusals, in order; none means accepted. The form's rules
/// read the keys the other checks check, so they run once those hold.
///
/// # Panics
///
/// With `Vocabulary::RUST`: Rust's declarations are checked by its
/// macros, never through a binding.
pub fn check_claim(d: &ClaimDeclaration, v: &Vocabulary) -> Vec<String> {
    let who = v.claim;
    let mut out = Refusals::new(v);
    out.subject_arg(who, &d.subject);
    out.name(who, &d.name);
    if !out.keys(who, &d.options, out.w.claim_keys, false) {
        return out.out;
    }
    if let Some(s) = out.string(who, "statement", &d.statement) {
        out.core(declare::check_statement(Decl::Claim, &s));
    }
    let (map, lists) = (out.w.map, out.w.lists);
    match &d.clauses {
        ClausesValue::Other { found } => out.add(
            who,
            format!("`clauses` is {map} of clause names to texts, not {found}"),
        ),
        ClausesValue::Given { clauses } => {
            for c in clauses {
                let found = match &c.text {
                    Text::Given { .. } => continue,
                    Text::Absent => out.w.absent,
                    Text::Other { found } => found.as_str(),
                };
                let is = out.w.text;
                out.add(
                    who,
                    format!("clause `{}`'s text is {is}, not {found}", c.name),
                );
            }
        }
        ClausesValue::Absent => {}
    }
    if let NeedsValue::Other { found } = &d.needs {
        out.add(
            who,
            format!("`needs` is {map} of clause names to {lists} of clause names, not {found}"),
        );
    }
    if let Some(s) = out.string(who, "scope", &d.scope) {
        out.core(declare::check_scope(Decl::Claim, &s));
    }
    out.version(who, &d.version);
    out.core(declare::claim_keys(&declare::ClaimKeys {
        statement: given(&d.statement),
        clauses: !matches!(d.clauses, ClausesValue::Absent),
        scope: given(&d.scope),
        version: !matches!(d.version, VersionValue::Absent),
        control: !matches!(d.control, ControlValue::Absent),
        fails_if: !matches!(d.fails_if, FailsIfValue::Absent),
    }));
    if let ControlValue::Given { control } = &d.control
        && control.kind != DeclKind::Claim
    {
        let none = out.w.no_control;
        out.add(
            who,
            format!("`control` is {none} or a claim, not {}", named(control)),
        );
    }
    let stand_ins = format!("stand-ins (made by `{}`)", out.w.makes_stand_in);
    out.refs(
        who,
        "faithful",
        &d.faithful,
        &[DeclKind::StandIn],
        &stand_ins,
    );
    out.wrong_worlds(&d.fails_if);
    out.depends_on(who, &d.depends_on);
    out.timeout(who, &d.timeout);
    out.block(who, "the body", &d.body);
    if out.out.is_empty() {
        out.form_rules(form(d));
    }
    out.out
}

/// Each source's shape: a map with a string `url` and `quote` and no other
/// key; the pairs when every one has it. Each refusal names its source by
/// number, as the core's source rules do.
fn source_pairs(
    out: &mut Refusals<'_>,
    who: &str,
    sources: &[SourceValue],
) -> Option<Vec<(String, String)>> {
    let before = out.out.len();
    let mut pairs = Vec::new();
    for (i, s) in sources.iter().enumerate() {
        let n = i + 1;
        match s {
            SourceValue::Other { found } => {
                let (map, source) = (out.w.map, out.w.source);
                out.add(who, format!("source {n} is {map} {source}, not {found}"));
            }
            SourceValue::Given { keys, url, quote } => {
                for k in keys
                    .iter()
                    .filter(|k| !matches!(k.as_str(), "url" | "quote"))
                {
                    out.add(
                        who,
                        format!("source {n}: unknown key `{k}`; expected url and quote"),
                    );
                }
                let mut text = |key: &str, t: &Text| match t {
                    Text::Given { text } => Some(text.clone()),
                    Text::Absent => {
                        out.add(who, format!("source {n}: a source needs `{key}`"));
                        None
                    }
                    Text::Other { found } => {
                        let is = out.w.text;
                        out.add(who, format!("source {n}: `{key}` is {is}, not {found}"));
                        None
                    }
                };
                let url = text("url", url);
                let quote = text("quote", quote);
                if let (Some(u), Some(q)) = (url, quote) {
                    pairs.push((u, q));
                }
            }
        }
    }
    (out.out.len() == before).then_some(pairs)
}

/// A source claim's refusals, in order; none means accepted.
///
/// # Panics
///
/// With `Vocabulary::RUST`: Rust's declarations are checked by its
/// macros, never through a binding.
pub fn check_source(d: &SourceDeclaration, v: &Vocabulary) -> Vec<String> {
    let who = v.source;
    let mut out = Refusals::new(v);
    out.name(who, &d.name);
    // `clauses` has the macro's own refusal, not "unknown key".
    let options = match &d.options {
        Options::Given { keys } if keys.iter().any(|k| k == "clauses") => {
            out.add(
                who,
                "a source claim has one clause, its `statement`; `clauses` is for tested claims",
            );
            Options::Given {
                keys: keys.iter().filter(|k| *k != "clauses").cloned().collect(),
            }
        }
        o => o.clone(),
    };
    if !out.keys(who, &options, out.w.source_keys, false) {
        return out.out;
    }
    out.string(who, "about", &d.about);
    if let Some(s) = out.string(who, "statement", &d.statement) {
        out.core(declare::check_statement(Decl::Source, &s));
    }
    if let Some(s) = out.string(who, "scope", &d.scope) {
        out.core(declare::check_scope(Decl::Source, &s));
    }
    out.version(who, &d.version);
    match &d.sources {
        SourcesValue::Absent => {}
        SourcesValue::Other { found } => {
            let (list, source) = (out.w.list, out.w.source);
            out.add(who, format!("`sources` is {list} of {source}, not {found}"));
        }
        SourcesValue::Given { sources } => {
            if let Some(pairs) = source_pairs(&mut out, who, sources) {
                let pairs: Vec<(&str, &str)> = pairs
                    .iter()
                    .map(|(u, q)| (u.as_str(), q.as_str()))
                    .collect();
                if let Err(errors) = check_sources(&pairs, Schemes::HttpsOnly) {
                    for e in errors {
                        out.add(who, e.to_string());
                    }
                }
            }
        }
    }
    out.core(declare::source_keys(&declare::SourceKeys {
        sources: !matches!(d.sources, SourcesValue::Absent),
        about: given(&d.about),
        statement: given(&d.statement),
        scope: given(&d.scope),
        version: !matches!(d.version, VersionValue::Absent),
    }));
    out.depends_on(who, &d.depends_on);
    out.timeout(who, &d.timeout);
    out.out
}

const UNREAD_FORM: &str = "nmax couldn't read this claim's form though its keys passed their checks (a bug in nmax; nothing was declared)";

#[cfg(test)]
mod tests;
