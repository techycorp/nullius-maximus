//! How a binding's language writes what the declaration checks name: its
//! declarations, the keys whose spelling differs, an absent value, a map,
//! a list and lists, a declaration's name, the two callables (a key's value
//! and a factory or a body), `version`'s "any" and a source. One constant
//! per language a binding serves; the hints the core's rules share with
//! Rust's macros are `declare`'s, by [`Syntax`].

use crate::declare::Syntax;

pub(super) struct Words {
    /// The declarations the checks name, e.g. `nmax.standIn`.
    pub subject: &'static str,
    pub stand_in: &'static str,
    pub perturbation: &'static str,
    pub assumption: &'static str,
    /// An absent value, e.g. `undefined`.
    pub absent: &'static str,
    /// The refusal of a declaration with no name, where "the name is `name`, not `absent`"
    /// doesn't say it: Python's names are its decorated functions' `__name__`, which a
    /// callable may lack.
    pub no_name: Option<&'static str>,
    /// A map of keys to values, with its article, e.g. `an object`.
    pub map: &'static str,
    /// A list, with its article, and lists, e.g. `a list` and `lists`.
    pub list: &'static str,
    pub lists: &'static str,
    /// What a declaration's name is, with its article, e.g. `a string`.
    pub name: &'static str,
    /// What a text value is, with its article, e.g. `a string`.
    pub text: &'static str,
    /// What a callable given for a key is, with its article, e.g.
    /// `a function` for `real`.
    pub function: &'static str,
    /// What a factory or a body is, with its article, e.g. `a function`.
    pub block: &'static str,
    /// What follows a factory's or a body's name when none was given, e.g.
    /// `is a function, not undefined`.
    pub no_block: &'static str,
    /// `version`'s value for a subject with no version, e.g. `"any"`.
    pub any: &'static str,
    /// What joins a key to its value in a hint, e.g. `: ` in `about: "…"`.
    pub assign: &'static str,
    /// The keys spelt differently per language.
    pub depends_on: &'static str,
    pub version_probe: &'static str,
    /// What makes a subject and a stand-in, e.g. `subject` and `standIn`.
    pub makes_subject: &'static str,
    pub makes_stand_in: &'static str,
    /// `control`'s value for no control, e.g. `"none"`.
    pub no_control: &'static str,
    /// The call naming opaque versions, e.g. `exact`.
    pub exact: &'static str,
    /// A source as written, e.g. `{ url, quote }`.
    pub source: &'static str,
    /// Each declaration's keys, in the order a refusal lists them.
    pub subject_keys: &'static [&'static str],
    pub stand_in_keys: &'static [&'static str],
    pub claim_keys: &'static [&'static str],
    pub source_keys: &'static [&'static str],
}

const TS: Words = Words {
    subject: "nmax.subject",
    stand_in: "nmax.standIn",
    perturbation: "nmax.perturbation",
    assumption: "nmax.assumption",
    absent: "undefined",
    no_name: None,
    map: "an object",
    list: "a list",
    lists: "lists",
    name: "a string",
    text: "a string",
    function: "a function",
    block: "a function",
    no_block: "is a function, not undefined",
    any: "\"any\"",
    assign: ": ",
    depends_on: "dependsOn",
    version_probe: "versionProbe",
    makes_subject: "subject",
    makes_stand_in: "standIn",
    no_control: "\"none\"",
    exact: "exact",
    source: "{ url, quote }",
    subject_keys: &["about", "real", "unreachable", "versionProbe"],
    stand_in_keys: &["dependsOn"],
    claim_keys: &[
        "statement",
        "clauses",
        "scope",
        "version",
        "dependsOn",
        "needs",
        "control",
        "faithful",
        "failsIf",
        "timeout",
    ],
    source_keys: &[
        "about",
        "statement",
        "scope",
        "version",
        "dependsOn",
        "sources",
        "timeout",
    ],
};

/// Python's (the archive's python-wrapper plan, writer's call 7):
/// keyword arguments, snake_case, decorators; no `timeout`.
const PYTHON: Words = Words {
    subject: "nmax.subject",
    stand_in: "nmax.stand_in",
    perturbation: "nmax.perturbation",
    assumption: "nmax.assumption",
    absent: "missing",
    no_name: Some("the decorated function has no `__name__` to name it by"),
    map: "a dict",
    list: "a list",
    lists: "lists",
    name: "a string",
    text: "a string",
    function: "a function",
    block: "a function",
    no_block: "is a function, not missing",
    any: "\"any\"",
    assign: "=",
    depends_on: "depends_on",
    version_probe: "version_probe",
    makes_subject: "nmax.subject",
    makes_stand_in: "@nmax.stand_in",
    no_control: "None",
    exact: "nmax.exact",
    source: "{\"url\": …, \"quote\": …}",
    subject_keys: &["about", "real", "unreachable", "version_probe"],
    stand_in_keys: &["depends_on"],
    claim_keys: &[
        "statement",
        "clauses",
        "scope",
        "version",
        "depends_on",
        "needs",
        "control",
        "faithful",
        "fails_if",
    ],
    source_keys: &[
        "about",
        "statement",
        "scope",
        "version",
        "depends_on",
        "sources",
    ],
};

/// Ruby's (the archive's ruby-wrapper plan, writer's calls 1 and
/// 7, and "As built: RB3"): keyword arguments, snake_case; class names for
/// what a value is (`a String`, `a Hash`); names are Symbols, factories and
/// bodies blocks, which are given or not, `real` and its kin any object
/// that responds to `call`; no `timeout`.
const RUBY: Words = Words {
    subject: "Nmax.subject",
    stand_in: "Nmax.stand_in",
    perturbation: "Nmax.perturbation",
    assumption: "Nmax.assumption",
    absent: "nil",
    no_name: None,
    map: "a Hash",
    list: "an Array",
    lists: "Arrays",
    name: "a Symbol",
    text: "a String",
    function: "a callable",
    block: "a block",
    no_block: "is a block, and none was given",
    any: ":any",
    assign: ": ",
    depends_on: "depends_on",
    version_probe: "version_probe",
    makes_subject: "Nmax.subject",
    makes_stand_in: "Nmax.stand_in",
    no_control: ":none",
    exact: "Nmax.exact",
    source: "{ url: …, quote: … }",
    subject_keys: &["about", "real", "unreachable", "version_probe"],
    stand_in_keys: &["depends_on"],
    claim_keys: &[
        "statement",
        "clauses",
        "scope",
        "version",
        "depends_on",
        "needs",
        "control",
        "faithful",
        "fails_if",
    ],
    source_keys: &[
        "about",
        "statement",
        "scope",
        "version",
        "depends_on",
        "sources",
    ],
};

/// The words of `s`'s binding.
pub(super) fn words(s: Syntax) -> &'static Words {
    match s {
        Syntax::Ts => &TS,
        Syntax::Python => &PYTHON,
        Syntax::Ruby => &RUBY,
        Syntax::Rust => {
            unreachable!("Rust's declarations are checked by its macros, never through a binding")
        }
    }
}
