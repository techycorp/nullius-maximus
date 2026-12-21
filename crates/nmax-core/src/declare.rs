//! Declaration checks: the rules a claim's or a source claim's declaration
//! must meet before anything runs. Plain data in (names, texts, which keys
//! were given, the clause, `needs` and `fails_if` structure with paths as
//! text); a typed error out, with its message and the [`Place`] in the
//! declaration it is about, so each wrapper reports it where the user wrote
//! it (the Rust macros at the token's span).
//!
//! Messages name the declaration through a [`Vocabulary`]; Rust's is the
//! default.

use std::fmt;

/// Which declaration a check is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decl {
    Claim,
    Source,
}

/// The per-language names and verbs in the core's messages: declaration
/// messages here, the report's texts (`crate::report`) and the ratchet's
/// (`crate::ratchet`), with the generated assumption test's name the
/// ratchet counts. Built only in this crate, one constant per language, so
/// fields can be added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Vocabulary {
    /// The claim declaration, e.g. `nmax::claim`.
    pub claim: &'static str,
    /// The source-claim declaration, e.g. `nmax::source`.
    pub source: &'static str,
    /// The call asserting a named clause, e.g. `nmax::clause`.
    pub clause: &'static str,
    /// The call asserting the implicit clause, e.g. `nmax::asserting`.
    pub asserting: &'static str,
    /// How a run or a step ends abnormally, e.g. `panicked`.
    pub ended: &'static str,
    /// The injected value's end, e.g. `drop`.
    pub value_end: &'static str,
    /// The tool whose listing the ratchet counts, e.g. `cargo`.
    pub lister: &'static str,
    /// How an assumption's generated test name ends in that listing, e.g.
    /// `::nmax_assumption`.
    pub assumption_test: &'static str,
    /// The declaration of a stand-in, as strict mode's refusal names it, e.g.
    /// `@nmax.stand_in`.
    pub stand_in: &'static str,
    /// The declaration of an own-code stand-in (S4 a), where the language
    /// has one, e.g. `@nmax.own_code_stand_in`.
    pub own_code_stand_in: Option<&'static str>,
    /// How declarations are written: the key names and hints in the
    /// declaration messages.
    pub syntax: Syntax,
}

/// How a language writes a declaration's keys: Rust's `fails_if = [K: […]]`,
/// TypeScript's `failsIf: { K: […] }`, Python's `fails_if={"K": […]}` or
/// Ruby's `fails_if: { K: […] }`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Syntax {
    Rust,
    Ts,
    Python,
    Ruby,
}

/// A required key of a claim or a source claim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Sources,
    About,
    Statement,
    Scope,
    Version,
    Control,
    FailsIf,
}

impl Key {
    /// The key's name, written in `s`.
    pub fn name(self, s: Syntax) -> &'static str {
        match (self, s) {
            (Key::Sources, _) => "sources",
            (Key::About, _) => "about",
            (Key::Statement, _) => "statement",
            (Key::Scope, _) => "scope",
            (Key::Version, _) => "version",
            (Key::Control, _) => "control",
            (Key::FailsIf, Syntax::Rust | Syntax::Python | Syntax::Ruby) => "fails_if",
            (Key::FailsIf, Syntax::Ts) => "failsIf",
        }
    }

    /// How to write the key in `decl`, in `s`.
    fn hint(self, decl: Decl, s: Syntax) -> &'static str {
        use Syntax::{Python, Ruby, Rust, Ts};
        match (decl, self, s) {
            (Decl::Claim, Key::Statement, Rust) => {
                "`statement = \"…\"`, or named clauses: `clauses = [K = \"…\", …]`"
            }
            (Decl::Claim, Key::Statement, Ts | Ruby) => {
                "`statement: \"…\"`, or named clauses: `clauses: { K: \"…\", … }`"
            }
            (Decl::Claim, Key::Statement, Python) => {
                "`statement=\"…\"`, or named clauses: `clauses={\"K\": \"…\", …}`"
            }
            (Decl::Claim, Key::Scope, Rust) => {
                "`scope = \"…\"`: where the test's setup differs from real use, or that it doesn't"
            }
            (Decl::Claim, Key::Scope, Ts | Ruby) => {
                "`scope: \"…\"`: where the test's setup differs from real use, or that it doesn't"
            }
            (Decl::Claim, Key::Scope, Python) => {
                "`scope=\"…\"`: where the test's setup differs from real use, or that it doesn't"
            }
            (Decl::Claim, Key::Version, Rust) => {
                "`version = \">=1.2, <2\"`, `any` for a subject with no version, or `exact(\"…\")` for an opaque one"
            }
            (Decl::Claim, Key::Version, Ts) => {
                "`version: \">=1.2, <2\"`, `\"any\"` for a subject with no version, or `exact(\"…\")` for an opaque one"
            }
            (Decl::Claim, Key::Version, Python) => {
                "`version=\">=1.2, <2\"`, `\"any\"` for a subject with no version, or `nmax.exact(\"…\")` for an opaque one"
            }
            (Decl::Claim, Key::Version, Ruby) => {
                "`version: \">=1.2, <2\"`, `:any` for a subject with no version, or `Nmax.exact(\"…\")` for an opaque one"
            }
            (Decl::Claim, Key::Control, Rust) => "`control = none` or a claim's path",
            (Decl::Claim, Key::Control, Ts) => "`control: \"none\"` or a claim",
            (Decl::Claim, Key::Control, Python) => "`control=None` or a claim",
            (Decl::Claim, Key::Control, Ruby) => "`control: :none` or a claim",
            (Decl::Claim, Key::FailsIf, Rust) => {
                "`fails_if = [wrong worlds]`, each a stand-in or a perturbation"
            }
            (Decl::Claim, Key::FailsIf, Ts) => {
                "`failsIf: [wrong worlds]`, each a stand-in or a perturbation"
            }
            (Decl::Claim, Key::FailsIf, Python) => {
                "`fails_if=[wrong worlds]`, each a stand-in or a perturbation"
            }
            (Decl::Claim, Key::FailsIf, Ruby) => {
                "`fails_if: [wrong worlds]`, each a stand-in or a perturbation"
            }
            (Decl::Source, Key::Sources, Rust) => "`sources = [(url = \"…\", quote = \"…\")]`",
            (Decl::Source, Key::Sources, Ts | Ruby) => "`sources: [{ url: \"…\", quote: \"…\" }]`",
            (Decl::Source, Key::Sources, Python) => {
                "`sources=[{\"url\": \"…\", \"quote\": \"…\"}]`"
            }
            (Decl::Source, Key::About, Rust) => "`about = \"…\"`",
            (Decl::Source, Key::About, Ts | Ruby) => "`about: \"…\"`",
            (Decl::Source, Key::About, Python) => "`about=\"…\"`",
            (Decl::Source, Key::Statement, Rust) => "`statement = \"…\"`",
            (Decl::Source, Key::Statement, Ts | Ruby) => "`statement: \"…\"`",
            (Decl::Source, Key::Statement, Python) => "`statement=\"…\"`",
            (Decl::Source, Key::Scope, Rust) => {
                "`scope = \"…\"`: where the quoted pages may differ from the subject our code uses, or that they don't"
            }
            (Decl::Source, Key::Scope, Ts | Ruby) => {
                "`scope: \"…\"`: where the quoted pages may differ from the subject our code uses, or that they don't"
            }
            (Decl::Source, Key::Scope, Python) => {
                "`scope=\"…\"`: where the quoted pages may differ from the subject our code uses, or that they don't"
            }
            (Decl::Source, Key::Version, Rust) => {
                "`version = \">=1.2, <2\"`, the versions the quoted pages describe; `any` or `exact(\"…\")`"
            }
            (Decl::Source, Key::Version, Ts) => {
                "`version: \">=1.2, <2\"`, the versions the quoted pages describe; `\"any\"` or `exact(\"…\")`"
            }
            (Decl::Source, Key::Version, Python) => {
                "`version=\">=1.2, <2\"`, the versions the quoted pages describe; `\"any\"` or `nmax.exact(\"…\")`"
            }
            (Decl::Source, Key::Version, Ruby) => {
                "`version: \">=1.2, <2\"`, the versions the quoted pages describe; `:any` or `Nmax.exact(\"…\")`"
            }
            (Decl::Claim, Key::Sources | Key::About, _)
            | (Decl::Source, Key::Control | Key::FailsIf, _) => {
                unreachable!("{self:?} isn't a key of {decl:?}")
            }
        }
    }
}

impl Vocabulary {
    pub const RUST: Self = Self {
        claim: "nmax::claim",
        source: "nmax::source",
        clause: "nmax::clause",
        asserting: "nmax::asserting",
        ended: "panicked",
        value_end: "drop",
        lister: "cargo",
        assumption_test: "::nmax_assumption",
        stand_in: "#[nmax::stand_in]",
        own_code_stand_in: None,
        syntax: Syntax::Rust,
    };

    /// TypeScript's, which the binding passes
    /// (the archive's ts-wrapper plan, "The vocabulary").
    pub const TS: Self = Self {
        claim: "nmax.claim",
        source: "nmax.source",
        clause: "t.clause",
        asserting: "t.asserting",
        ended: "threw",
        value_end: "dispose",
        lister: "vitest",
        assumption_test: " > nmax_assumption",
        stand_in: "nmax.standIn",
        own_code_stand_in: None,
        syntax: Syntax::Ts,
    };

    /// Python's, which its binding passes
    /// (the archive's python-wrapper plan, PY2).
    pub const PYTHON: Self = Self {
        claim: "nmax.claim",
        source: "nmax.source",
        clause: "t.clause",
        asserting: "t.asserting",
        ended: "raised",
        value_end: "teardown",
        lister: "pytest",
        assumption_test: "::nmax_assumption",
        stand_in: "@nmax.stand_in",
        own_code_stand_in: Some("@nmax.own_code_stand_in"),
        syntax: Syntax::Python,
    };

    /// Ruby's, which its binding passes
    /// (the archive's ruby-wrapper plan, writer's call 1).
    pub const RUBY: Self = Self {
        claim: "Nmax.claim",
        source: "Nmax.source",
        clause: "t.clause",
        asserting: "t.asserting",
        ended: "raised",
        value_end: "close",
        lister: "rspec",
        assumption_test: " nmax_assumption",
        stand_in: "Nmax.stand_in",
        own_code_stand_in: Some("Nmax.own_stand_in"),
        syntax: Syntax::Ruby,
    };

    pub fn name(&self, decl: Decl) -> &'static str {
        match decl {
            Decl::Claim => self.claim,
            Decl::Source => self.source,
        }
    }
}

impl Default for Vocabulary {
    fn default() -> Self {
        Self::RUST
    }
}

/// Where in the declaration an error is. Indices count from 0 in the input
/// as given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The declaration as a whole.
    Declaration,
    /// The `statement` text.
    Statement,
    /// The `scope` text.
    Scope,
    /// The `clauses` key.
    ClausesKey,
    /// The `clauses` list.
    ClauseList,
    /// The `needs` key.
    NeedsKey,
    /// Clause `i`'s name.
    ClauseName(usize),
    /// Clause `i`'s text.
    ClauseText(usize),
    /// Path `i` of a flat `fails_if`.
    FlatPath(usize),
    /// Entry `i` of a keyed `fails_if`: its clause name.
    FailsIfClause(usize),
    /// Entry `i` of a keyed `fails_if`, its path `j`.
    FailsIfPath(usize, usize),
    /// Entry `i` of `needs`: the needing clause's name.
    NeedsClause(usize),
    /// Entry `i` of `needs`, its needed clause `j`.
    Needed(usize, usize),
}

/// A declaration refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeclareError {
    /// Required keys left out, each with its hint, in the declaration's
    /// key order.
    Missing {
        decl: Decl,
        keys: Vec<Key>,
    },
    EmptyStatement(Decl),
    EmptyScope(Decl),
    StatementAndClauses,
    NeedsWithStatement,
    KeyedWithStatement,
    ClausesEmpty,
    Reserved {
        clause: usize,
        name: String,
    },
    NotUppercase {
        clause: usize,
        name: String,
    },
    DeclaredTwice {
        clause: usize,
        name: String,
    },
    EmptyClauseText {
        clause: usize,
        name: String,
    },
    FlatWithClauses,
    UnknownInFailsIf {
        entry: usize,
        name: String,
    },
    /// A path listed under clause `first`, then under `second` at
    /// `entry`'s path `path`.
    UnderTwoClauses {
        entry: usize,
        path: usize,
        text: String,
        first: String,
        second: String,
    },
    /// `needs` entry `entry` names an unknown clause: the needing one
    /// (`needed` is `None`) or its needed clause `needed`.
    UnknownInNeeds {
        entry: usize,
        needed: Option<usize>,
        name: String,
    },
    NeedsItself {
        entry: usize,
        needed: usize,
        name: String,
    },
    Cycle {
        entry: usize,
        needed: usize,
        clause: String,
        needs: String,
    },
    NoWrongWorld {
        clause: usize,
        name: String,
    },
}

impl DeclareError {
    /// The input element the error is about.
    pub fn at(&self) -> Place {
        use DeclareError::*;
        match self {
            Missing { .. } => Place::Declaration,
            EmptyStatement(_) => Place::Statement,
            EmptyScope(_) => Place::Scope,
            StatementAndClauses => Place::ClausesKey,
            NeedsWithStatement => Place::NeedsKey,
            KeyedWithStatement => Place::FailsIfClause(0),
            ClausesEmpty => Place::ClauseList,
            Reserved { clause, .. }
            | NotUppercase { clause, .. }
            | DeclaredTwice { clause, .. }
            | NoWrongWorld { clause, .. } => Place::ClauseName(*clause),
            EmptyClauseText { clause, .. } => Place::ClauseText(*clause),
            FlatWithClauses => Place::FlatPath(0),
            UnknownInFailsIf { entry, .. } => Place::FailsIfClause(*entry),
            UnderTwoClauses { entry, path, .. } => Place::FailsIfPath(*entry, *path),
            UnknownInNeeds {
                entry,
                needed: None,
                ..
            } => Place::NeedsClause(*entry),
            UnknownInNeeds {
                entry,
                needed: Some(k),
                ..
            }
            | NeedsItself {
                entry, needed: k, ..
            }
            | Cycle {
                entry, needed: k, ..
            } => Place::Needed(*entry, *k),
        }
    }

    fn decl(&self) -> Decl {
        use DeclareError::*;
        match self {
            Missing { decl, .. } | EmptyStatement(decl) | EmptyScope(decl) => *decl,
            StatementAndClauses
            | NeedsWithStatement
            | KeyedWithStatement
            | ClausesEmpty
            | Reserved { .. }
            | NotUppercase { .. }
            | DeclaredTwice { .. }
            | EmptyClauseText { .. }
            | FlatWithClauses
            | UnknownInFailsIf { .. }
            | UnderTwoClauses { .. }
            | UnknownInNeeds { .. }
            | NeedsItself { .. }
            | Cycle { .. }
            | NoWrongWorld { .. } => Decl::Claim,
        }
    }

    /// The rule broken, without the declaration's name, written in `s`.
    fn rule(&self, s: Syntax) -> String {
        use DeclareError::*;
        let fails_if = Key::FailsIf.name(s);
        match self {
            Missing { decl, keys } => match keys.as_slice() {
                [k] => format!("`{}` is required ({})", k.name(s), k.hint(*decl, s)),
                _ => {
                    let names: Vec<String> =
                        keys.iter().map(|k| format!("`{}`", k.name(s))).collect();
                    let (last, rest) = names.split_last().expect("several keys");
                    let hints: Vec<&str> = keys.iter().map(|k| k.hint(*decl, s)).collect();
                    format!(
                        "{} and {last} are required: {}",
                        rest.join(", "),
                        hints.join("; ")
                    )
                }
            },
            EmptyStatement(_) => "`statement` is empty".to_owned(),
            EmptyScope(Decl::Claim) => "`scope` is empty: say where the test's setup differs from real use, or that it doesn't".to_owned(),
            EmptyScope(Decl::Source) => "`scope` is empty: say where the quoted pages may differ from the subject our code uses, or that they don't".to_owned(),
            StatementAndClauses => "`statement` and `clauses` are exclusive: one implicit clause, or named clauses".to_owned(),
            NeedsWithStatement => format!(
                "`needs` names clauses: declare them with {}",
                match s {
                    Syntax::Rust => "`clauses = [K = \"…\", …]`",
                    Syntax::Ts | Syntax::Ruby => "`clauses: { K: \"…\", … }`",
                    Syntax::Python => "`clauses={\"K\": \"…\", …}`",
                }
            ),
            KeyedWithStatement => format!(
                "`{fails_if}` keyed by clause needs `clauses`; with `statement`, {} (stand-ins or perturbations)",
                match s {
                    Syntax::Rust => "`fails_if = [wrong worlds]`",
                    Syntax::Ts => "`failsIf: [wrong worlds]`",
                    Syntax::Python => "`fails_if=[wrong worlds]`",
                    Syntax::Ruby => "`fails_if: [wrong worlds]`",
                }
            ),
            ClausesEmpty => "`clauses` is empty".to_owned(),
            Reserved { name, .. } => format!("`{name}` is reserved; name the clause otherwise"),
            NotUppercase { name, .. } => format!(
                "clause name `{name}` isn't an uppercase identifier (e.g. `RETURNS_OK`)"
            ),
            DeclaredTwice { name, .. } => format!("clause `{name}` declared twice"),
            EmptyClauseText { name, .. } => format!("clause `{name}`'s text is empty"),
            FlatWithClauses => format!(
                "with `clauses`, `{fails_if}` lists each clause's wrong worlds: {} (stand-ins or perturbations)",
                keyed(s, "K")
            ),
            UnknownInFailsIf { name, .. } | UnknownInNeeds { name, .. } => {
                format!("no clause `{name}` in `clauses`")
            }
            UnderTwoClauses {
                text,
                first,
                second,
                ..
            } => format!(
                "`{text}` is listed under clauses {first} and {second}: a wrong world serves one clause"
            ),
            NeedsItself { name, .. } => format!("clause {name} needs itself: `needs` is acyclic"),
            Cycle { clause, needs, .. } => format!(
                "clause {clause} needs {needs}, which needs {clause} (directly or through other clauses): `needs` is acyclic"
            ),
            NoWrongWorld { name, .. } => format!(
                "clause `{name}` has no wrong world: list a stand-in or a perturbation under it in {}",
                keyed(s, name)
            ),
        }
    }

    /// The message, naming the declaration and its keys in `v`'s words.
    pub fn message(&self, v: &Vocabulary) -> String {
        format!("{}: {}", v.name(self.decl()), self.rule(v.syntax))
    }
}

impl fmt::Display for DeclareError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message(&Vocabulary::RUST))
    }
}

/// Which of a claim's required keys were given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClaimKeys {
    pub statement: bool,
    pub clauses: bool,
    pub scope: bool,
    pub version: bool,
    pub control: bool,
    pub fails_if: bool,
}

/// Which of a source claim's required keys were given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SourceKeys {
    pub sources: bool,
    pub about: bool,
    pub statement: bool,
    pub scope: bool,
    pub version: bool,
}

/// Every required key of a claim left out, in one error.
pub fn claim_keys(given: &ClaimKeys) -> Result<(), DeclareError> {
    missing(
        Decl::Claim,
        &[
            (Key::Statement, given.statement || given.clauses),
            (Key::Scope, given.scope),
            (Key::Version, given.version),
            (Key::Control, given.control),
            (Key::FailsIf, given.fails_if),
        ],
    )
}

/// Every required key of a source claim left out, in one error.
pub fn source_keys(given: &SourceKeys) -> Result<(), DeclareError> {
    missing(
        Decl::Source,
        &[
            (Key::Sources, given.sources),
            (Key::About, given.about),
            (Key::Statement, given.statement),
            (Key::Scope, given.scope),
            (Key::Version, given.version),
        ],
    )
}

/// A keyed `fails_if` listing clause `name`'s wrong worlds, written in `s`.
fn keyed(s: Syntax, name: &str) -> String {
    match s {
        Syntax::Rust => format!("`fails_if = [{name}: [wrong worlds], …]`"),
        Syntax::Ts => format!("`failsIf: {{ {name}: [wrong worlds], … }}`"),
        Syntax::Python => format!("`fails_if={{\"{name}\": [wrong worlds], …}}`"),
        Syntax::Ruby => format!("`fails_if: {{ {name}: [wrong worlds], … }}`"),
    }
}

/// The keys not given, as one error.
fn missing(decl: Decl, keys: &[(Key, bool)]) -> Result<(), DeclareError> {
    let keys: Vec<Key> = keys
        .iter()
        .filter(|(_, given)| !given)
        .map(|(k, _)| *k)
        .collect();
    if keys.is_empty() {
        Ok(())
    } else {
        Err(DeclareError::Missing { decl, keys })
    }
}

/// A `statement` says something.
pub fn check_statement(decl: Decl, text: &str) -> Result<(), DeclareError> {
    if text.trim().is_empty() {
        Err(DeclareError::EmptyStatement(decl))
    } else {
        Ok(())
    }
}

/// A `scope` says something.
pub fn check_scope(decl: Decl, text: &str) -> Result<(), DeclareError> {
    if text.trim().is_empty() {
        Err(DeclareError::EmptyScope(decl))
    } else {
        Ok(())
    }
}

/// A claim's `fails_if`: a flat list for `statement`, or each clause's
/// wrong worlds for `clauses`. Paths as written. An empty keyed list is
/// read as an empty flat one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FailsIf {
    Flat(Vec<String>),
    Keyed(Vec<(String, Vec<String>)>),
}

/// The keys that shape a claim's clauses, as given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Form {
    /// `statement` given.
    pub statement: bool,
    /// `clauses`, each name and text, if given.
    pub clauses: Option<Vec<(String, String)>>,
    /// `needs`, each needing clause with the clauses it needs, if given.
    pub needs: Option<Vec<(String, Vec<String>)>>,
    pub fails_if: FailsIf,
}

/// A claim's clauses, checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Checked {
    /// The implicit clause; its wrong worlds are the flat `fails_if`.
    Statement,
    /// Named clauses, one per input clause, in input order.
    Named(Vec<CheckedClause>),
}

/// One named clause, checked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CheckedClause {
    /// The clauses it needs, as indices into the input clauses, each once,
    /// in the order `needs` first names them.
    pub needs: Vec<usize>,
    /// The keyed `fails_if` entries listed under it, as indices, in order.
    pub fails_if: Vec<usize>,
}

/// Checks the clause keys against each other; the first error.
pub fn check_form(form: &Form) -> Result<Checked, DeclareError> {
    use DeclareError::*;
    let list = match (form.statement, &form.clauses) {
        (true, Some(_)) => return Err(StatementAndClauses),
        (true, None) => {
            if form.needs.is_some() {
                return Err(NeedsWithStatement);
            }
            return match &form.fails_if {
                FailsIf::Keyed(keyed) if !keyed.is_empty() => Err(KeyedWithStatement),
                _ => Ok(Checked::Statement),
            };
        }
        (false, Some(list)) => list,
        (false, None) => {
            // The other keys are `claim_keys`' to report; only this one is
            // missing here.
            let given = ClaimKeys {
                scope: true,
                version: true,
                control: true,
                fails_if: true,
                ..ClaimKeys::default()
            };
            return claim_keys(&given).map(|()| Checked::Statement);
        }
    };
    if list.is_empty() {
        return Err(ClausesEmpty);
    }
    for (i, (name, text)) in list.iter().enumerate() {
        let name = name.clone();
        if RESERVED.contains(&name.as_str()) {
            return Err(Reserved { clause: i, name });
        }
        if !uppercase(&name) {
            return Err(NotUppercase { clause: i, name });
        }
        if list[..i].iter().any(|(n, _)| *n == name) {
            return Err(DeclaredTwice { clause: i, name });
        }
        if text.trim().is_empty() {
            return Err(EmptyClauseText { clause: i, name });
        }
    }
    let index = |name: &str| list.iter().position(|(n, _)| n == name);
    let keyed: &[(String, Vec<String>)] = match &form.fails_if {
        FailsIf::Keyed(keyed) => keyed,
        FailsIf::Flat(paths) if paths.is_empty() => &[],
        FailsIf::Flat(_) => return Err(FlatWithClauses),
    };
    let mut clauses = vec![CheckedClause::default(); list.len()];
    let mut worlds = vec![0usize; list.len()];
    let mut seen: Vec<(&str, &str)> = Vec::new();
    for (e, (name, paths)) in keyed.iter().enumerate() {
        let Some(i) = index(name) else {
            return Err(UnknownInFailsIf {
                entry: e,
                name: name.clone(),
            });
        };
        for (p, path) in paths.iter().enumerate() {
            if let Some((_, other)) = seen.iter().find(|(t, o)| t == path && o != name) {
                return Err(UnderTwoClauses {
                    entry: e,
                    path: p,
                    text: path.clone(),
                    first: (*other).to_owned(),
                    second: name.clone(),
                });
            }
            seen.push((path, name));
        }
        clauses[i].fails_if.push(e);
        worlds[i] += paths.len();
    }
    let mut edges: Vec<(usize, usize, usize, usize)> = Vec::new();
    for (e, (j, ks)) in form.needs.iter().flatten().enumerate() {
        let Some(i) = index(j) else {
            return Err(UnknownInNeeds {
                entry: e,
                needed: None,
                name: j.clone(),
            });
        };
        for (n, k) in ks.iter().enumerate() {
            let Some(t) = index(k) else {
                return Err(UnknownInNeeds {
                    entry: e,
                    needed: Some(n),
                    name: k.clone(),
                });
            };
            edges.push((e, n, i, t));
        }
    }
    let graph: Vec<(usize, usize)> = edges.iter().map(|&(_, _, i, t)| (i, t)).collect();
    for &(e, n, i, t) in &edges {
        if i == t {
            return Err(NeedsItself {
                entry: e,
                needed: n,
                name: list[i].0.clone(),
            });
        }
        if reaches(&graph, t, i, &mut Vec::new()) {
            return Err(Cycle {
                entry: e,
                needed: n,
                clause: list[i].0.clone(),
                needs: list[t].0.clone(),
            });
        }
    }
    for (_, _, i, t) in edges {
        if !clauses[i].needs.contains(&t) {
            clauses[i].needs.push(t);
        }
    }
    if let Some(i) = worlds.iter().position(|w| *w == 0) {
        return Err(NoWrongWorld {
            clause: i,
            name: list[i].0.clone(),
        });
    }
    Ok(Checked::Named(clauses))
}

/// Names a wrapper's own items take beside a claim's clauses, or its
/// readers might take for them: refused as clause names.
const RESERVED: [&str; 6] = [
    "CLAIM",
    "STAND_IN",
    "WRONG_WORLD",
    "PERTURBATION",
    "ASSUMPTION",
    "SOURCE",
];

/// An uppercase identifier: a capital letter, then capitals, digits and
/// underscores.
fn uppercase(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_uppercase())
        && chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// `j` reaches `k` through `needs`, in one step or more.
fn reaches(needs: &[(usize, usize)], j: usize, k: usize, seen: &mut Vec<usize>) -> bool {
    needs.iter().filter(|(a, _)| *a == j).any(|&(_, b)| {
        b == k || {
            if seen.contains(&b) {
                return false;
            }
            seen.push(b);
            reaches(needs, b, k, seen)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCOPE_HINT: &str =
        "`scope = \"…\"`: where the test's setup differs from real use, or that it doesn't";
    const VERSION_HINT: &str = "`version = \">=1.2, <2\"`, `any` for a subject with no version, or `exact(\"…\")` for an opaque one";

    fn s(x: &str) -> String {
        x.to_owned()
    }

    fn clauses(names: &[&str]) -> Vec<(String, String)> {
        names.iter().map(|n| (s(n), format!("{n} holds"))).collect()
    }

    fn keyed(entries: &[(&str, &[&str])]) -> FailsIf {
        FailsIf::Keyed(
            entries
                .iter()
                .map(|(k, ps)| (s(k), ps.iter().map(|p| s(p)).collect()))
                .collect(),
        )
    }

    fn needs(entries: &[(&str, &[&str])]) -> Option<Vec<(String, Vec<String>)>> {
        Some(
            entries
                .iter()
                .map(|(j, ks)| (s(j), ks.iter().map(|k| s(k)).collect()))
                .collect(),
        )
    }

    /// Clauses `names`, each with its own wrong world.
    fn named(names: &[&str]) -> Form {
        Form {
            statement: false,
            clauses: Some(clauses(names)),
            needs: None,
            fails_if: FailsIf::Keyed(
                names
                    .iter()
                    .map(|n| (s(n), vec![format!("{}_stand_in", n.to_lowercase())]))
                    .collect(),
            ),
        }
    }

    fn refused(form: &Form) -> DeclareError {
        match check_form(form) {
            Err(e) => e,
            Ok(c) => panic!("accepted: {c:?}"),
        }
    }

    fn text(e: &DeclareError) -> String {
        e.to_string()
    }

    #[test]
    fn rust_is_the_default_vocabulary() {
        assert_eq!(Vocabulary::default(), Vocabulary::RUST);
        assert_eq!(Vocabulary::RUST.name(Decl::Claim), "nmax::claim");
        assert_eq!(Vocabulary::RUST.name(Decl::Source), "nmax::source");
    }

    // Missing keys.

    #[test]
    fn a_claim_missing_one_key_names_it_with_its_hint() {
        let given = ClaimKeys {
            statement: true,
            scope: true,
            version: true,
            control: true,
            ..ClaimKeys::default()
        };
        let e = claim_keys(&given).unwrap_err();
        assert_eq!(
            text(&e),
            "nmax::claim: `fails_if` is required (`fails_if = [wrong worlds]`, each a stand-in or a perturbation)"
        );
        assert_eq!(e.at(), Place::Declaration);
    }

    #[test]
    fn a_claim_missing_two_keys_names_both_in_one_message() {
        let given = ClaimKeys {
            statement: true,
            control: true,
            fails_if: true,
            ..ClaimKeys::default()
        };
        assert_eq!(
            text(&claim_keys(&given).unwrap_err()),
            format!(
                "nmax::claim: `scope` and `version` are required: {SCOPE_HINT}; {VERSION_HINT}"
            )
        );
    }

    #[test]
    fn a_claim_missing_three_keys_names_them_all_in_one_message() {
        let given = ClaimKeys {
            statement: true,
            fails_if: true,
            ..ClaimKeys::default()
        };
        assert_eq!(
            text(&claim_keys(&given).unwrap_err()),
            format!(
                "nmax::claim: `scope`, `version` and `control` are required: {SCOPE_HINT}; {VERSION_HINT}; `control = none` or a claim's path"
            )
        );
    }

    #[test]
    fn a_claim_with_neither_statement_nor_clauses_misses_statement() {
        let given = ClaimKeys {
            scope: true,
            version: true,
            control: true,
            fails_if: true,
            ..ClaimKeys::default()
        };
        assert_eq!(
            text(&claim_keys(&given).unwrap_err()),
            "nmax::claim: `statement` is required (`statement = \"…\"`, or named clauses: `clauses = [K = \"…\", …]`)"
        );
    }

    /// Every combination of given keys: refused exactly when one is
    /// missing, naming exactly the missing ones, in key order, in the one-
    /// or several-key form.
    #[test]
    fn a_claim_names_exactly_its_missing_keys_for_every_combination() {
        for bits in 0u32..64 {
            let on = |i: u32| bits & (1 << i) != 0;
            let given = ClaimKeys {
                statement: on(0),
                clauses: on(1),
                scope: on(2),
                version: on(3),
                control: on(4),
                fails_if: on(5),
            };
            let want: Vec<&str> = [
                ("statement", on(0) || on(1)),
                ("scope", on(2)),
                ("version", on(3)),
                ("control", on(4)),
                ("fails_if", on(5)),
            ]
            .into_iter()
            .filter(|(_, g)| !g)
            .map(|(k, _)| k)
            .collect();
            match claim_keys(&given) {
                Ok(()) => assert!(want.is_empty(), "{given:?} accepted, missing {want:?}"),
                Err(e) => {
                    let DeclareError::Missing { decl, keys } = &e else {
                        panic!("{given:?}: {e:?}");
                    };
                    assert_eq!(*decl, Decl::Claim);
                    let got: Vec<&str> = keys.iter().map(|k| k.name(Syntax::Rust)).collect();
                    assert_eq!(got, want, "{given:?}");
                    let t = text(&e);
                    if want.len() == 1 {
                        assert!(t.contains(&format!("`{}` is required (", want[0])), "{t}");
                    } else {
                        let names: Vec<String> = want.iter().map(|k| format!("`{k}`")).collect();
                        let (last, rest) = names.split_last().expect("several");
                        let head =
                            format!("nmax::claim: {} and {last} are required: ", rest.join(", "));
                        assert!(t.starts_with(&head), "{t}");
                        assert_eq!(t.matches("; ").count(), want.len() - 1, "{t}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_source_claim_missing_keys_names_them_all_in_its_order() {
        let given = SourceKeys {
            sources: true,
            statement: true,
            ..SourceKeys::default()
        };
        assert_eq!(
            text(&source_keys(&given).unwrap_err()),
            "nmax::source: `about`, `scope` and `version` are required: `about = \"…\"`; `scope = \"…\"`: where the quoted pages may differ from the subject our code uses, or that they don't; `version = \">=1.2, <2\"`, the versions the quoted pages describe; `any` or `exact(\"…\")`"
        );
        assert_eq!(
            text(&source_keys(&SourceKeys::default()).unwrap_err())
                .split(" are required")
                .next(),
            Some("nmax::source: `sources`, `about`, `statement`, `scope` and `version`")
        );
        let all = SourceKeys {
            sources: true,
            about: true,
            statement: true,
            scope: true,
            version: true,
        };
        assert_eq!(source_keys(&all), Ok(()));
        let one = SourceKeys {
            sources: false,
            ..all
        };
        assert_eq!(
            text(&source_keys(&one).unwrap_err()),
            "nmax::source: `sources` is required (`sources = [(url = \"…\", quote = \"…\")]`)"
        );
    }

    // Empty texts.

    #[test]
    fn a_blank_statement_or_scope_is_refused_and_a_written_one_is_not() {
        for blank in ["", " ", "\t\n "] {
            let e = check_statement(Decl::Claim, blank).unwrap_err();
            assert_eq!(text(&e), "nmax::claim: `statement` is empty");
            assert_eq!(e.at(), Place::Statement);
            assert_eq!(
                text(&check_statement(Decl::Source, blank).unwrap_err()),
                "nmax::source: `statement` is empty"
            );
            let e = check_scope(Decl::Claim, blank).unwrap_err();
            assert_eq!(
                text(&e),
                "nmax::claim: `scope` is empty: say where the test's setup differs from real use, or that it doesn't"
            );
            assert_eq!(e.at(), Place::Scope);
            assert_eq!(
                text(&check_scope(Decl::Source, blank).unwrap_err()),
                "nmax::source: `scope` is empty: say where the quoted pages may differ from the subject our code uses, or that they don't"
            );
        }
        assert_eq!(check_statement(Decl::Claim, " x "), Ok(()));
        assert_eq!(check_scope(Decl::Source, "real use"), Ok(()));
    }

    // Statement xor clauses; flat vs keyed `fails_if`.

    #[test]
    fn statement_and_clauses_together_are_refused_at_the_clauses_key() {
        let mut f = named(&["ZERO"]);
        f.statement = true;
        let e = refused(&f);
        assert_eq!(
            text(&e),
            "nmax::claim: `statement` and `clauses` are exclusive: one implicit clause, or named clauses"
        );
        assert_eq!(e.at(), Place::ClausesKey);
    }

    #[test]
    fn needs_with_statement_is_refused_at_the_needs_key() {
        let f = Form {
            statement: true,
            clauses: None,
            needs: needs(&[("ZERO", &["OTHER"])]),
            fails_if: FailsIf::Flat(vec![s("bad_stand_in")]),
        };
        let e = refused(&f);
        assert_eq!(
            text(&e),
            "nmax::claim: `needs` names clauses: declare them with `clauses = [K = \"…\", …]`"
        );
        assert_eq!(e.at(), Place::NeedsKey);
    }

    #[test]
    fn a_keyed_fails_if_with_statement_is_refused_at_its_first_clause() {
        let f = Form {
            statement: true,
            clauses: None,
            needs: None,
            fails_if: keyed(&[("ZERO", &["bad_stand_in"]), ("OTHER", &["x"])]),
        };
        let e = refused(&f);
        assert_eq!(
            text(&e),
            "nmax::claim: `fails_if` keyed by clause needs `clauses`; with `statement`, `fails_if = [wrong worlds]` (stand-ins or perturbations)"
        );
        assert_eq!(e.at(), Place::FailsIfClause(0));
    }

    /// A binding calling `check_form` on its own, the other keys given:
    /// only `statement` is missing.
    #[test]
    fn a_form_with_neither_statement_nor_clauses_misses_only_statement() {
        let f = Form {
            statement: false,
            clauses: None,
            needs: None,
            fails_if: FailsIf::Flat(vec![s("bad_stand_in")]),
        };
        let e = refused(&f);
        assert_eq!(
            text(&e),
            "nmax::claim: `statement` is required (`statement = \"…\"`, or named clauses: `clauses = [K = \"…\", …]`)"
        );
        assert_eq!(e.at(), Place::Declaration);
    }

    #[test]
    fn a_statement_with_a_flat_or_empty_fails_if_is_the_implicit_clause() {
        for fails_if in [
            FailsIf::Flat(vec![s("bad_stand_in")]),
            FailsIf::Flat(vec![]),
            FailsIf::Keyed(vec![]),
        ] {
            let f = Form {
                statement: true,
                clauses: None,
                needs: None,
                fails_if,
            };
            assert_eq!(check_form(&f), Ok(Checked::Statement));
        }
    }

    #[test]
    fn a_flat_fails_if_with_clauses_is_refused_at_its_first_path() {
        let f = Form {
            fails_if: FailsIf::Flat(vec![s("bad_stand_in"), s("denied_stand_in")]),
            ..named(&["ZERO", "NOT_DENIED"])
        };
        let e = refused(&f);
        assert_eq!(
            text(&e),
            "nmax::claim: with `clauses`, `fails_if` lists each clause's wrong worlds: `fails_if = [K: [wrong worlds], …]` (stand-ins or perturbations)"
        );
        assert_eq!(e.at(), Place::FlatPath(0));
    }

    // Clause names and texts.

    #[test]
    fn empty_clauses_are_refused_at_the_list() {
        let e = refused(&named(&[]));
        assert_eq!(text(&e), "nmax::claim: `clauses` is empty");
        assert_eq!(e.at(), Place::ClauseList);
    }

    #[test]
    fn every_reserved_name_is_refused_as_a_clause_name() {
        for r in [
            "CLAIM",
            "STAND_IN",
            "WRONG_WORLD",
            "PERTURBATION",
            "ASSUMPTION",
            "SOURCE",
        ] {
            let e = refused(&named(&["ZERO", r]));
            assert_eq!(
                text(&e),
                format!("nmax::claim: `{r}` is reserved; name the clause otherwise")
            );
            assert_eq!(e.at(), Place::ClauseName(1));
        }
    }

    #[test]
    fn fake_is_no_longer_a_reserved_clause_name() {
        assert!(check_form(&named(&["ZERO", "FAKE"])).is_ok());
    }

    #[test]
    fn a_clause_name_must_be_an_uppercase_identifier() {
        for bad in ["zero", "Zero", "ZERo", "_A", "1A", "", "A-B", "É", "r#A"] {
            let e = refused(&named(&["OK", bad]));
            assert_eq!(
                text(&e),
                format!(
                    "nmax::claim: clause name `{bad}` isn't an uppercase identifier (e.g. `RETURNS_OK`)"
                ),
                "{bad:?}"
            );
            assert_eq!(e.at(), Place::ClauseName(1));
        }
        for good in ["A", "A_1", "RETURNS_OK", "A__", "Z9"] {
            assert!(check_form(&named(&[good])).is_ok(), "{good:?}");
        }
    }

    #[test]
    fn a_clause_declared_twice_is_refused_at_its_second_name() {
        let f = Form {
            clauses: Some(clauses(&["ZERO", "NOT_DENIED", "ZERO"])),
            ..named(&["ZERO", "NOT_DENIED"])
        };
        let e = refused(&f);
        assert_eq!(text(&e), "nmax::claim: clause `ZERO` declared twice");
        assert_eq!(e.at(), Place::ClauseName(2));
    }

    #[test]
    fn a_blank_clause_text_is_refused_at_the_text() {
        let mut f = named(&["ZERO", "NOT_DENIED"]);
        f.clauses = Some(vec![(s("ZERO"), s("z")), (s("NOT_DENIED"), s(" "))]);
        let e = refused(&f);
        assert_eq!(text(&e), "nmax::claim: clause `NOT_DENIED`'s text is empty");
        assert_eq!(e.at(), Place::ClauseText(1));
    }

    #[test]
    fn each_clause_is_checked_whole_before_the_next() {
        let mut f = named(&["A", "B"]);
        // Clause 0's blank text comes before clause 1's bad name.
        f.clauses = Some(vec![(s("A"), s("")), (s("b"), s("b"))]);
        assert_eq!(refused(&f).at(), Place::ClauseText(0));
        // Within a clause, its name before its text.
        f.clauses = Some(vec![(s("a"), s(""))]);
        assert_eq!(refused(&f).at(), Place::ClauseName(0));
    }

    // Unknown clauses.

    #[test]
    fn an_unknown_clause_in_fails_if_is_refused_at_its_name() {
        let f = Form {
            fails_if: keyed(&[
                ("ZERO", &["bad_stand_in"]),
                ("NOT_DENYED", &["denied_stand_in"]),
            ]),
            ..named(&["ZERO", "NOT_DENIED"])
        };
        let e = refused(&f);
        assert_eq!(text(&e), "nmax::claim: no clause `NOT_DENYED` in `clauses`");
        assert_eq!(e.at(), Place::FailsIfClause(1));
    }

    #[test]
    fn an_unknown_clause_in_needs_is_refused_at_its_name() {
        let f = Form {
            needs: needs(&[("NOT_DENIED", &["ZERRO"])]),
            ..named(&["ZERO", "NOT_DENIED"])
        };
        let e = refused(&f);
        assert_eq!(text(&e), "nmax::claim: no clause `ZERRO` in `clauses`");
        assert_eq!(e.at(), Place::Needed(0, 0));
        let f = Form {
            needs: needs(&[("ZERO", &[]), ("NOPE", &["ZERO"])]),
            ..named(&["ZERO", "NOT_DENIED"])
        };
        let e = refused(&f);
        assert_eq!(text(&e), "nmax::claim: no clause `NOPE` in `clauses`");
        assert_eq!(e.at(), Place::NeedsClause(1));
    }

    // One path under two clauses.

    #[test]
    fn one_path_under_two_clauses_is_refused_at_its_second_listing() {
        let f = Form {
            fails_if: keyed(&[
                ("ZERO", &["bad_stand_in"]),
                ("NOT_DENIED", &["denied_stand_in", "bad_stand_in"]),
            ]),
            ..named(&["ZERO", "NOT_DENIED"])
        };
        let e = refused(&f);
        assert_eq!(
            text(&e),
            "nmax::claim: `bad_stand_in` is listed under clauses ZERO and NOT_DENIED: a wrong world serves one clause"
        );
        assert_eq!(e.at(), Place::FailsIfPath(1, 1));
    }

    /// Every keyed `fails_if` of up to three entries over clauses A and B
    /// and paths p and q: refused exactly when a path is under both, at
    /// the first such listing; otherwise each clause gets its entries.
    #[test]
    fn a_path_is_refused_exactly_when_it_serves_two_clauses() {
        let entries: Vec<(&str, Vec<&str>)> = ["A", "B"]
            .into_iter()
            .flat_map(|c| {
                [vec![], vec!["p"], vec!["q"], vec!["p", "q"]]
                    .into_iter()
                    .map(move |ps| (c, ps))
            })
            .collect();
        let mut lists: Vec<Vec<usize>> = vec![vec![]];
        for _ in 0..3 {
            let longer: Vec<Vec<usize>> = lists
                .iter()
                .filter(|l| l.len() == lists.last().map_or(0, Vec::len))
                .flat_map(|l| {
                    (0..entries.len()).map(move |i| {
                        let mut l = l.clone();
                        l.push(i);
                        l
                    })
                })
                .collect();
            lists.extend(longer);
        }
        assert_eq!(lists.len(), 1 + 8 + 64 + 512);
        for list in lists {
            let chosen: Vec<&(&str, Vec<&str>)> = list.iter().map(|&i| &entries[i]).collect();
            let fails_if = FailsIf::Keyed(
                chosen
                    .iter()
                    .map(|(c, ps)| (s(c), ps.iter().map(|p| s(p)).collect()))
                    .collect(),
            );
            let f = Form {
                statement: false,
                clauses: Some(clauses(&["A", "B"])),
                needs: None,
                fails_if,
            };
            // The first (entry, path) whose path an earlier entry of the
            // other clause listed.
            let clash = chosen.iter().enumerate().find_map(|(e, (c, ps))| {
                ps.iter()
                    .position(|p| {
                        chosen[..e]
                            .iter()
                            .any(|(c2, ps2)| c2 != c && ps2.contains(p))
                    })
                    .map(|j| (e, j))
            });
            let worlds = |c: &str| -> usize {
                chosen
                    .iter()
                    .filter(|(c2, _)| *c2 == c)
                    .map(|(_, ps)| ps.len())
                    .sum()
            };
            match (check_form(&f), clash) {
                (Err(e), Some((entry, path))) => {
                    assert_eq!(e.at(), Place::FailsIfPath(entry, path), "{list:?}");
                    assert!(matches!(e, DeclareError::UnderTwoClauses { .. }), "{e:?}");
                }
                (Err(e), None) => {
                    assert!(
                        matches!(e, DeclareError::NoWrongWorld { .. }),
                        "{list:?}: {e:?}"
                    );
                    assert!(worlds("A") == 0 || worlds("B") == 0, "{list:?}");
                }
                (Ok(Checked::Named(cs)), None) => {
                    assert_eq!(cs.len(), 2);
                    for (i, c) in ["A", "B"].into_iter().enumerate() {
                        let want: Vec<usize> = chosen
                            .iter()
                            .enumerate()
                            .filter(|(_, (c2, _))| *c2 == c)
                            .map(|(e, _)| e)
                            .collect();
                        assert_eq!(cs[i].fails_if, want, "{list:?}");
                        assert!(worlds(c) > 0, "{list:?}");
                    }
                }
                (got, clash) => panic!("{list:?}: {got:?}, clash {clash:?}"),
            }
        }
    }

    // Self-needs and cycles.

    #[test]
    fn a_clause_needing_itself_is_refused_at_the_need() {
        let f = Form {
            needs: needs(&[("ZERO", &["ZERO"])]),
            ..named(&["ZERO", "NOT_DENIED"])
        };
        let e = refused(&f);
        assert_eq!(
            text(&e),
            "nmax::claim: clause ZERO needs itself: `needs` is acyclic"
        );
        assert_eq!(e.at(), Place::Needed(0, 0));
    }

    #[test]
    fn two_clauses_needing_each_other_are_refused_at_the_first_need() {
        let f = Form {
            needs: needs(&[("ZERO", &["NOT_DENIED"]), ("NOT_DENIED", &["ZERO"])]),
            ..named(&["ZERO", "NOT_DENIED"])
        };
        let e = refused(&f);
        assert_eq!(
            text(&e),
            "nmax::claim: clause ZERO needs NOT_DENIED, which needs ZERO (directly or through other clauses): `needs` is acyclic"
        );
        assert_eq!(e.at(), Place::Needed(0, 0));
    }

    #[test]
    fn a_cycle_through_an_entrys_second_need_is_refused_at_that_need() {
        let f = Form {
            needs: needs(&[("A", &["C", "B"]), ("B", &["A"])]),
            ..named(&["A", "B", "C"])
        };
        let e = refused(&f);
        assert_eq!(
            text(&e),
            "nmax::claim: clause A needs B, which needs A (directly or through other clauses): `needs` is acyclic"
        );
        assert_eq!(e.at(), Place::Needed(0, 1));
        let f = Form {
            needs: needs(&[("B", &["C", "B"])]),
            ..named(&["A", "B", "C"])
        };
        assert_eq!(refused(&f).at(), Place::Needed(0, 1));
    }

    /// Every `needs` graph over four clauses, self-needs included (2^16),
    /// written twice: one entry per edge in a fixed order, and one entry
    /// per needing clause listing its needs. Refused exactly when the graph
    /// has a cycle, at the first edge on one (a self-need named as such),
    /// that edge's entry and its place in the entry; accepted with each
    /// clause's needs in edge order.
    #[test]
    fn needs_is_refused_exactly_when_it_has_a_cycle() {
        const N: usize = 4;
        let names = ["A", "B", "C", "D"];
        let edges: Vec<(usize, usize)> = (0..N).flat_map(|j| (0..N).map(move |k| (j, k))).collect();
        for bits in 0u32..(1 << edges.len()) {
            let on: Vec<(usize, usize)> = edges
                .iter()
                .enumerate()
                .filter(|(i, _)| bits & (1 << i) != 0)
                .map(|(_, e)| *e)
                .collect();
            // Reachability in one or more steps (Floyd-Warshall).
            let mut reach = [[false; N]; N];
            for &(j, k) in &on {
                reach[j][k] = true;
            }
            for m in 0..N {
                for a in 0..N {
                    for b in 0..N {
                        reach[a][b] |= reach[a][m] && reach[m][b];
                    }
                }
            }
            let first_on_cycle = on.iter().position(|&(j, k)| j == k || reach[k][j]);
            let one_per_edge: Vec<(String, Vec<String>)> = on
                .iter()
                .map(|&(j, k)| (s(names[j]), vec![s(names[k])]))
                .collect();
            // `on` is ordered by needing clause, so grouping keeps edge order.
            let mut grouped: Vec<(String, Vec<String>)> = Vec::new();
            let mut place_in_group: Vec<(usize, usize)> = Vec::new();
            for &(j, k) in &on {
                if grouped.last().is_none_or(|(n, _)| *n != names[j]) {
                    grouped.push((s(names[j]), Vec::new()));
                }
                let g = grouped.len() - 1;
                place_in_group.push((g, grouped[g].1.len()));
                grouped[g].1.push(s(names[k]));
            }
            for (written, is_grouped) in [(one_per_edge, false), (grouped, true)] {
                // Edge `i`'s (entry, place in the entry).
                let at = |i: usize| {
                    if is_grouped {
                        place_in_group[i]
                    } else {
                        (i, 0)
                    }
                };
                let f = Form {
                    needs: Some(written),
                    ..named(&names)
                };
                match (check_form(&f), first_on_cycle) {
                    (Ok(Checked::Named(cs)), None) => {
                        for (j, c) in cs.iter().enumerate() {
                            let want: Vec<usize> = on
                                .iter()
                                .filter(|(a, _)| *a == j)
                                .map(|(_, k)| *k)
                                .collect();
                            assert_eq!(c.needs, want, "{on:?}");
                        }
                    }
                    (Err(e), Some(i)) => {
                        let (entry, needed) = at(i);
                        assert_eq!(e.at(), Place::Needed(entry, needed), "{on:?}: {e:?}");
                        let (j, k) = on[i];
                        if j == k {
                            assert!(matches!(e, DeclareError::NeedsItself { .. }), "{e:?}");
                        } else {
                            assert!(matches!(e, DeclareError::Cycle { .. }), "{e:?}");
                            assert_eq!(
                                text(&e),
                                format!(
                                    "nmax::claim: clause {j} needs {k}, which needs {j} (directly or through other clauses): `needs` is acyclic",
                                    j = names[j],
                                    k = names[k]
                                )
                            );
                        }
                    }
                    (got, want) => panic!("{on:?}: {got:?}, first on a cycle {want:?}"),
                }
            }
        }
    }

    #[test]
    fn a_need_given_twice_is_kept_once_in_first_order() {
        let f = Form {
            needs: needs(&[("C", &["B", "A"]), ("C", &["B"]), ("B", &["A"])]),
            ..named(&["A", "B", "C"])
        };
        let Ok(Checked::Named(cs)) = check_form(&f) else {
            panic!("refused");
        };
        assert_eq!(cs[2].needs, vec![1, 0]);
        assert_eq!(cs[1].needs, vec![0]);
        assert_eq!(cs[0].needs, Vec::<usize>::new());
    }

    // A clause with no wrong world.

    #[test]
    fn a_clause_with_no_wrong_world_is_refused_at_its_name() {
        let f = Form {
            fails_if: keyed(&[("ZERO", &["bad_stand_in"])]),
            ..named(&["ZERO", "NOT_DENIED"])
        };
        let e = refused(&f);
        assert_eq!(
            text(&e),
            "nmax::claim: clause `NOT_DENIED` has no wrong world: list a stand-in or a perturbation under it in `fails_if = [NOT_DENIED: [wrong worlds], …]`"
        );
        assert_eq!(e.at(), Place::ClauseName(1));
        // An entry with no paths gives its clause none.
        let f = Form {
            fails_if: keyed(&[("ZERO", &[]), ("NOT_DENIED", &["d"])]),
            ..named(&["ZERO", "NOT_DENIED"])
        };
        assert_eq!(refused(&f).at(), Place::ClauseName(0));
        // With clauses, an empty flat list is no wrong world for any.
        let f = Form {
            fails_if: FailsIf::Flat(vec![]),
            ..named(&["ZERO"])
        };
        assert_eq!(refused(&f).at(), Place::ClauseName(0));
    }

    // The order between checks.

    #[test]
    fn the_checks_run_in_the_macros_order() {
        // fails_if's clause names before needs.
        let f = Form {
            needs: needs(&[("NOPE", &["A"])]),
            fails_if: keyed(&[("A", &["a"]), ("X", &["x"])]),
            ..named(&["A", "B"])
        };
        assert_eq!(refused(&f).at(), Place::FailsIfClause(1));
        // A path under two clauses before needs.
        let f = Form {
            needs: needs(&[("NOPE", &["A"])]),
            fails_if: keyed(&[("A", &["a"]), ("B", &["a"])]),
            ..named(&["A", "B"])
        };
        assert_eq!(refused(&f).at(), Place::FailsIfPath(1, 0));
        // An unknown need before a cycle, wherever they are.
        let f = Form {
            needs: needs(&[("A", &["A"]), ("B", &["NOPE"])]),
            ..named(&["A", "B"])
        };
        assert_eq!(refused(&f).at(), Place::Needed(1, 0));
        // A cycle before a clause with no wrong world.
        let f = Form {
            needs: needs(&[("A", &["A"])]),
            fails_if: keyed(&[("A", &["a"])]),
            ..named(&["A", "B"])
        };
        assert_eq!(refused(&f).at(), Place::Needed(0, 0));
        // Clause names before fails_if's shape.
        let f = Form {
            clauses: Some(clauses(&["a"])),
            fails_if: FailsIf::Flat(vec![s("p")]),
            ..named(&[])
        };
        assert_eq!(refused(&f).at(), Place::ClauseName(0));
        // An entry's clause name before its paths: entry 1 names X and
        // repeats entry 0's path.
        let f = Form {
            fails_if: keyed(&[("A", &["a"]), ("X", &["a"])]),
            ..named(&["A", "B"])
        };
        assert_eq!(refused(&f).at(), Place::FailsIfClause(1));
    }

    #[test]
    fn a_checked_claim_lists_each_clauses_entries_and_needs() {
        let f = Form {
            statement: false,
            clauses: Some(clauses(&["KNOWN", "IMPOSSIBLE"])),
            needs: needs(&[("IMPOSSIBLE", &["KNOWN"])]),
            fails_if: keyed(&[
                ("IMPOSSIBLE", &["answers_ok"]),
                ("KNOWN", &["always_zero"]),
                ("IMPOSSIBLE", &["other"]),
            ]),
        };
        assert_eq!(
            check_form(&f),
            Ok(Checked::Named(vec![
                CheckedClause {
                    needs: vec![],
                    fails_if: vec![1],
                },
                CheckedClause {
                    needs: vec![0],
                    fails_if: vec![0, 2],
                },
            ]))
        );
    }

    // The vocabulary.

    /// One of each error, both declarations' missing keys among them.
    fn one_of_each() -> Vec<DeclareError> {
        let mut errors = vec![
            claim_keys(&ClaimKeys::default()).unwrap_err(),
            source_keys(&SourceKeys::default()).unwrap_err(),
            check_statement(Decl::Claim, "").unwrap_err(),
            check_statement(Decl::Source, "").unwrap_err(),
            check_scope(Decl::Claim, "").unwrap_err(),
            check_scope(Decl::Source, "").unwrap_err(),
            refused(&named(&[])),
            refused(&named(&["CLAIM"])),
            refused(&named(&["a"])),
            refused(&named(&["A", "A"])),
            refused(&Form {
                statement: true,
                ..named(&["A"])
            }),
        ];
        errors.extend([
            DeclareError::NeedsWithStatement,
            DeclareError::KeyedWithStatement,
            DeclareError::FlatWithClauses,
            DeclareError::EmptyClauseText {
                clause: 0,
                name: s("A"),
            },
            DeclareError::UnknownInFailsIf {
                entry: 0,
                name: s("X"),
            },
            DeclareError::UnderTwoClauses {
                entry: 1,
                path: 0,
                text: s("p"),
                first: s("A"),
                second: s("B"),
            },
            DeclareError::UnknownInNeeds {
                entry: 0,
                needed: None,
                name: s("X"),
            },
            DeclareError::NeedsItself {
                entry: 0,
                needed: 0,
                name: s("A"),
            },
            DeclareError::Cycle {
                entry: 0,
                needed: 0,
                clause: s("A"),
                needs: s("B"),
            },
            DeclareError::NoWrongWorld {
                clause: 0,
                name: s("A"),
            },
        ]);
        errors
    }

    /// TypeScript's messages are Rust's with the declaration's name
    /// replaced, except where they write a key: there, TypeScript's key
    /// names and `key: value` hints.
    #[test]
    fn typescripts_messages_write_its_keys_and_syntax() {
        let ts = Vocabulary::TS;
        let written: Vec<(DeclareError, &str)> = vec![
            (
                claim_keys(&ClaimKeys::default()).unwrap_err(),
                "nmax.claim: `statement`, `scope`, `version`, `control` and `failsIf` are required: `statement: \"…\"`, or named clauses: `clauses: { K: \"…\", … }`; `scope: \"…\"`: where the test's setup differs from real use, or that it doesn't; `version: \">=1.2, <2\"`, `\"any\"` for a subject with no version, or `exact(\"…\")` for an opaque one; `control: \"none\"` or a claim; `failsIf: [wrong worlds]`, each a stand-in or a perturbation",
            ),
            (
                claim_keys(&ClaimKeys {
                    statement: true,
                    scope: true,
                    version: true,
                    control: true,
                    ..ClaimKeys::default()
                })
                .unwrap_err(),
                "nmax.claim: `failsIf` is required (`failsIf: [wrong worlds]`, each a stand-in or a perturbation)",
            ),
            (
                source_keys(&SourceKeys::default()).unwrap_err(),
                "nmax.source: `sources`, `about`, `statement`, `scope` and `version` are required: `sources: [{ url: \"…\", quote: \"…\" }]`; `about: \"…\"`; `statement: \"…\"`; `scope: \"…\"`: where the quoted pages may differ from the subject our code uses, or that they don't; `version: \">=1.2, <2\"`, the versions the quoted pages describe; `\"any\"` or `exact(\"…\")`",
            ),
            (
                DeclareError::NeedsWithStatement,
                "nmax.claim: `needs` names clauses: declare them with `clauses: { K: \"…\", … }`",
            ),
            (
                DeclareError::KeyedWithStatement,
                "nmax.claim: `failsIf` keyed by clause needs `clauses`; with `statement`, `failsIf: [wrong worlds]` (stand-ins or perturbations)",
            ),
            (
                DeclareError::FlatWithClauses,
                "nmax.claim: with `clauses`, `failsIf` lists each clause's wrong worlds: `failsIf: { K: [wrong worlds], … }` (stand-ins or perturbations)",
            ),
            (
                DeclareError::NoWrongWorld {
                    clause: 0,
                    name: s("A"),
                },
                "nmax.claim: clause `A` has no wrong world: list a stand-in or a perturbation under it in `failsIf: { A: [wrong worlds], … }`",
            ),
        ];
        for (e, text) in &written {
            assert_eq!(e.message(&ts), *text, "{e:?}");
        }
        for e in one_of_each() {
            let rust = e.message(&Vocabulary::RUST);
            let (name, rest) = rust.split_once(": ").expect("a name, then the rule");
            assert!(name == "nmax::claim" || name == "nmax::source", "{rust}");
            assert!(!rest.is_empty(), "{rust}");
            assert_eq!(rust, e.to_string());
            let other = e.message(&ts);
            for spelling in ["fails_if", "depends_on", " = ", "[(", "K = "] {
                assert!(!other.contains(spelling), "{other}");
            }
            if !written.iter().any(|(w, _)| {
                matches!(
                    (w, &e),
                    (DeclareError::Missing { .. }, DeclareError::Missing { .. })
                ) || *w == e
            }) {
                assert_eq!(
                    other,
                    format!("{}: {rest}", name.replace("::", ".")),
                    "{e:?}"
                );
            }
        }
    }

    /// Python's messages are Rust's with the declaration's name replaced,
    /// except where they write a key: there, Python's keyword arguments
    /// (`key="…"`, a dict keyed by clause name, `None` for no control).
    #[test]
    fn pythons_messages_write_its_keys_and_syntax() {
        let py = Vocabulary::PYTHON;
        let written: Vec<(DeclareError, &str)> = vec![
            (
                claim_keys(&ClaimKeys::default()).unwrap_err(),
                "nmax.claim: `statement`, `scope`, `version`, `control` and `fails_if` are required: `statement=\"…\"`, or named clauses: `clauses={\"K\": \"…\", …}`; `scope=\"…\"`: where the test's setup differs from real use, or that it doesn't; `version=\">=1.2, <2\"`, `\"any\"` for a subject with no version, or `nmax.exact(\"…\")` for an opaque one; `control=None` or a claim; `fails_if=[wrong worlds]`, each a stand-in or a perturbation",
            ),
            (
                claim_keys(&ClaimKeys {
                    statement: true,
                    scope: true,
                    version: true,
                    control: true,
                    ..ClaimKeys::default()
                })
                .unwrap_err(),
                "nmax.claim: `fails_if` is required (`fails_if=[wrong worlds]`, each a stand-in or a perturbation)",
            ),
            (
                source_keys(&SourceKeys::default()).unwrap_err(),
                "nmax.source: `sources`, `about`, `statement`, `scope` and `version` are required: `sources=[{\"url\": \"…\", \"quote\": \"…\"}]`; `about=\"…\"`; `statement=\"…\"`; `scope=\"…\"`: where the quoted pages may differ from the subject our code uses, or that they don't; `version=\">=1.2, <2\"`, the versions the quoted pages describe; `\"any\"` or `nmax.exact(\"…\")`",
            ),
            (
                DeclareError::NeedsWithStatement,
                "nmax.claim: `needs` names clauses: declare them with `clauses={\"K\": \"…\", …}`",
            ),
            (
                DeclareError::KeyedWithStatement,
                "nmax.claim: `fails_if` keyed by clause needs `clauses`; with `statement`, `fails_if=[wrong worlds]` (stand-ins or perturbations)",
            ),
            (
                DeclareError::FlatWithClauses,
                "nmax.claim: with `clauses`, `fails_if` lists each clause's wrong worlds: `fails_if={\"K\": [wrong worlds], …}` (stand-ins or perturbations)",
            ),
            (
                DeclareError::NoWrongWorld {
                    clause: 0,
                    name: s("A"),
                },
                "nmax.claim: clause `A` has no wrong world: list a stand-in or a perturbation under it in `fails_if={\"A\": [wrong worlds], …}`",
            ),
        ];
        let mut got = vec![
            py.name(Decl::Claim).to_owned(),
            py.name(Decl::Source).to_owned(),
            Key::FailsIf.name(Syntax::Python).to_owned(),
        ];
        got.extend(written.iter().map(|(e, _)| e.message(&py)));
        let mut want = vec!["nmax.claim", "nmax.source", "fails_if"];
        want.extend(written.iter().map(|(_, text)| *text));
        assert_eq!(got, want);
        for e in one_of_each() {
            let rust = e.message(&Vocabulary::RUST);
            let (name, rest) = rust.split_once(": ").expect("a name, then the rule");
            let other = e.message(&py);
            for spelling in [
                "failsIf",
                "dependsOn",
                " = ",
                "`statement: ",
                "`scope: ",
                "`version: ",
                "`control: ",
                "[(",
                "K = ",
                "{ K:",
            ] {
                assert!(!other.contains(spelling), "{other}");
            }
            if !written.iter().any(|(w, _)| {
                matches!(
                    (w, &e),
                    (DeclareError::Missing { .. }, DeclareError::Missing { .. })
                ) || *w == e
            }) {
                assert_eq!(
                    other,
                    format!("{}: {rest}", name.replace("::", ".")),
                    "{e:?}"
                );
            }
        }
    }

    /// Ruby's messages are Rust's with the declaration's name replaced,
    /// except where they write a key: there, Ruby's keyword arguments
    /// (`key: "…"`, a Hash keyed by clause Symbol, `:none` for no control,
    /// `:any` and `Nmax.exact` for versions).
    #[test]
    fn rubys_messages_write_its_keys_and_syntax() {
        let rb = Vocabulary::RUBY;
        let written: Vec<(DeclareError, &str)> = vec![
            (
                claim_keys(&ClaimKeys::default()).unwrap_err(),
                "Nmax.claim: `statement`, `scope`, `version`, `control` and `fails_if` are required: `statement: \"…\"`, or named clauses: `clauses: { K: \"…\", … }`; `scope: \"…\"`: where the test's setup differs from real use, or that it doesn't; `version: \">=1.2, <2\"`, `:any` for a subject with no version, or `Nmax.exact(\"…\")` for an opaque one; `control: :none` or a claim; `fails_if: [wrong worlds]`, each a stand-in or a perturbation",
            ),
            (
                claim_keys(&ClaimKeys {
                    statement: true,
                    scope: true,
                    version: true,
                    control: true,
                    ..ClaimKeys::default()
                })
                .unwrap_err(),
                "Nmax.claim: `fails_if` is required (`fails_if: [wrong worlds]`, each a stand-in or a perturbation)",
            ),
            (
                source_keys(&SourceKeys::default()).unwrap_err(),
                "Nmax.source: `sources`, `about`, `statement`, `scope` and `version` are required: `sources: [{ url: \"…\", quote: \"…\" }]`; `about: \"…\"`; `statement: \"…\"`; `scope: \"…\"`: where the quoted pages may differ from the subject our code uses, or that they don't; `version: \">=1.2, <2\"`, the versions the quoted pages describe; `:any` or `Nmax.exact(\"…\")`",
            ),
            (
                DeclareError::NeedsWithStatement,
                "Nmax.claim: `needs` names clauses: declare them with `clauses: { K: \"…\", … }`",
            ),
            (
                DeclareError::KeyedWithStatement,
                "Nmax.claim: `fails_if` keyed by clause needs `clauses`; with `statement`, `fails_if: [wrong worlds]` (stand-ins or perturbations)",
            ),
            (
                DeclareError::FlatWithClauses,
                "Nmax.claim: with `clauses`, `fails_if` lists each clause's wrong worlds: `fails_if: { K: [wrong worlds], … }` (stand-ins or perturbations)",
            ),
            (
                DeclareError::NoWrongWorld {
                    clause: 0,
                    name: s("A"),
                },
                "Nmax.claim: clause `A` has no wrong world: list a stand-in or a perturbation under it in `fails_if: { A: [wrong worlds], … }`",
            ),
        ];
        let mut got = vec![
            rb.name(Decl::Claim).to_owned(),
            rb.name(Decl::Source).to_owned(),
            Key::FailsIf.name(Syntax::Ruby).to_owned(),
        ];
        got.extend(written.iter().map(|(e, _)| e.message(&rb)));
        let mut want = vec!["Nmax.claim", "Nmax.source", "fails_if"];
        want.extend(written.iter().map(|(_, text)| *text));
        assert_eq!(got, want);
        for e in one_of_each() {
            let rust = e.message(&Vocabulary::RUST);
            let (name, rest) = rust.split_once(": ").expect("a name, then the rule");
            let other = e.message(&rb);
            for spelling in [
                "failsIf",
                "dependsOn",
                " = ",
                "=\"",
                "[(",
                "K = ",
                "{\"K\"",
                "None",
                "\"none\"",
                "`\"any\"`",
                "`exact(",
            ] {
                assert!(!other.contains(spelling), "{other}");
            }
            if !written.iter().any(|(w, _)| {
                matches!(
                    (w, &e),
                    (DeclareError::Missing { .. }, DeclareError::Missing { .. })
                ) || *w == e
            }) {
                assert_eq!(
                    other,
                    format!("{}: {rest}", name.replace("nmax::", "Nmax.")),
                    "{e:?}"
                );
            }
        }
    }

    /// Python's words in the report's and the ratchet's texts: a run that
    /// raised, the value's teardown, pytest's listing and its node IDs.
    #[test]
    fn pythons_vocabulary_names_raised_teardown_and_pytest() {
        use crate::ratchet::{Problem, count};
        use crate::report::{Errored, NoRow};
        let py = &Vocabulary::PYTHON;
        let names = [
            "tests/test_geo.py::stateless::nmax_assumption",
            "tests/test_geo.py::known_address::nmax_fast",
            "tests/test_geo.py::stable::nmax_assumption",
        ];
        let got = vec![
            Errored::Ended("boom").cause(py),
            Errored::UnnamedAsserting.cause(py),
            NoRow::FactoryEnded("boom").cause(py),
            NoRow::Ended {
                earlier: Some("factory failed: e"),
                message: "boom",
            }
            .cause(py),
            Problem::NoTests.message(py),
            format!("{:?}", count(&names, py)),
        ];
        assert_eq!(
            got,
            vec![
                "raised: boom",
                "an unnamed t.asserting in a claim with clauses: name its clause with t.clause",
                "factory raised: boom",
                "factory failed: e; then teardown raised: boom",
                "pytest listed no test at all",
                "Ok(2)",
            ]
        );
    }
}
