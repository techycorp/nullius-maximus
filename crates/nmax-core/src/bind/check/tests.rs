//! The declaration checks, worded for TypeScript (texts copied from
//! `bindings/node/ts/tests/integration/refusals.test.ts` and `source-declarations.test.ts`,
//! with each value as `bindings/node/ts/src/shape.ts` classifies it) and for Python.

use super::*;

const TS: &Vocabulary = &Vocabulary::TS;
const PY: &Vocabulary = &Vocabulary::PYTHON;

fn s(x: &str) -> String {
    x.to_owned()
}

fn text(x: &str) -> Text {
    Text::Given { text: s(x) }
}

fn other(found: &str) -> Text {
    Text::Other { found: s(found) }
}

fn r(kind: DeclKind, label: &str) -> Ref {
    Ref {
        kind,
        label: s(label),
    }
}

fn geo() -> Ref {
    r(DeclKind::Subject, "toy:geocoder")
}
fn faithful_geo() -> Ref {
    r(DeclKind::StandIn, "faithful_geo")
}
fn always_zero() -> Ref {
    r(DeclKind::StandIn, "always_zero")
}
fn always_ok() -> Ref {
    r(DeclKind::StandIn, "always_ok")
}
fn answers_ok() -> Ref {
    r(DeclKind::Perturbation, "answers_ok")
}
fn stateless() -> Ref {
    r(DeclKind::Assumption, "stateless")
}
fn known_address() -> Ref {
    r(DeclKind::Claim, "known_address")
}
fn own_geo() -> Ref {
    r(DeclKind::OwnCodeStandIn, "own_geo")
}

fn keys(ks: &[&str]) -> Options {
    Options::Given {
        keys: ks.iter().map(|k| s(k)).collect(),
    }
}

fn refs(rs: Vec<Ref>) -> Refs {
    Refs::Given { refs: rs }
}

fn keyed(entries: Vec<(&str, Vec<Ref>)>) -> FailsIfValue {
    FailsIfValue::Keyed {
        entries: entries
            .into_iter()
            .map(|(k, refs)| FailsIfEntry { clause: s(k), refs })
            .collect(),
    }
}

fn clause_texts(cs: Vec<(&str, Text)>) -> ClausesValue {
    ClausesValue::Given {
        clauses: cs
            .into_iter()
            .map(|(name, text)| ClauseText {
                name: s(name),
                text,
            })
            .collect(),
    }
}

fn needs(entries: &[(&str, &[&str])]) -> NeedsValue {
    NeedsValue::Given {
        entries: entries
            .iter()
            .map(|(k, ns)| NeedsEntry {
                clause: s(k),
                needs: ns.iter().map(|n| s(n)).collect(),
            })
            .collect(),
    }
}

const STATEMENT_KEYS: [&str; 6] = [
    "statement",
    "scope",
    "version",
    "control",
    "faithful",
    "failsIf",
];

/// TS's `statementClaim()`: one implicit clause, every key valid.
fn statement_claim() -> ClaimDeclaration {
    ClaimDeclaration {
        subject: geo(),
        name: text("known_address"),
        options: keys(&STATEMENT_KEYS),
        statement: text("a known address returns OK"),
        clauses: ClausesValue::Absent,
        needs: NeedsValue::Absent,
        scope: text("a toy subject in this test process"),
        version: VersionValue::Any,
        depends_on: Refs::Absent,
        control: ControlValue::None,
        faithful: refs(vec![faithful_geo()]),
        fails_if: FailsIfValue::Flat {
            refs: vec![always_zero()],
        },
        timeout: Millis::Absent,
        body: Callable::Function,
    }
}

/// TS's `clausesClaim()`: clauses A and B, every key valid.
fn clauses_claim() -> ClaimDeclaration {
    ClaimDeclaration {
        name: text("both"),
        options: keys(&["clauses", "scope", "version", "control", "failsIf"]),
        statement: Text::Absent,
        clauses: clause_texts(vec![
            ("A", text("a known address returns OK")),
            ("B", text("an impossible one returns ZERO_RESULTS")),
        ]),
        faithful: Refs::Absent,
        fails_if: keyed(vec![("A", vec![always_zero()]), ("B", vec![always_ok()])]),
        ..statement_claim()
    }
}

/// `d` with `key` added to its options' keys.
fn with_key(mut d: ClaimDeclaration, key: &str) -> ClaimDeclaration {
    if let Options::Given { keys } = &mut d.options
        && !keys.iter().any(|k| k == key)
    {
        keys.push(s(key));
    }
    d
}

/// `d` with `key` removed from its options' keys.
fn without_key(mut d: ClaimDeclaration, key: &str) -> ClaimDeclaration {
    if let Options::Given { keys } = &mut d.options {
        keys.retain(|k| k != key);
    }
    d
}

const SCOPE_HINT: &str =
    "`scope: \"…\"`: where the test's setup differs from real use, or that it doesn't";
const VERSION_HINT: &str = "`version: \">=1.2, <2\"`, `\"any\"` for a subject with no version, or `exact(\"…\")` for an opaque one";

fn claim_cases() -> Vec<(&'static str, ClaimDeclaration, String)> {
    let st = statement_claim;
    let cl = clauses_claim;
    vec![
        (
            "an empty statement",
            ClaimDeclaration {
                statement: text(" "),
                ..st()
            },
            s("nmax.claim: `statement` is empty"),
        ),
        (
            "an empty scope",
            ClaimDeclaration {
                scope: text(""),
                ..st()
            },
            s(
                "nmax.claim: `scope` is empty: say where the test's setup differs from real use, or that it doesn't",
            ),
        ),
        (
            "statement and clauses both",
            with_key(
                ClaimDeclaration {
                    statement: text("s"),
                    ..cl()
                },
                "statement",
            ),
            s(
                "nmax.claim: `statement` and `clauses` are exclusive: one implicit clause, or named clauses",
            ),
        ),
        (
            "neither statement nor clauses",
            without_key(
                ClaimDeclaration {
                    name: text("c"),
                    statement: Text::Absent,
                    ..st()
                },
                "statement",
            ),
            s(
                "nmax.claim: `statement` is required (`statement: \"…\"`, or named clauses: `clauses: { K: \"…\", … }`)",
            ),
        ),
        (
            "scope omitted",
            without_key(
                ClaimDeclaration {
                    scope: Text::Absent,
                    ..st()
                },
                "scope",
            ),
            format!("nmax.claim: `scope` is required ({SCOPE_HINT})"),
        ),
        (
            "version omitted",
            without_key(
                ClaimDeclaration {
                    version: VersionValue::Absent,
                    ..st()
                },
                "version",
            ),
            format!("nmax.claim: `version` is required ({VERSION_HINT})"),
        ),
        (
            "scope and version omitted",
            without_key(
                without_key(
                    ClaimDeclaration {
                        scope: Text::Absent,
                        version: VersionValue::Absent,
                        ..st()
                    },
                    "scope",
                ),
                "version",
            ),
            format!("nmax.claim: `scope` and `version` are required: {SCOPE_HINT}; {VERSION_HINT}"),
        ),
        (
            "control omitted",
            without_key(
                ClaimDeclaration {
                    control: ControlValue::Absent,
                    ..st()
                },
                "control",
            ),
            s("nmax.claim: `control` is required (`control: \"none\"` or a claim)"),
        ),
        (
            "failsIf omitted",
            without_key(
                ClaimDeclaration {
                    fails_if: FailsIfValue::Absent,
                    ..st()
                },
                "failsIf",
            ),
            s(
                "nmax.claim: `failsIf` is required (`failsIf: [wrong worlds]`, each a stand-in or a perturbation)",
            ),
        ),
        (
            "needs with statement",
            with_key(
                ClaimDeclaration {
                    needs: needs(&[("A", &[])]),
                    ..st()
                },
                "needs",
            ),
            s("nmax.claim: `needs` names clauses: declare them with `clauses: { K: \"…\", … }`"),
        ),
        (
            "a keyed failsIf with statement",
            ClaimDeclaration {
                fails_if: keyed(vec![("A", vec![always_zero()])]),
                ..st()
            },
            s(
                "nmax.claim: `failsIf` keyed by clause needs `clauses`; with `statement`, `failsIf: [wrong worlds]` (stand-ins or perturbations)",
            ),
        ),
        (
            "a flat failsIf with clauses",
            ClaimDeclaration {
                fails_if: FailsIfValue::Flat {
                    refs: vec![always_zero()],
                },
                ..cl()
            },
            s(
                "nmax.claim: with `clauses`, `failsIf` lists each clause's wrong worlds: `failsIf: { K: [wrong worlds], … }` (stand-ins or perturbations)",
            ),
        ),
        (
            "empty clauses",
            ClaimDeclaration {
                clauses: clause_texts(vec![]),
                fails_if: keyed(vec![]),
                ..cl()
            },
            s("nmax.claim: `clauses` is empty"),
        ),
        (
            "a reserved clause name",
            ClaimDeclaration {
                clauses: clause_texts(vec![("CLAIM", text("c"))]),
                fails_if: keyed(vec![("CLAIM", vec![always_zero()])]),
                ..cl()
            },
            s("nmax.claim: `CLAIM` is reserved; name the clause otherwise"),
        ),
        (
            "a lowercase clause name",
            ClaimDeclaration {
                clauses: clause_texts(vec![("known", text("k"))]),
                fails_if: keyed(vec![("known", vec![always_zero()])]),
                ..cl()
            },
            s("nmax.claim: clause name `known` isn't an uppercase identifier (e.g. `RETURNS_OK`)"),
        ),
        (
            "an empty clause text",
            ClaimDeclaration {
                clauses: clause_texts(vec![("A", text("a")), ("B", text(""))]),
                ..cl()
            },
            s("nmax.claim: clause `B`'s text is empty"),
        ),
        (
            "a failsIf key not declared",
            ClaimDeclaration {
                fails_if: keyed(vec![
                    ("A", vec![always_zero()]),
                    ("B", vec![always_ok()]),
                    ("X", vec![answers_ok()]),
                ]),
                ..cl()
            },
            s("nmax.claim: no clause `X` in `clauses`"),
        ),
        (
            "a wrong world under two clauses",
            ClaimDeclaration {
                fails_if: keyed(vec![
                    ("A", vec![always_zero()]),
                    ("B", vec![always_ok(), always_zero()]),
                ]),
                ..cl()
            },
            s(
                "nmax.claim: `always_zero` is listed under clauses A and B: a wrong world serves one clause",
            ),
        ),
        (
            "a needs key not declared",
            with_key(
                ClaimDeclaration {
                    needs: needs(&[("X", &["A"])]),
                    ..cl()
                },
                "needs",
            ),
            s("nmax.claim: no clause `X` in `clauses`"),
        ),
        (
            "a needed clause not declared",
            with_key(
                ClaimDeclaration {
                    needs: needs(&[("B", &["X"])]),
                    ..cl()
                },
                "needs",
            ),
            s("nmax.claim: no clause `X` in `clauses`"),
        ),
        (
            "a self-need",
            with_key(
                ClaimDeclaration {
                    needs: needs(&[("A", &["A"])]),
                    ..cl()
                },
                "needs",
            ),
            s("nmax.claim: clause A needs itself: `needs` is acyclic"),
        ),
        (
            "a cycle",
            with_key(
                ClaimDeclaration {
                    needs: needs(&[("A", &["B"]), ("B", &["A"])]),
                    ..cl()
                },
                "needs",
            ),
            s(
                "nmax.claim: clause A needs B, which needs A (directly or through other clauses): `needs` is acyclic",
            ),
        ),
        (
            "a clause with no wrong world",
            ClaimDeclaration {
                fails_if: keyed(vec![("A", vec![always_zero()]), ("B", vec![])]),
                ..cl()
            },
            s(
                "nmax.claim: clause `B` has no wrong world: list a stand-in or a perturbation under it in `failsIf: { B: [wrong worlds], … }`",
            ),
        ),
        (
            "a clause missing from a keyed failsIf",
            ClaimDeclaration {
                fails_if: keyed(vec![("A", vec![always_zero()])]),
                ..cl()
            },
            s(
                "nmax.claim: clause `B` has no wrong world: list a stand-in or a perturbation under it in `failsIf: { B: [wrong worlds], … }`",
            ),
        ),
        (
            "a version neither a range, any, nor exact",
            ClaimDeclaration {
                version: VersionValue::Other {
                    found: s("a number"),
                },
                ..st()
            },
            s(
                "nmax.claim: `version` is a range (`\">=1.2, <2\"`), `\"any\"`, or `exact(\"…\", …)`, not a number",
            ),
        ),
        (
            "exact with a value that isn't a string",
            ClaimDeclaration {
                version: VersionValue::Other {
                    found: s("exact(…) with a number"),
                },
                ..st()
            },
            s(
                "nmax.claim: `version` is a range (`\">=1.2, <2\"`), `\"any\"`, or `exact(\"…\", …)`, not exact(…) with a number",
            ),
        ),
        (
            "control a stand-in",
            ClaimDeclaration {
                control: ControlValue::Given {
                    control: always_zero(),
                },
                ..st()
            },
            s("nmax.claim: `control` is \"none\" or a claim, not the stand-in `always_zero`"),
        ),
        (
            "control a perturbation",
            ClaimDeclaration {
                control: ControlValue::Given {
                    control: answers_ok(),
                },
                ..st()
            },
            s("nmax.claim: `control` is \"none\" or a claim, not the perturbation `answers_ok`"),
        ),
        (
            "control an assumption",
            ClaimDeclaration {
                control: ControlValue::Given {
                    control: stateless(),
                },
                ..st()
            },
            s("nmax.claim: `control` is \"none\" or a claim, not the assumption `stateless`"),
        ),
        (
            "control misspelt",
            ClaimDeclaration {
                control: ControlValue::Given {
                    control: r(DeclKind::Other, "the string \"nnoe\""),
                },
                ..st()
            },
            s("nmax.claim: `control` is \"none\" or a claim, not the string \"nnoe\""),
        ),
        (
            "faithful a claim",
            ClaimDeclaration {
                faithful: refs(vec![known_address()]),
                ..st()
            },
            s(
                "nmax.claim: `faithful` lists stand-ins (made by `standIn`), not the claim `known_address`",
            ),
        ),
        (
            "faithful a perturbation",
            ClaimDeclaration {
                faithful: refs(vec![answers_ok()]),
                ..st()
            },
            s(
                "nmax.claim: `faithful` lists stand-ins (made by `standIn`), not the perturbation `answers_ok`",
            ),
        ),
        (
            "failsIf a claim",
            ClaimDeclaration {
                fails_if: FailsIfValue::Flat {
                    refs: vec![known_address()],
                },
                ..st()
            },
            s(
                "nmax.claim: `failsIf` lists wrong worlds, each a stand-in or a perturbation, not the claim `known_address`",
            ),
        ),
        (
            "failsIf an assumption",
            ClaimDeclaration {
                fails_if: keyed(vec![("A", vec![always_zero()]), ("B", vec![stateless()])]),
                ..cl()
            },
            s(
                "nmax.claim: `failsIf` lists wrong worlds, each a stand-in or a perturbation, not the assumption `stateless`",
            ),
        ),
        (
            "dependsOn a claim",
            with_key(
                ClaimDeclaration {
                    depends_on: refs(vec![known_address()]),
                    ..st()
                },
                "dependsOn",
            ),
            s("nmax.claim: `dependsOn` lists assumptions, not the claim `known_address`"),
        ),
        (
            "dependsOn a stand-in",
            with_key(
                ClaimDeclaration {
                    depends_on: refs(vec![always_ok()]),
                    ..st()
                },
                "dependsOn",
            ),
            s("nmax.claim: `dependsOn` lists assumptions, not the stand-in `always_ok`"),
        ),
        (
            "dependsOn a perturbation",
            with_key(
                ClaimDeclaration {
                    depends_on: refs(vec![answers_ok()]),
                    ..st()
                },
                "dependsOn",
            ),
            s("nmax.claim: `dependsOn` lists assumptions, not the perturbation `answers_ok`"),
        ),
        (
            "an unknown key",
            with_key(st(), "fails_if"),
            s(
                "nmax.claim: unknown key `fails_if`; expected statement, clauses, scope, version, dependsOn, needs, control, faithful, failsIf or timeout",
            ),
        ),
        (
            "a timeout that isn't a number",
            with_key(
                ClaimDeclaration {
                    timeout: Millis::Other {
                        found: s("the string \"30s\""),
                    },
                    ..st()
                },
                "timeout",
            ),
            s("nmax.claim: `timeout` is a positive number of milliseconds, not the string \"30s\""),
        ),
        (
            "a timeout of zero",
            with_key(
                ClaimDeclaration {
                    timeout: Millis::Given {
                        ms: 0.0,
                        text: s("0"),
                    },
                    ..st()
                },
                "timeout",
            ),
            s("nmax.claim: `timeout` is a positive number of milliseconds, not 0"),
        ),
        (
            "a negative timeout",
            with_key(
                ClaimDeclaration {
                    timeout: Millis::Given {
                        ms: -1.0,
                        text: s("-1"),
                    },
                    ..st()
                },
                "timeout",
            ),
            s("nmax.claim: `timeout` is a positive number of milliseconds, not -1"),
        ),
        (
            "a timeout that isn't finite",
            with_key(
                ClaimDeclaration {
                    timeout: Millis::Given {
                        ms: f64::INFINITY,
                        text: s("Infinity"),
                    },
                    ..st()
                },
                "timeout",
            ),
            s("nmax.claim: `timeout` is a positive number of milliseconds, not Infinity"),
        ),
        (
            "a timeout that is NaN",
            with_key(
                ClaimDeclaration {
                    timeout: Millis::Given {
                        ms: f64::NAN,
                        text: s("NaN"),
                    },
                    ..st()
                },
                "timeout",
            ),
            s("nmax.claim: `timeout` is a positive number of milliseconds, not NaN"),
        ),
        (
            "a subject that isn't one",
            ClaimDeclaration {
                subject: always_zero(),
                name: text("c"),
                ..st()
            },
            s(
                "nmax.claim: the first argument is a subject (made by `subject`), not the stand-in `always_zero`",
            ),
        ),
        (
            "an empty name",
            ClaimDeclaration {
                name: text(""),
                ..st()
            },
            s("nmax.claim: the name is empty"),
        ),
        (
            "a name that isn't a string",
            ClaimDeclaration {
                name: other("a number"),
                ..st()
            },
            s("nmax.claim: the name is a string, not a number"),
        ),
        (
            "a name that is absent",
            ClaimDeclaration {
                name: Text::Absent,
                ..st()
            },
            s("nmax.claim: the name is a string, not undefined"),
        ),
        (
            "options that aren't an object",
            ClaimDeclaration {
                options: Options::Other {
                    found: s("the string \"none\""),
                },
                ..st()
            },
            s("nmax.claim: the options are an object, not the string \"none\""),
        ),
        (
            "a statement that isn't a string",
            ClaimDeclaration {
                statement: other("a number"),
                ..st()
            },
            s("nmax.claim: `statement` is a string, not a number"),
        ),
        (
            "a clause text that isn't a string",
            ClaimDeclaration {
                clauses: clause_texts(vec![("A", text("a")), ("B", other("null"))]),
                ..cl()
            },
            s("nmax.claim: clause `B`'s text is a string, not null"),
        ),
        (
            "needs of another shape",
            with_key(
                ClaimDeclaration {
                    needs: NeedsValue::Other {
                        found: s("an object whose `B` is the string \"A\""),
                    },
                    ..cl()
                },
                "needs",
            ),
            s(
                "nmax.claim: `needs` is an object of clause names to lists of clause names, not an object whose `B` is the string \"A\"",
            ),
        ),
        (
            "failsIf of another shape",
            ClaimDeclaration {
                fails_if: FailsIfValue::Other {
                    found: s("an object whose `A` is an object"),
                },
                ..cl()
            },
            s(
                "nmax.claim: `failsIf` is a list of wrong worlds or an object of clause names to lists of them, not an object whose `A` is an object",
            ),
        ),
        (
            "faithful that isn't a list",
            ClaimDeclaration {
                faithful: Refs::Other {
                    found: s("an object"),
                },
                ..st()
            },
            s("nmax.claim: `faithful` is a list, not an object"),
        ),
        (
            "a body that isn't a function",
            ClaimDeclaration {
                name: text("c"),
                body: Callable::Absent,
                ..st()
            },
            s("nmax.claim: the body is a function, not undefined"),
        ),
    ]
}

/// Each case's name and its refusals.
type Named = Vec<(&'static str, Vec<String>)>;

/// Each case's refusals beside its name, for one comparison of them all.
fn refused<D>(
    cases: &[(&'static str, D, String)],
    check: impl Fn(&D) -> Vec<String>,
) -> (Named, Named) {
    let got = cases.iter().map(|(n, d, _)| (*n, check(d))).collect();
    let want = cases
        .iter()
        .map(|(n, _, m)| (*n, vec![m.clone()]))
        .collect();
    (got, want)
}

#[test]
fn valid_claims_are_accepted() {
    let none: Vec<String> = vec![];
    let accepted = [
        statement_claim(),
        with_key(
            ClaimDeclaration {
                needs: needs(&[("B", &["A"])]),
                ..clauses_claim()
            },
            "needs",
        ),
        with_key(
            ClaimDeclaration {
                version: VersionValue::Range {
                    text: s(">=1.2, <2"),
                },
                depends_on: refs(vec![stateless()]),
                ..statement_claim()
            },
            "dependsOn",
        ),
        ClaimDeclaration {
            version: VersionValue::Exact {
                values: vec![s("sha256:0a1b2c3d")],
            },
            fails_if: FailsIfValue::Flat {
                refs: vec![answers_ok()],
            },
            ..statement_claim()
        },
        ClaimDeclaration {
            control: ControlValue::Given {
                control: known_address(),
            },
            ..statement_claim()
        },
        with_key(
            ClaimDeclaration {
                timeout: Millis::Given {
                    ms: 0.5,
                    text: s("0.5"),
                },
                ..statement_claim()
            },
            "timeout",
        ),
    ];
    for d in &accepted {
        assert_eq!(check_claim(d, TS), none, "{d:?}");
    }
}

#[test]
fn a_claim_is_refused_with_typescripts_words() {
    let (got, want) = refused(&claim_cases(), |d| check_claim(d, TS));
    assert_eq!(got, want);
}

/// The version grammar's messages, one per refusal.
#[test]
fn a_claims_version_is_refused_through_the_core_grammar() {
    let range = |t: &str| VersionValue::Range { text: s(t) };
    let exact = |vs: &[&str]| VersionValue::Exact {
        values: vs.iter().map(|v| s(v)).collect(),
    };
    let cases: Vec<(&'static str, VersionValue, &str)> = vec![
        ("empty", range(""), "the range is empty"),
        ("blank", range(">=1,"), "comparison 2 is blank"),
        (
            "space",
            range(">=1 ,<2"),
            "`>=1 `: a space where none is allowed",
        ),
        ("no operator", range("1.2"), "`1.2` has no operator"),
        ("tilde", range("~1.2"), "`~` isn't supported"),
        ("star", range("=1.*"), "`*` isn't supported"),
        ("or", range(">=1 || <0.5"), "`||` isn't supported"),
        ("bang", range("!=1"), "`!=1` doesn't start with an operator"),
        (
            "no version",
            range(">="),
            "`>=` has no version after its operator",
        ),
        ("empty part", range("=1..2"), "`1..2` has an empty part"),
        ("dot", range("=1.2."), "`1.2.` ends with `.`"),
        (
            "prefix",
            range("=V1.2"),
            "`V1.2`: the only prefix a version may have is one lowercase `v`",
        ),
        (
            "pre-release",
            range("=1.2.0-rc1"),
            "`1.2.0-rc1`: pre-releases and build suffixes aren't supported",
        ),
        (
            "x",
            range("=1.2.x"),
            "`1.2.x`: each part of a version is digits only",
        ),
        (
            "unmeetable",
            range(">=2, <1"),
            "no version meets every comparison of `>=2, <1`",
        ),
        ("exact none", exact(&[]), "`exact()` lists no value"),
        (
            "exact empty",
            exact(&["sha256:0a1b2c3d", ""]),
            "`exact` has an empty value",
        ),
        (
            "exact version",
            exact(&["sha256:0a1b2c3d", "1.2.0"]),
            "`1.2.0` is a version: write `=1.2.0`",
        ),
    ];
    let cases: Vec<(&'static str, ClaimDeclaration, String)> = cases
        .into_iter()
        .map(|(n, version, m)| {
            (
                n,
                ClaimDeclaration {
                    version,
                    ..statement_claim()
                },
                format!("nmax.claim: `version`: {m}"),
            )
        })
        .collect();
    // As `refusals.test.ts`, each refusal holds the grammar's text, which
    // goes on with its advice.
    let got: Vec<(&str, usize, bool)> = cases
        .iter()
        .map(|(n, d, m)| {
            let out = check_claim(d, TS);
            (*n, out.len(), out.iter().all(|o| o.starts_with(m.as_str())))
        })
        .collect();
    let want: Vec<(&str, usize, bool)> = cases.iter().map(|(n, _, _)| (*n, 1, true)).collect();
    assert_eq!(got, want);
}

#[test]
fn a_form_that_cannot_be_read_is_refused_not_accepted() {
    let mut out = Refusals::new(TS);
    out.form_rules(None);
    assert_eq!(out.out, vec![format!("nmax.claim: {UNREAD_FORM}")]);
}

fn subject_decl() -> SubjectDeclaration {
    SubjectDeclaration {
        options: keys(&["about", "real", "unreachable"]),
        about: text("a"),
        real: Callable::Function,
        unreachable: Callable::Function,
        version_probe: Callable::Absent,
    }
}

fn stand_in_decl() -> StandInDeclaration {
    StandInDeclaration {
        subject: geo(),
        name: text("f"),
        factory: Callable::Function,
        options: Options::Absent,
        depends_on: Refs::Absent,
    }
}

fn perturbation_decl() -> PerturbationDeclaration {
    PerturbationDeclaration {
        subject: geo(),
        name: text("p"),
        factory: Callable::Function,
        options: Options::Absent,
    }
}

fn assumption_decl() -> AssumptionDeclaration {
    AssumptionDeclaration {
        name: text("a"),
        options: keys(&["about", "statement", "context"]),
        about: text("x"),
        statement: text("s"),
        context: text("c"),
    }
}

#[test]
fn stand_ins_perturbations_subjects_and_assumptions_are_refused_with_typescripts_words() {
    let none: Vec<String> = vec![];
    assert_eq!(check_subject(&subject_decl(), TS), none);
    assert_eq!(
        check_subject(
            &SubjectDeclaration {
                options: keys(&["about", "real", "unreachable", "versionProbe"]),
                version_probe: Callable::Function,
                ..subject_decl()
            },
            TS
        ),
        none
    );
    assert_eq!(check_stand_in(&stand_in_decl(), TS), none);
    assert_eq!(
        check_stand_in(
            &StandInDeclaration {
                options: keys(&["dependsOn"]),
                depends_on: refs(vec![stateless()]),
                ..stand_in_decl()
            },
            TS
        ),
        none
    );
    assert_eq!(check_perturbation(&perturbation_decl(), TS), none);
    assert_eq!(check_assumption(&assumption_decl(), TS), none);

    let got = vec![
        check_stand_in(
            &StandInDeclaration {
                options: keys(&["depends_on"]),
                ..stand_in_decl()
            },
            TS,
        ),
        check_stand_in(
            &StandInDeclaration {
                factory: Callable::Other {
                    found: s("an object"),
                },
                ..stand_in_decl()
            },
            TS,
        ),
        check_stand_in(
            &StandInDeclaration {
                options: keys(&["dependsOn"]),
                depends_on: refs(vec![known_address()]),
                ..stand_in_decl()
            },
            TS,
        ),
        check_stand_in(
            &StandInDeclaration {
                subject: stateless(),
                ..stand_in_decl()
            },
            TS,
        ),
        check_stand_in(
            &StandInDeclaration {
                name: text(" "),
                ..stand_in_decl()
            },
            TS,
        ),
        check_perturbation(
            &PerturbationDeclaration {
                options: keys(&["dependsOn"]),
                ..perturbation_decl()
            },
            TS,
        ),
        check_perturbation(
            &PerturbationDeclaration {
                options: keys(&["scope"]),
                ..perturbation_decl()
            },
            TS,
        ),
        check_perturbation(
            &PerturbationDeclaration {
                factory: Callable::Other {
                    found: s("the string \"x\""),
                },
                ..perturbation_decl()
            },
            TS,
        ),
        check_subject(
            &SubjectDeclaration {
                options: keys(&["real", "unreachable"]),
                about: Text::Absent,
                ..subject_decl()
            },
            TS,
        ),
        check_subject(
            &SubjectDeclaration {
                real: Callable::Other {
                    found: s("an object"),
                },
                ..subject_decl()
            },
            TS,
        ),
        check_subject(
            &SubjectDeclaration {
                options: keys(&["about", "real", "unreachable", "blockOn"]),
                ..subject_decl()
            },
            TS,
        ),
        check_subject(
            &SubjectDeclaration {
                options: keys(&["about", "real", "unreachable", "versionProbe"]),
                version_probe: Callable::Other {
                    found: s("the string \"x\""),
                },
                ..subject_decl()
            },
            TS,
        ),
        check_assumption(
            &AssumptionDeclaration {
                about: text(""),
                ..assumption_decl()
            },
            TS,
        ),
        check_assumption(
            &AssumptionDeclaration {
                statement: text("\n"),
                ..assumption_decl()
            },
            TS,
        ),
        check_assumption(
            &AssumptionDeclaration {
                context: text(" "),
                ..assumption_decl()
            },
            TS,
        ),
        check_assumption(
            &AssumptionDeclaration {
                options: keys(&["about", "statement"]),
                context: Text::Absent,
                ..assumption_decl()
            },
            TS,
        ),
        check_assumption(
            &AssumptionDeclaration {
                options: keys(&["about", "statement", "context", "scope"]),
                ..assumption_decl()
            },
            TS,
        ),
        check_assumption(
            &AssumptionDeclaration {
                statement: other("an array"),
                ..assumption_decl()
            },
            TS,
        ),
    ];
    let want: Vec<Vec<String>> = [
        "nmax.standIn: unknown key `depends_on`; expected dependsOn",
        "nmax.standIn: the factory is a function, not an object",
        "nmax.standIn: `dependsOn` lists assumptions, not the claim `known_address`",
        "nmax.standIn: the first argument is a subject (made by `subject`), not the assumption `stateless`",
        "nmax.standIn: the name is empty",
        "nmax.perturbation: a perturbation has no `dependsOn`: it is the real subject set up differently; the claims listing it can declare their own",
        "nmax.perturbation: a perturbation takes no options",
        "nmax.perturbation: the factory is a function, not the string \"x\"",
        "nmax.subject: `about` is required",
        "nmax.subject: `real` is a function, not an object",
        "nmax.subject: unknown key `blockOn`; expected about, real, unreachable or versionProbe",
        "nmax.subject: `versionProbe` is a function, not the string \"x\"",
        "nmax.assumption: an assumption's `about` is empty",
        "nmax.assumption: an assumption's `statement` is empty",
        "nmax.assumption: an assumption's `context` is empty: say how the belief was formed (where it was seen, the date and version)",
        "nmax.assumption: `context` is required (`context: \"…\"`)",
        "nmax.assumption: unknown key `scope`; expected about, statement or context",
        "nmax.assumption: `statement` is a string, not an array",
    ]
    .iter()
    .map(|m| vec![s(m)])
    .collect();
    assert_eq!(got, want);
}

const SHA: &str = "d64421a1fcd56d17b6a6347935246fbd22052b74";

fn blob() -> String {
    format!("https://github.com/tokio-rs/tokio/blob/{SHA}/tokio/src/sync/oneshot.rs")
}

fn source_value(url: &str, quote: &str) -> SourceValue {
    SourceValue::Given {
        keys: vec![s("url"), s("quote")],
        url: text(url),
        quote: text(quote),
    }
}

fn valid_source() -> SourceValue {
    source_value(&blob(), "pub fn send(mut self, t: T) -> Result<(), T> {")
}

const SOURCE_KEYS: [&str; 5] = ["about", "statement", "scope", "version", "sources"];

/// TS's `sourceClaim()`: every key valid.
fn source_claim() -> SourceDeclaration {
    SourceDeclaration {
        name: text("oneshot"),
        options: keys(&SOURCE_KEYS),
        about: text("github:tokio-rs/tokio"),
        statement: text("a oneshot Sender sends at most once"),
        scope: text("tokio's source at one commit"),
        version: VersionValue::Exact {
            values: vec![s(SHA)],
        },
        depends_on: Refs::Absent,
        sources: SourcesValue::Given {
            sources: vec![valid_source()],
        },
        timeout: Millis::Absent,
    }
}

fn sources(ss: Vec<SourceValue>) -> SourcesValue {
    SourcesValue::Given { sources: ss }
}

/// TS's `source("s", without(…))`: the keys left out absent.
fn source_without(left_out: &[&str]) -> SourceDeclaration {
    let mut d = SourceDeclaration {
        name: text("s"),
        ..source_claim()
    };
    for k in left_out {
        match *k {
            "about" => d.about = Text::Absent,
            "statement" => d.statement = Text::Absent,
            "scope" => d.scope = Text::Absent,
            "version" => d.version = VersionValue::Absent,
            "sources" => d.sources = SourcesValue::Absent,
            _ => unreachable!("{k}"),
        }
    }
    d.options = keys(
        &SOURCE_KEYS
            .iter()
            .copied()
            .filter(|k| !left_out.contains(k))
            .collect::<Vec<_>>(),
    );
    d
}

fn with_source_key(mut d: SourceDeclaration, key: &str) -> SourceDeclaration {
    if let Options::Given { keys } = &mut d.options {
        keys.push(s(key));
    }
    d
}

#[test]
fn a_source_claim_is_refused_with_typescripts_words() {
    let none: Vec<String> = vec![];
    assert_eq!(check_source(&source_claim(), TS), none);
    assert_eq!(
        check_source(
            &with_source_key(
                with_source_key(
                    SourceDeclaration {
                        version: VersionValue::Any,
                        depends_on: refs(vec![stateless()]),
                        timeout: Millis::Given {
                            ms: 30_000.0,
                            text: s("30000"),
                        },
                        ..source_claim()
                    },
                    "dependsOn"
                ),
                "timeout"
            ),
            TS
        ),
        none
    );
    let scope_hint = "`scope: \"…\"`: where the quoted pages may differ from the subject our code uses, or that they don't";
    let version_hint = "`version: \">=1.2, <2\"`, the versions the quoted pages describe; `\"any\"` or `exact(\"…\")`";
    let sc = source_claim;
    let cases: Vec<(&'static str, SourceDeclaration, String)> = vec![
        (
            "a branch URL",
            SourceDeclaration {
                sources: sources(vec![source_value(
                    "https://github.com/o/r/blob/main/x.rs",
                    "q",
                )]),
                ..sc()
            },
            s("nmax.source: source 1: a code URL must be pinned to a full 40-hex commit SHA"),
        ),
        (
            "clauses",
            with_source_key(sc(), "clauses"),
            s(
                "nmax.source: a source claim has one clause, its `statement`; `clauses` is for tested claims",
            ),
        ),
        (
            "a repeated pair",
            SourceDeclaration {
                sources: sources(vec![valid_source(), valid_source()]),
                ..sc()
            },
            s("nmax.source: source 2 repeats source 1 (same page, same quote)"),
        ),
        (
            "an empty quote",
            SourceDeclaration {
                sources: sources(vec![valid_source(), source_value(&blob(), " \u{200b} ")]),
                ..sc()
            },
            s("nmax.source: source 2: the quote is empty after normalization"),
        ),
        (
            "an empty statement",
            SourceDeclaration {
                statement: text(" "),
                ..sc()
            },
            s("nmax.source: `statement` is empty"),
        ),
        (
            "an http URL",
            SourceDeclaration {
                sources: sources(vec![source_value("http://docs.rs/tokio", "q")]),
                ..sc()
            },
            s("nmax.source: source 1: a source URL must be https"),
        ),
        (
            "about, scope and version left out",
            source_without(&["about", "scope", "version"]),
            format!(
                "nmax.source: `about`, `scope` and `version` are required: `about: \"…\"`; {scope_hint}; {version_hint}"
            ),
        ),
        (
            "no sources",
            SourceDeclaration {
                sources: sources(vec![]),
                ..sc()
            },
            s("nmax.source: a source claim needs at least one source"),
        ),
        (
            "sources left out",
            source_without(&["sources"]),
            s("nmax.source: `sources` is required (`sources: [{ url: \"…\", quote: \"…\" }]`)"),
        ),
        (
            "a source without quote",
            SourceDeclaration {
                sources: sources(vec![SourceValue::Given {
                    keys: vec![s("url")],
                    url: text(&blob()),
                    quote: Text::Absent,
                }]),
                ..sc()
            },
            s("nmax.source: source 1: a source needs `quote`"),
        ),
        (
            "an unknown key in a source",
            SourceDeclaration {
                sources: sources(vec![SourceValue::Given {
                    keys: vec![s("url"), s("quote"), s("lines")],
                    url: text(&blob()),
                    quote: text("pub fn send(mut self, t: T) -> Result<(), T> {"),
                }]),
                ..sc()
            },
            s("nmax.source: source 1: unknown key `lines`; expected url and quote"),
        ),
        (
            "an empty scope",
            SourceDeclaration {
                scope: text(""),
                ..sc()
            },
            s(
                "nmax.source: `scope` is empty: say where the quoted pages may differ from the subject our code uses, or that they don't",
            ),
        ),
        (
            "an unknown key",
            with_source_key(sc(), "url"),
            s(
                "nmax.source: unknown key `url`; expected about, statement, scope, version, dependsOn, sources or timeout",
            ),
        ),
        (
            "a version no version meets",
            SourceDeclaration {
                version: VersionValue::Range { text: s(">=2, <1") },
                ..sc()
            },
            s("nmax.source: `version`: no version meets every comparison of `>=2, <1`"),
        ),
        (
            "sources that aren't a list",
            SourceDeclaration {
                sources: SourcesValue::Other {
                    found: s("an object"),
                },
                ..sc()
            },
            s("nmax.source: `sources` is a list of { url, quote }, not an object"),
        ),
        (
            "a source that isn't an object",
            SourceDeclaration {
                sources: sources(vec![SourceValue::Other {
                    found: format!("the string \"{}\"", blob()),
                }]),
                ..sc()
            },
            format!(
                "nmax.source: source 1 is an object {{ url, quote }}, not the string \"{}\"",
                blob()
            ),
        ),
        (
            "a url that isn't a string",
            SourceDeclaration {
                sources: sources(vec![SourceValue::Given {
                    keys: vec![s("url"), s("quote")],
                    url: other("a number"),
                    quote: text("q"),
                }]),
                ..sc()
            },
            s("nmax.source: source 1: `url` is a string, not a number"),
        ),
        (
            "a source claim in dependsOn",
            with_source_key(
                SourceDeclaration {
                    depends_on: refs(vec![r(DeclKind::Source, "oneshot")]),
                    ..sc()
                },
                "dependsOn",
            ),
            s("nmax.source: `dependsOn` lists assumptions, not the source claim `oneshot`"),
        ),
        (
            "a timeout that isn't positive",
            with_source_key(
                SourceDeclaration {
                    timeout: Millis::Given {
                        ms: 0.0,
                        text: s("0"),
                    },
                    ..sc()
                },
                "timeout",
            ),
            s("nmax.source: `timeout` is a positive number of milliseconds, not 0"),
        ),
        (
            "an empty name",
            SourceDeclaration {
                name: text(" "),
                ..sc()
            },
            s("nmax.source: the name is empty"),
        ),
        (
            "options that aren't an object",
            SourceDeclaration {
                name: text("s"),
                options: Options::Other {
                    found: s("the string \"x\""),
                },
                ..sc()
            },
            s("nmax.source: the options are an object, not the string \"x\""),
        ),
    ];
    let (got, want) = refused(&cases, |d| check_source(d, TS));
    assert_eq!(got, want);
}

// Python: the same checks in Python's words (writer's call 7 of
// the archive's python-wrapper plan).

/// A Python claim with one implicit clause, every key valid.
fn py_claim() -> ClaimDeclaration {
    ClaimDeclaration {
        options: keys(&[
            "statement",
            "scope",
            "version",
            "control",
            "faithful",
            "fails_if",
        ]),
        ..statement_claim()
    }
}

#[test]
fn pythons_refusals_write_its_names_keys_and_shapes() {
    let got = vec![
        check_claim(&with_key(py_claim(), "failsIf"), PY),
        check_claim(&with_key(py_claim(), "timeout"), PY),
        check_claim(
            &ClaimDeclaration {
                subject: always_zero(),
                ..py_claim()
            },
            PY,
        ),
        check_claim(
            &ClaimDeclaration {
                options: Options::Other { found: s("a list") },
                ..py_claim()
            },
            PY,
        ),
        check_claim(
            &ClaimDeclaration {
                control: ControlValue::Given {
                    control: r(DeclKind::Other, "the string 'none'"),
                },
                ..py_claim()
            },
            PY,
        ),
        check_claim(
            &ClaimDeclaration {
                faithful: refs(vec![answers_ok()]),
                ..py_claim()
            },
            PY,
        ),
        check_claim(
            &ClaimDeclaration {
                fails_if: FailsIfValue::Other { found: s("a str") },
                ..py_claim()
            },
            PY,
        ),
        check_claim(
            &with_key(
                ClaimDeclaration {
                    depends_on: refs(vec![always_ok()]),
                    ..py_claim()
                },
                "depends_on",
            ),
            PY,
        ),
        check_claim(
            &ClaimDeclaration {
                version: VersionValue::Other {
                    found: s("a float"),
                },
                ..py_claim()
            },
            PY,
        ),
        check_claim(
            &ClaimDeclaration {
                options: keys(&["clauses", "scope", "version", "control", "fails_if"]),
                clauses: ClausesValue::Other { found: s("a list") },
                ..clauses_claim()
            },
            PY,
        ),
        check_claim(
            &ClaimDeclaration {
                options: keys(&[
                    "clauses", "needs", "scope", "version", "control", "fails_if",
                ]),
                needs: NeedsValue::Other { found: s("a list") },
                ..clauses_claim()
            },
            PY,
        ),
        check_claim(
            &ClaimDeclaration {
                body: Callable::Absent,
                ..py_claim()
            },
            PY,
        ),
        check_subject(
            &SubjectDeclaration {
                options: keys(&["about", "real", "unreachable", "versionProbe"]),
                ..subject_decl()
            },
            PY,
        ),
        check_subject(
            &SubjectDeclaration {
                options: keys(&["about", "real", "unreachable", "version_probe"]),
                version_probe: Callable::Other { found: s("a str") },
                ..subject_decl()
            },
            PY,
        ),
        check_stand_in(
            &StandInDeclaration {
                options: keys(&["dependsOn"]),
                ..stand_in_decl()
            },
            PY,
        ),
        check_stand_in(
            &StandInDeclaration {
                options: keys(&["depends_on"]),
                depends_on: refs(vec![known_address()]),
                ..stand_in_decl()
            },
            PY,
        ),
        check_stand_in(
            &StandInDeclaration {
                name: Text::Absent,
                ..stand_in_decl()
            },
            PY,
        ),
        check_perturbation(
            &PerturbationDeclaration {
                options: keys(&["depends_on"]),
                ..perturbation_decl()
            },
            PY,
        ),
        check_assumption(
            &AssumptionDeclaration {
                options: keys(&["about", "statement"]),
                context: Text::Absent,
                ..assumption_decl()
            },
            PY,
        ),
        check_source(
            &with_source_key(
                SourceDeclaration {
                    options: keys(&SOURCE_KEYS),
                    ..source_claim()
                },
                "timeout",
            ),
            PY,
        ),
        check_source(
            &SourceDeclaration {
                sources: SourcesValue::Other { found: s("a dict") },
                ..source_claim()
            },
            PY,
        ),
        check_source(
            &SourceDeclaration {
                sources: sources(vec![SourceValue::Other { found: s("a str") }]),
                ..source_claim()
            },
            PY,
        ),
    ];
    let want: Vec<Vec<String>> = [
        "nmax.claim: unknown key `failsIf`; expected statement, clauses, scope, version, depends_on, needs, control, faithful or fails_if",
        "nmax.claim: unknown key `timeout`; expected statement, clauses, scope, version, depends_on, needs, control, faithful or fails_if",
        "nmax.claim: the first argument is a subject (made by `nmax.subject`), not the stand-in `always_zero`",
        "nmax.claim: the options are a dict, not a list",
        "nmax.claim: `control` is None or a claim, not the string 'none'",
        "nmax.claim: `faithful` lists stand-ins (made by `@nmax.stand_in`), not the perturbation `answers_ok`",
        "nmax.claim: `fails_if` is a list of wrong worlds or a dict of clause names to lists of them, not a str",
        "nmax.claim: `depends_on` lists assumptions, not the stand-in `always_ok`",
        "nmax.claim: `version` is a range (`\">=1.2, <2\"`), `\"any\"`, or `nmax.exact(\"…\", …)`, not a float",
        "nmax.claim: `clauses` is a dict of clause names to texts, not a list",
        "nmax.claim: `needs` is a dict of clause names to lists of clause names, not a list",
        "nmax.claim: the body is a function, not missing",
        "nmax.subject: unknown key `versionProbe`; expected about, real, unreachable or version_probe",
        "nmax.subject: `version_probe` is a function, not a str",
        "nmax.stand_in: unknown key `dependsOn`; expected depends_on",
        "nmax.stand_in: `depends_on` lists assumptions, not the claim `known_address`",
        "nmax.stand_in: the decorated function has no `__name__` to name it by",
        "nmax.perturbation: a perturbation has no `depends_on`: it is the real subject set up differently; the claims listing it can declare their own",
        "nmax.assumption: `context` is required (`context=\"…\"`)",
        "nmax.source: unknown key `timeout`; expected about, statement, scope, version, depends_on or sources",
        "nmax.source: `sources` is a list of {\"url\": …, \"quote\": …}, not a dict",
        "nmax.source: source 1 is a dict {\"url\": …, \"quote\": …}, not a str",
    ]
    .iter()
    .map(|m| vec![s(m)])
    .collect();
    assert_eq!(got, want);
    let none: Vec<String> = vec![];
    assert_eq!(check_claim(&py_claim(), PY), none);
}

/// An own-code stand-in (S4 a) has no subject and no claims, so a claim
/// can't run against it: it is refused as a faithful stand-in, a wrong
/// world (flat or keyed) and a control.
#[test]
fn an_own_code_stand_in_is_refused_where_a_claim_names_a_world_or_its_control() {
    let got = vec![
        check_claim(
            &ClaimDeclaration {
                faithful: refs(vec![own_geo()]),
                ..py_claim()
            },
            PY,
        ),
        check_claim(
            &ClaimDeclaration {
                fails_if: FailsIfValue::Flat {
                    refs: vec![own_geo()],
                },
                ..py_claim()
            },
            PY,
        ),
        check_claim(
            &ClaimDeclaration {
                options: keys(&["clauses", "scope", "version", "control", "fails_if"]),
                fails_if: keyed(vec![("A", vec![always_zero()]), ("B", vec![own_geo()])]),
                ..clauses_claim()
            },
            PY,
        ),
        check_claim(
            &ClaimDeclaration {
                control: ControlValue::Given { control: own_geo() },
                ..py_claim()
            },
            PY,
        ),
    ];
    let want: Vec<Vec<String>> = [
        "nmax.claim: `faithful` lists stand-ins (made by `@nmax.stand_in`), not the own-code stand-in `own_geo`",
        "nmax.claim: `fails_if` lists wrong worlds, each a stand-in or a perturbation, not the own-code stand-in `own_geo`",
        "nmax.claim: `fails_if` lists wrong worlds, each a stand-in or a perturbation, not the own-code stand-in `own_geo`",
        "nmax.claim: `control` is None or a claim, not the own-code stand-in `own_geo`",
    ]
    .iter()
    .map(|m| vec![s(m)])
    .collect();
    assert_eq!(got, want);
}

// Ruby: the same checks in Ruby's words (writer's calls 1 and 7 of
// the archive's ruby-wrapper plan). What was found (`an Integer`,
// `the String "x"`) is the binding's to say; these are its guesses.

const RB: &Vocabulary = &Vocabulary::RUBY;

/// A Ruby claim with one implicit clause, every key valid.
fn rb_claim() -> ClaimDeclaration {
    py_claim()
}

#[test]
fn rubys_valid_declarations_are_accepted() {
    let none: Vec<String> = vec![];
    let accepted = vec![
        check_claim(&rb_claim(), RB),
        check_claim(
            &ClaimDeclaration {
                options: keys(&[
                    "clauses", "needs", "scope", "version", "control", "fails_if",
                ]),
                needs: needs(&[("B", &["A"])]),
                ..clauses_claim()
            },
            RB,
        ),
        check_claim(
            &with_key(
                ClaimDeclaration {
                    depends_on: refs(vec![stateless()]),
                    ..rb_claim()
                },
                "depends_on",
            ),
            RB,
        ),
        check_subject(
            &SubjectDeclaration {
                options: keys(&["about", "real", "unreachable", "version_probe"]),
                version_probe: Callable::Function,
                ..subject_decl()
            },
            RB,
        ),
        check_stand_in(
            &StandInDeclaration {
                options: keys(&["depends_on"]),
                depends_on: refs(vec![stateless()]),
                ..stand_in_decl()
            },
            RB,
        ),
        check_perturbation(&perturbation_decl(), RB),
        check_assumption(&assumption_decl(), RB),
        check_source(
            &with_source_key(
                SourceDeclaration {
                    depends_on: refs(vec![stateless()]),
                    ..source_claim()
                },
                "depends_on",
            ),
            RB,
        ),
    ];
    assert_eq!(accepted, vec![none; 8]);
}

#[test]
fn rubys_refusals_write_its_names_keys_and_shapes() {
    let got = vec![
        check_claim(&with_key(rb_claim(), "failsIf"), RB),
        check_claim(&with_key(rb_claim(), "timeout"), RB),
        check_claim(
            &ClaimDeclaration {
                subject: always_zero(),
                ..rb_claim()
            },
            RB,
        ),
        check_claim(
            &ClaimDeclaration {
                name: Text::Absent,
                ..rb_claim()
            },
            RB,
        ),
        check_claim(
            &ClaimDeclaration {
                name: other("the String \"geo\""),
                ..rb_claim()
            },
            RB,
        ),
        check_claim(
            &ClaimDeclaration {
                options: Options::Other {
                    found: s("an Array"),
                },
                ..rb_claim()
            },
            RB,
        ),
        check_claim(
            &ClaimDeclaration {
                control: ControlValue::Given {
                    control: r(DeclKind::Other, "the String \"none\""),
                },
                ..rb_claim()
            },
            RB,
        ),
        check_claim(
            &without_key(
                ClaimDeclaration {
                    control: ControlValue::Absent,
                    ..rb_claim()
                },
                "control",
            ),
            RB,
        ),
        check_claim(
            &ClaimDeclaration {
                faithful: refs(vec![answers_ok()]),
                ..rb_claim()
            },
            RB,
        ),
        check_claim(
            &ClaimDeclaration {
                faithful: Refs::Other { found: s("a Hash") },
                ..rb_claim()
            },
            RB,
        ),
        check_claim(
            &ClaimDeclaration {
                fails_if: FailsIfValue::Other {
                    found: s("a String"),
                },
                ..rb_claim()
            },
            RB,
        ),
        check_claim(
            &with_key(
                ClaimDeclaration {
                    depends_on: refs(vec![always_ok()]),
                    ..rb_claim()
                },
                "depends_on",
            ),
            RB,
        ),
        check_claim(
            &ClaimDeclaration {
                version: VersionValue::Other {
                    found: s("the Float 1.2"),
                },
                ..rb_claim()
            },
            RB,
        ),
        check_claim(
            &ClaimDeclaration {
                options: keys(&["clauses", "scope", "version", "control", "fails_if"]),
                clauses: ClausesValue::Other {
                    found: s("an Array"),
                },
                ..clauses_claim()
            },
            RB,
        ),
        check_claim(
            &ClaimDeclaration {
                options: keys(&["clauses", "scope", "version", "control", "fails_if"]),
                clauses: clause_texts(vec![("A", Text::Absent), ("B", text("b"))]),
                ..clauses_claim()
            },
            RB,
        ),
        check_claim(
            &ClaimDeclaration {
                options: keys(&[
                    "clauses", "needs", "scope", "version", "control", "fails_if",
                ]),
                needs: NeedsValue::Other {
                    found: s("an Array"),
                },
                ..clauses_claim()
            },
            RB,
        ),
        check_claim(
            &ClaimDeclaration {
                options: keys(&["clauses", "scope", "version", "control", "fails_if"]),
                fails_if: FailsIfValue::Flat {
                    refs: vec![always_zero()],
                },
                ..clauses_claim()
            },
            RB,
        ),
        check_claim(
            &ClaimDeclaration {
                body: Callable::Absent,
                ..rb_claim()
            },
            RB,
        ),
        check_subject(
            &SubjectDeclaration {
                options: keys(&["about", "real", "unreachable", "versionProbe"]),
                ..subject_decl()
            },
            RB,
        ),
        check_subject(
            &SubjectDeclaration {
                options: keys(&["about", "real", "unreachable", "version_probe"]),
                version_probe: Callable::Other {
                    found: s("a String"),
                },
                ..subject_decl()
            },
            RB,
        ),
        check_subject(
            &SubjectDeclaration {
                real: Callable::Absent,
                ..subject_decl()
            },
            RB,
        ),
        check_subject(
            &SubjectDeclaration {
                options: Options::Absent,
                ..subject_decl()
            },
            RB,
        ),
        check_stand_in(
            &StandInDeclaration {
                options: keys(&["dependsOn"]),
                ..stand_in_decl()
            },
            RB,
        ),
        check_stand_in(
            &StandInDeclaration {
                options: keys(&["depends_on"]),
                depends_on: refs(vec![known_address()]),
                ..stand_in_decl()
            },
            RB,
        ),
        check_stand_in(
            &StandInDeclaration {
                options: keys(&["depends_on"]),
                depends_on: Refs::Other {
                    found: s("a Symbol"),
                },
                ..stand_in_decl()
            },
            RB,
        ),
        check_stand_in(
            &StandInDeclaration {
                factory: Callable::Absent,
                ..stand_in_decl()
            },
            RB,
        ),
        check_perturbation(
            &PerturbationDeclaration {
                subject: r(DeclKind::Other, "an Integer"),
                ..perturbation_decl()
            },
            RB,
        ),
        check_perturbation(
            &PerturbationDeclaration {
                options: keys(&["depends_on"]),
                ..perturbation_decl()
            },
            RB,
        ),
        check_assumption(
            &AssumptionDeclaration {
                options: keys(&["about", "statement"]),
                context: Text::Absent,
                ..assumption_decl()
            },
            RB,
        ),
        check_source(
            &with_source_key(
                SourceDeclaration {
                    options: keys(&SOURCE_KEYS),
                    ..source_claim()
                },
                "timeout",
            ),
            RB,
        ),
        check_source(&source_without(&["about"]), RB),
        check_source(&source_without(&["version"]), RB),
        check_source(
            &SourceDeclaration {
                version: VersionValue::Other {
                    found: s("the Integer 2"),
                },
                ..source_claim()
            },
            RB,
        ),
        check_source(
            &SourceDeclaration {
                sources: SourcesValue::Other { found: s("a Hash") },
                ..source_claim()
            },
            RB,
        ),
        check_source(
            &SourceDeclaration {
                sources: sources(vec![SourceValue::Other {
                    found: s("a String"),
                }]),
                ..source_claim()
            },
            RB,
        ),
        check_subject(
            &SubjectDeclaration {
                about: other("the Symbol :geo"),
                ..subject_decl()
            },
            RB,
        ),
        check_source(
            &SourceDeclaration {
                sources: sources(vec![SourceValue::Given {
                    keys: vec![s("url"), s("quote")],
                    url: other("the Symbol :u"),
                    quote: text("q"),
                }]),
                ..source_claim()
            },
            RB,
        ),
        check_perturbation(
            &PerturbationDeclaration {
                factory: Callable::Absent,
                ..perturbation_decl()
            },
            RB,
        ),
    ];
    let want: Vec<Vec<String>> = [
        "Nmax.claim: unknown key `failsIf`; expected statement, clauses, scope, version, depends_on, needs, control, faithful or fails_if",
        "Nmax.claim: unknown key `timeout`; expected statement, clauses, scope, version, depends_on, needs, control, faithful or fails_if",
        "Nmax.claim: the first argument is a subject (made by `Nmax.subject`), not the stand-in `always_zero`",
        "Nmax.claim: the name is a Symbol, not nil",
        "Nmax.claim: the name is a Symbol, not the String \"geo\"",
        "Nmax.claim: the options are a Hash, not an Array",
        "Nmax.claim: `control` is :none or a claim, not the String \"none\"",
        "Nmax.claim: `control` is required (`control: :none` or a claim)",
        "Nmax.claim: `faithful` lists stand-ins (made by `Nmax.stand_in`), not the perturbation `answers_ok`",
        "Nmax.claim: `faithful` is an Array, not a Hash",
        "Nmax.claim: `fails_if` is an Array of wrong worlds or a Hash of clause names to Arrays of them, not a String",
        "Nmax.claim: `depends_on` lists assumptions, not the stand-in `always_ok`",
        "Nmax.claim: `version` is a range (`\">=1.2, <2\"`), `:any`, or `Nmax.exact(\"…\", …)`, not the Float 1.2",
        "Nmax.claim: `clauses` is a Hash of clause names to texts, not an Array",
        "Nmax.claim: clause `A`'s text is a String, not nil",
        "Nmax.claim: `needs` is a Hash of clause names to Arrays of clause names, not an Array",
        "Nmax.claim: with `clauses`, `fails_if` lists each clause's wrong worlds: `fails_if: { K: [wrong worlds], … }` (stand-ins or perturbations)",
        "Nmax.claim: the body is a block, and none was given",
        "Nmax.subject: unknown key `versionProbe`; expected about, real, unreachable or version_probe",
        "Nmax.subject: `version_probe` is a callable, not a String",
        "Nmax.subject: `real` is a callable, not nil",
        "Nmax.subject: the options are a Hash, not nil",
        "Nmax.stand_in: unknown key `dependsOn`; expected depends_on",
        "Nmax.stand_in: `depends_on` lists assumptions, not the claim `known_address`",
        "Nmax.stand_in: `depends_on` is an Array, not a Symbol",
        "Nmax.stand_in: the factory is a block, and none was given",
        "Nmax.perturbation: the first argument is a subject (made by `Nmax.subject`), not an Integer",
        "Nmax.perturbation: a perturbation has no `depends_on`: it is the real subject set up differently; the claims listing it can declare their own",
        "Nmax.assumption: `context` is required (`context: \"…\"`)",
        "Nmax.source: unknown key `timeout`; expected about, statement, scope, version, depends_on or sources",
        "Nmax.source: `about` is required (`about: \"…\"`)",
        "Nmax.source: `version` is required (`version: \">=1.2, <2\"`, the versions the quoted pages describe; `:any` or `Nmax.exact(\"…\")`)",
        "Nmax.source: `version` is a range (`\">=1.2, <2\"`), `:any`, or `Nmax.exact(\"…\", …)`, not the Integer 2",
        "Nmax.source: `sources` is an Array of { url: …, quote: … }, not a Hash",
        "Nmax.source: source 1 is a Hash { url: …, quote: … }, not a String",
        "Nmax.subject: `about` is a String, not the Symbol :geo",
        "Nmax.source: source 1: `url` is a String, not the Symbol :u",
        "Nmax.perturbation: the factory is a block, and none was given",
    ]
    .iter()
    .map(|m| vec![s(m)])
    .collect();
    assert_eq!(got, want);
}

/// An own-code stand-in, in Ruby's words: `Nmax.own_stand_in` makes one
/// (writer's call 11), refused as a faithful stand-in, a wrong world (flat
/// or keyed) and a control.
#[test]
fn an_own_code_stand_in_is_refused_in_rubys_words() {
    let got = vec![
        check_claim(
            &ClaimDeclaration {
                faithful: refs(vec![own_geo()]),
                ..rb_claim()
            },
            RB,
        ),
        check_claim(
            &ClaimDeclaration {
                fails_if: FailsIfValue::Flat {
                    refs: vec![own_geo()],
                },
                ..rb_claim()
            },
            RB,
        ),
        check_claim(
            &ClaimDeclaration {
                options: keys(&["clauses", "scope", "version", "control", "fails_if"]),
                fails_if: keyed(vec![("A", vec![always_zero()]), ("B", vec![own_geo()])]),
                ..clauses_claim()
            },
            RB,
        ),
        check_claim(
            &ClaimDeclaration {
                control: ControlValue::Given { control: own_geo() },
                ..rb_claim()
            },
            RB,
        ),
    ];
    let want: Vec<Vec<String>> = [
        "Nmax.claim: `faithful` lists stand-ins (made by `Nmax.stand_in`), not the own-code stand-in `own_geo`",
        "Nmax.claim: `fails_if` lists wrong worlds, each a stand-in or a perturbation, not the own-code stand-in `own_geo`",
        "Nmax.claim: `fails_if` lists wrong worlds, each a stand-in or a perturbation, not the own-code stand-in `own_geo`",
        "Nmax.claim: `control` is :none or a claim, not the own-code stand-in `own_geo`",
    ]
    .iter()
    .map(|m| vec![s(m)])
    .collect();
    assert_eq!(got, want);
}
