//! The version check (the plan's calls 6 and 7): one case per row of call
//! 6, each with its exact texts; agreement with the prefix-block
//! definition over bounded versions; `exact` byte for byte. The full pair
//! sweep on three-part versions is `#[ignore]`d (slow); run it by hand with
//! `cargo test -p nmax-core --lib -- --ignored a_range_pair_sweep`.

use super::*;
use crate::version::parse_version;

const ABOUT: &str = "claude-code:cli";

fn range(s: &str) -> DeclaredVersion {
    DeclaredVersion::Range(s.to_owned())
}

fn exact(values: &[&str]) -> DeclaredVersion {
    DeclaredVersion::Exact(values.iter().map(|v| (*v).to_owned()).collect())
}

fn answered(s: &str) -> Observed {
    Observed::Answered(s.to_owned())
}

/// What a check gives: its outcome, whether red, whether probed, its note
/// for claim `c`, its reason and the header's version field.
#[derive(Debug, PartialEq, Eq)]
struct Texts {
    outcome: CheckOutcome,
    red: bool,
    probed: bool,
    note: Option<String>,
    reason: Option<String>,
    header: String,
}

fn texts(declared: &DeclaredVersion, observed: Observed) -> Texts {
    let c = check(ABOUT, declared, observed);
    assert_eq!(c.about, ABOUT);
    assert_eq!(&c.declared, declared);
    Texts {
        red: c.is_red(),
        probed: c.probed(),
        note: c.note("c"),
        reason: c.reason(),
        header: c.header_version(),
        outcome: c.outcome,
    }
}

fn some(s: &str) -> Option<String> {
    Some(s.to_owned())
}

#[test]
fn a_range_holding_the_answer_is_green_and_records_it() {
    for (declared, answer) in [
        ("=2.1.339", "2.1.339"),
        ("=2.1.339", "2.1.339.4"),
        (">=2.1.339", "2.1.340"),
        (">= 1.2, <2", "1.9"),
        ("=v01.2", "v1.02.7"),
    ] {
        assert_eq!(
            texts(&range(declared), answered(answer)),
            Texts {
                outcome: CheckOutcome::Met(answer.to_owned()),
                red: false,
                probed: true,
                note: Some(format!(
                    "nmax: c: version: claude-code:cli is {answer}; the claim says {declared}"
                )),
                reason: None,
                header: format!("{declared} (claude-code:cli is {answer})"),
            },
            "{declared} with {answer}"
        );
    }
}

#[test]
fn a_range_outside_the_answer_is_red_and_says_to_update_the_claims_version() {
    let reason = "claude-code:cli is 2.1.340, the claim says =2.1.339: read the changelog, then update the claim's version";
    assert_eq!(
        texts(&range("=2.1.339"), answered("2.1.340")),
        Texts {
            outcome: CheckOutcome::Outside("2.1.340".to_owned()),
            red: true,
            probed: true,
            note: Some(format!("nmax: c: version: {reason}")),
            reason: some(reason),
            header: "=2.1.339 (claude-code:cli is 2.1.340)".to_owned(),
        }
    );
    assert_eq!(
        texts(&range(">=2.56.1"), answered("2.56.0")).reason,
        some(
            "claude-code:cli is 2.56.0, the claim says >=2.56.1: read the changelog, then update the claim's version"
        )
    );
}

#[test]
fn a_ranges_answer_that_isnt_a_version_is_red_with_the_parsers_reason() {
    for answer in ["2.1.340 (Claude Code)", "2.1.340\n", "", "1.2.0-beta.1"] {
        let why = parse_version(answer).expect_err(answer);
        let reason = format!(
            "claude-code:cli's version probe answered {answer:?}, which isn't a version: {why}"
        );
        assert_eq!(
            texts(&range("=2.1.339"), answered(answer)),
            Texts {
                outcome: CheckOutcome::NotAVersion {
                    answer: answer.to_owned(),
                    reason: why,
                },
                red: true,
                probed: true,
                note: Some(format!("nmax: c: version: {reason}")),
                reason: Some(reason),
                header: format!("=2.1.339 (its version probe answered {answer:?})"),
            },
            "{answer:?}"
        );
    }
}

#[test]
fn a_declared_range_that_doesnt_parse_is_red_whatever_the_probe_answers() {
    let why = crate::version::parse_range(">=1,,<2").expect_err("blank comparison");
    let reason = format!("the claim's version doesn't parse: {why}");
    assert_eq!(
        texts(&range(">=1,,<2"), answered("1.5")),
        Texts {
            outcome: CheckOutcome::DeclaredUnparsed {
                answer: "1.5".to_owned(),
                reason: why,
            },
            red: true,
            probed: true,
            note: Some(format!("nmax: c: version: {reason}")),
            reason: Some(reason),
            header: ">=1,,<2 (its version probe answered \"1.5\")".to_owned(),
        }
    );
}

#[test]
fn exact_is_green_on_one_of_its_values_and_red_on_anything_else_quoted() {
    let declared = exact(&["sha256:a", "sha256:b"]);
    assert_eq!(
        texts(&declared, answered("sha256:b")),
        Texts {
            outcome: CheckOutcome::Met("sha256:b".to_owned()),
            red: false,
            probed: true,
            note: some(
                "nmax: c: version: claude-code:cli is \"sha256:b\"; the claim says exact(\"sha256:a\", \"sha256:b\")"
            ),
            reason: None,
            header: "exact(\"sha256:a\", \"sha256:b\") (claude-code:cli is \"sha256:b\")"
                .to_owned(),
        }
    );
    let reason = "claude-code:cli is \"sha256:c\", the claim says exact(\"sha256:a\", \"sha256:b\"): read the changelog, then update the claim's version";
    assert_eq!(
        texts(&declared, answered("sha256:c")),
        Texts {
            outcome: CheckOutcome::Outside("sha256:c".to_owned()),
            red: true,
            probed: true,
            note: Some(format!("nmax: c: version: {reason}")),
            reason: some(reason),
            header: "exact(\"sha256:a\", \"sha256:b\") (claude-code:cli is \"sha256:c\")"
                .to_owned(),
        }
    );
}

#[test]
fn exact_is_green_exactly_when_the_answer_is_byte_equal_to_a_value() {
    let declared = exact(&["2001-02-03", "sha256:0a1b2c3d"]);
    for (answer, green) in [
        ("2001-02-03", true),
        ("sha256:0a1b2c3d", true),
        ("2001-02-03\n", false),
        (" 2001-02-03", false),
        ("SHA256:B3F3896F", false),
        ("2024-06-2", false),
        ("", false),
    ] {
        let c = check(ABOUT, &declared, answered(answer));
        assert_eq!(c.is_red(), !green, "{answer:?}");
        let want = if green {
            CheckOutcome::Met(answer.to_owned())
        } else {
            CheckOutcome::Outside(answer.to_owned())
        };
        assert_eq!(c.outcome, want, "{answer:?}");
    }
}

#[test]
fn any_is_green_on_every_answer_and_records_it_quoted() {
    for answer in ["2.56.1", "", "anything at all\n"] {
        assert_eq!(
            texts(&DeclaredVersion::Any, answered(answer)),
            Texts {
                outcome: CheckOutcome::Met(answer.to_owned()),
                red: false,
                probed: true,
                note: Some(format!(
                    "nmax: c: version: claude-code:cli is {answer:?}; the claim says any"
                )),
                reason: None,
                header: format!("any (claude-code:cli is {answer:?})"),
            }
        );
    }
}

#[test]
fn a_failed_probe_is_red_for_every_form_with_its_cause_and_place() {
    for declared in [
        range("=2.1.339"),
        exact(&["sha256:a"]),
        DeclaredVersion::Any,
    ] {
        let failed = |at: Option<&str>| Observed::Failed {
            cause: "no such file".to_owned(),
            at: at.map(str::to_owned),
        };
        let reason = "claude-code:cli's version probe failed (no such file) at src/x.rs:3:5";
        assert_eq!(
            texts(&declared, failed(Some("src/x.rs:3:5"))),
            Texts {
                outcome: CheckOutcome::ProbeFailed {
                    cause: "no such file".to_owned(),
                    at: some("src/x.rs:3:5"),
                },
                red: true,
                probed: true,
                note: Some(format!("nmax: c: version: {reason}")),
                reason: some(reason),
                header: format!("{declared} (its version probe failed)"),
            },
            "{declared}"
        );
        assert_eq!(
            texts(&declared, failed(None)).reason,
            some("claude-code:cli's version probe failed (no such file)")
        );
        let lines = check(
            ABOUT,
            &declared,
            Observed::Failed {
                cause: "one\ntwo".to_owned(),
                at: some("src/x.rs:4:5"),
            },
        );
        assert_eq!(
            lines.reason(),
            some("claude-code:cli's version probe failed at src/x.rs:4:5:\n  one\n  two")
        );
    }
}

#[test]
fn a_probe_not_run_is_not_red_says_nothing_and_annotates_the_header() {
    for declared in [
        range("=2.1.339"),
        exact(&["sha256:a"]),
        DeclaredVersion::Any,
    ] {
        assert_eq!(
            texts(&declared, Observed::NotRun),
            Texts {
                outcome: CheckOutcome::NotRun,
                red: false,
                probed: true,
                note: None,
                reason: None,
                header: format!("{declared} (not probed: real() failed)"),
            },
            "{declared}"
        );
    }
}

#[test]
fn without_a_probe_a_version_is_noted_not_checked_and_any_says_nothing() {
    for declared in [
        range("=2.1.339"),
        range(">=1,,<2"),
        exact(&["sha256:a", "sha256:b"]),
    ] {
        assert_eq!(
            texts(&declared, Observed::NoProbe),
            Texts {
                outcome: CheckOutcome::NotChecked,
                red: false,
                probed: false,
                note: Some(format!(
                    "nmax: c: version not checked: claude-code:cli has no version probe; the claim says {declared}"
                )),
                reason: None,
                header: declared.to_string(),
            },
            "{declared}"
        );
    }
    assert_eq!(
        texts(&DeclaredVersion::Any, Observed::NoProbe),
        Texts {
            outcome: CheckOutcome::Unversioned,
            red: false,
            probed: false,
            note: None,
            reason: None,
            header: "any".to_owned(),
        }
    );
}

#[test]
fn a_declared_range_keeps_its_text_as_written() {
    for written in [">= 1.2, <2", "=v01.2", ">=2.1.339"] {
        assert_eq!(range(written).to_string(), written);
        assert_eq!(
            check(ABOUT, &range(written), Observed::NoProbe).header_version(),
            written
        );
    }
    assert_eq!(DeclaredVersion::Any.to_string(), "any");
    assert_eq!(
        exact(&["a\"b", "c"]).to_string(),
        "exact(\"a\\\"b\", \"c\")"
    );
}

/// A version's parts as numbers, for the reference: compared as Rust
/// compares vectors (part by part, a prefix first).
fn parts(s: &str) -> Vec<u64> {
    s.trim_start_matches('v')
        .split('.')
        .map(|p| p.parse().expect("digits"))
        .collect()
}

/// The prefix-block definition (Q75 b): `w`'s block is every version whose
/// first parts are `w`'s; `>w` starts after it, `<=w` ends after it.
fn reference(op: &str, w: &[u64], x: &[u64]) -> bool {
    let in_block = x.len() >= w.len() && x[..w.len()] == *w;
    match op {
        "=" => in_block,
        ">=" => x >= w,
        ">" => x > w && !in_block,
        "<" => x < w,
        "<=" => x < w || in_block,
        _ => unreachable!("{op}"),
    }
}

/// `1.2` written plain, with a `v`, or with leading zeros, by `n`.
fn written_as(s: &str, n: usize) -> String {
    match n % 3 {
        0 => s.to_owned(),
        1 => format!("v{s}"),
        _ => s
            .split('.')
            .map(|p| format!("0{p}"))
            .collect::<Vec<_>>()
            .join("."),
    }
}

/// Versions of one to `len` parts, each 0 to `top`.
fn versions(len: u32, top: u64) -> Vec<String> {
    let mut out = vec![];
    for l in 1..=len {
        let n = (top + 1).pow(l);
        for i in 0..n {
            let ps: Vec<String> = (0..l)
                .map(|j| ((i / (top + 1).pow(l - 1 - j)) % (top + 1)).to_string())
                .collect();
            out.push(ps.join("."));
        }
    }
    out
}

const OPS: [&str; 5] = [">=", ">", "<", "<=", "="];

/// Comparisons on versions of one to `len` parts, each 0 to 2, each
/// operator, written plain, with a `v` or with leading zeros.
fn comparisons(len: u32) -> Vec<(String, &'static str, Vec<u64>)> {
    versions(len, 2)
        .iter()
        .enumerate()
        .flat_map(|(i, w)| {
            OPS.iter()
                .map(move |op| (format!("{op}{}", written_as(w, i)), *op, parts(w)))
        })
        .collect()
}

/// Checks every single comparison on versions of up to 3 parts, and every
/// pair of comparisons on versions of up to `pair_len` parts, against the
/// prefix-block reference, on every answer of up to 3 parts (0 to 3 each).
fn agrees_with_the_reference(pair_len: u32) {
    let answers = versions(3, 3);
    assert_eq!(answers.len(), 84);
    let singles = comparisons(3);
    assert_eq!(singles.len(), 39 * OPS.len());
    let pairs = comparisons(pair_len);
    let (mut greens, mut reds) = (0usize, 0usize);
    let mut judge = |text: &str, holds: &dyn Fn(&[u64]) -> bool, forms: usize| {
        for (j, a) in answers.iter().enumerate() {
            for f in 0..forms {
                let answer = written_as(a, j + f);
                let c = check(ABOUT, &range(text), answered(&answer));
                if matches!(c.outcome, CheckOutcome::DeclaredUnparsed { .. }) {
                    // Refused at declaration: no version meets it.
                    assert!(!answers.iter().any(|x| holds(&parts(x))), "{text}");
                    return;
                }
                let want = holds(&parts(a));
                assert_eq!(!c.is_red(), want, "{text} with {answer}");
                if want {
                    greens += 1;
                } else {
                    reds += 1;
                }
            }
        }
    };
    for (text, op, w) in &singles {
        judge(text, &|x| reference(op, w, x), 3);
    }
    for (a, op_a, w_a) in &pairs {
        for (b, op_b, w_b) in &pairs {
            judge(
                &format!("{a}, {b}"),
                &|x| reference(op_a, w_a, x) && reference(op_b, w_b, x),
                1,
            );
        }
    }
    assert!(greens > 0 && reds > 0, "{greens} {reds}");
}

/// The fast suite's sweep: pairs on versions of one or two parts (3,600
/// pairs).
#[test]
fn a_range_is_green_exactly_when_the_prefix_block_reference_holds() {
    assert_eq!(comparisons(2).len(), 60);
    agrees_with_the_reference(2);
}

/// The full sweep, pairs on versions of up to three parts (38,025 pairs,
/// about 14 s in debug): run with `cargo test -p nmax-core --lib --
/// --ignored a_range_pair_sweep`.
#[test]
#[ignore = "slow: the full pair sweep, run by hand"]
fn a_range_pair_sweep_on_three_part_versions_agrees_with_the_reference() {
    agrees_with_the_reference(3);
}
