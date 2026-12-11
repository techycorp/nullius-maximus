//! Subject versions (Decision 39): which version, or range of versions, of
//! its subject a claim is about. This module checks the syntax at
//! declaration, and (Decision 43, Q83 a) checks a version probe's answer
//! against the declared version in the real tier ([`check`]); without a
//! probe the version is a record.
//!
//! A version is dot-separated parts of ASCII digits (leading zeros allowed),
//! after an optional single lowercase `v`; parts compare as numbers, and a
//! version that is a prefix of another comes first (`1.2 < 1.2.0`).
//!
//! A range is comparisons joined by `,`, all of which must hold. Each is an
//! operator (`>=`, `>`, `<`, `<=`, `=`) and a version read as a prefix block
//! (Q75 b, Cargo's reading): `=1.2` is every `1.2.*`, `<=1.4` includes all of
//! `1.4.*`, `>1.4` starts after them. Spaces are allowed after `,` and
//! between an operator and its version, nowhere else. A range no version
//! can meet is refused.
//!
//! Opaque values (digests, SHAs, dated API versions) are written
//! `exact("…", …)`; a value that parses as a version is refused there.

use std::cmp::Ordering;
use std::fmt;

mod checked;

pub use checked::{CheckOutcome, Observed, VersionCheck, check};

/// A claim's `version` as declared (Decision 39): `any`, a range as
/// written (its spaces, `v` and leading zeros kept for the header; a
/// hand-built one may not parse), or `exact`'s values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeclaredVersion {
    Any,
    Range(String),
    Exact(Vec<String>),
}

impl fmt::Display for DeclaredVersion {
    /// The header's text: `any`, the range as written, or `exact("…", …)`
    /// with each value quoted as Rust's `{:?}` quotes it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Any => f.write_str("any"),
            Self::Range(text) => f.write_str(text),
            Self::Exact(values) => {
                let quoted: Vec<String> = values.iter().map(|v| format!("{v:?}")).collect();
                write!(f, "exact({})", quoted.join(", "))
            }
        }
    }
}

/// One part of a version: its digits without leading zeros.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Part(String);

impl Ord for Part {
    /// As numbers: the longer digit string is larger; equal lengths compare
    /// as text. Nothing overflows.
    fn cmp(&self, other: &Self) -> Ordering {
        self.0
            .len()
            .cmp(&other.0.len())
            .then_with(|| self.0.cmp(&other.0))
    }
}

impl PartialOrd for Part {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// A version, without its `v` and leading zeros. Ordered part by part, a
/// prefix first.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(Vec<Part>);

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let parts: Vec<&str> = self.0.iter().map(|p| p.0.as_str()).collect();
        f.write_str(&parts.join("."))
    }
}

/// A comparison's operator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Ge,
    Gt,
    Lt,
    Le,
    Eq,
}

impl Op {
    pub const ALL: [Op; 5] = [Op::Ge, Op::Gt, Op::Lt, Op::Le, Op::Eq];

    pub fn as_str(self) -> &'static str {
        match self {
            Op::Ge => ">=",
            Op::Gt => ">",
            Op::Lt => "<",
            Op::Le => "<=",
            Op::Eq => "=",
        }
    }
}

/// One comparison: an operator and a version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comparison {
    pub op: Op,
    pub version: Version,
}

impl Comparison {
    /// Whether `v` meets it, under prefix blocks.
    pub fn contains(&self, v: &Version) -> bool {
        let w = &self.version;
        let in_block = v.0.len() >= w.0.len() && v.0[..w.0.len()] == w.0[..];
        match self.op {
            Op::Eq => in_block,
            Op::Ge => v >= w,
            Op::Gt => v > w && !in_block,
            Op::Lt => v < w,
            Op::Le => v < w || in_block,
        }
    }

    /// The interval of the version order it names: an inclusive lower
    /// bound and an exclusive upper bound, each absent when unbounded.
    fn interval(&self) -> (Option<Version>, Option<Version>) {
        let w = self.version.clone();
        match self.op {
            Op::Ge => (Some(w), None),
            Op::Gt => (Some(w.after_block()), None),
            Op::Lt => (None, Some(w)),
            Op::Le => (None, Some(w.after_block())),
            Op::Eq => {
                let next = w.after_block();
                (Some(w), Some(next))
            }
        }
    }
}

impl Version {
    /// The first version after every version this one's block holds: the
    /// last part plus one (`1.4` gives `1.5`).
    fn after_block(&self) -> Version {
        let mut parts = self.0.clone();
        if let Some(last) = parts.last_mut() {
            last.0 = increment(&last.0);
        }
        Version(parts)
    }

    /// The least version: `0`.
    fn is_least(&self) -> bool {
        self.0.len() == 1 && self.0[0].0 == "0"
    }
}

/// A digit string plus one.
fn increment(digits: &str) -> String {
    let mut out: Vec<u8> = digits.bytes().collect();
    for d in out.iter_mut().rev() {
        if *d == b'9' {
            *d = b'0';
        } else {
            *d += 1;
            return String::from_utf8(out).expect("ASCII digits");
        }
    }
    let mut s = String::from("1");
    s.push_str(std::str::from_utf8(&out).expect("ASCII digits"));
    s
}

/// Why a declared version is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VersionError {
    /// The range is empty.
    Empty,
    /// Comparison `n` (1-based) is blank: a stray comma.
    EmptyComparison(usize),
    /// A space or other whitespace where none is allowed.
    Space(String),
    /// A comparison with no operator, e.g. `1.2`.
    NoOperator(String),
    /// `~` or `^`.
    Shorthand(char),
    /// `*`.
    Star,
    /// `||` between ranges.
    Or,
    /// A comparison starting with something that isn't an operator.
    UnknownOperator(String),
    /// An operator with no version after it.
    MissingVersion(String),
    /// A version with an empty part (`1..2`, `.1`).
    EmptyPart(String),
    /// A version ending with `.`.
    TrailingDot(String),
    /// A prefix other than one lowercase `v`.
    Prefix(String),
    /// A pre-release or build suffix (`-`, `+`).
    Suffix(String),
    /// A part that isn't digits only.
    NotDigits(String),
    /// No version meets every comparison.
    Unsatisfiable(String),
    /// `exact()` with no value.
    ExactNone,
    /// `exact` with an empty value.
    ExactEmpty,
    /// `exact` with a value that parses as a version.
    ExactIsVersion(String),
}

impl fmt::Display for VersionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str(
                "the range is empty: write comparisons (`>=1.2, <2`), `any` for a subject with no version, or `exact(\"…\")` for an opaque one",
            ),
            Self::EmptyComparison(n) => write!(
                f,
                "comparison {n} is blank: comparisons are joined by `,`, none left empty"
            ),
            Self::Space(s) => write!(
                f,
                "`{s}`: a space where none is allowed (only after `,` and between an operator and its version)"
            ),
            Self::NoOperator(s) => write!(
                f,
                "`{s}` has no operator: write `>={s}` for {s} or later, or `={s}` for {s}.*"
            ),
            Self::Shorthand(c) => write!(
                f,
                "`{c}` isn't supported (until a real subject needs it): write the bounds with `>=` and `<`"
            ),
            Self::Star => f.write_str(
                "`*` isn't supported: a version names its block already (`=1.2` is every 1.2.*)",
            ),
            Self::Or => f.write_str(
                "`||` isn't supported (until a real subject needs it): one range, every comparison holding",
            ),
            Self::UnknownOperator(s) => write!(
                f,
                "`{s}` doesn't start with an operator: >=, >, <, <= or ="
            ),
            Self::MissingVersion(s) => write!(f, "`{s}` has no version after its operator"),
            Self::EmptyPart(s) => write!(f, "`{s}` has an empty part"),
            Self::TrailingDot(s) => write!(f, "`{s}` ends with `.`"),
            Self::Prefix(s) => write!(
                f,
                "`{s}`: the only prefix a version may have is one lowercase `v`"
            ),
            Self::Suffix(s) => write!(
                f,
                "`{s}`: pre-releases and build suffixes aren't supported (until a real subject needs them)"
            ),
            Self::NotDigits(s) => write!(
                f,
                "`{s}`: each part of a version is digits only (an opaque value goes in `exact(\"…\")`)"
            ),
            Self::Unsatisfiable(s) => write!(f, "no version meets every comparison of `{s}`"),
            Self::ExactNone => f.write_str("`exact()` lists no value"),
            Self::ExactEmpty => f.write_str("`exact` has an empty value"),
            Self::ExactIsVersion(s) => write!(
                f,
                "`{s}` is a version: write `={s}`; `exact` is for values that aren't (digests, SHAs, dated API versions)"
            ),
        }
    }
}

/// Parses one version.
pub fn parse_version(s: &str) -> Result<Version, VersionError> {
    let owned = || s.to_owned();
    if s.starts_with('V') || s.starts_with("vv") {
        return Err(VersionError::Prefix(owned()));
    }
    if s.contains(['-', '+']) {
        return Err(VersionError::Suffix(owned()));
    }
    if s.contains(char::is_whitespace) {
        return Err(VersionError::Space(owned()));
    }
    if s.contains('*') {
        return Err(VersionError::Star);
    }
    let body = s.strip_prefix('v').unwrap_or(s);
    let parts: Vec<&str> = body.split('.').collect();
    if parts.len() > 1
        && parts.last() == Some(&"")
        && parts[..parts.len() - 1].iter().all(|p| !p.is_empty())
    {
        return Err(VersionError::TrailingDot(owned()));
    }
    if parts.iter().any(|p| p.is_empty()) {
        return Err(VersionError::EmptyPart(owned()));
    }
    if parts.iter().any(|p| !p.bytes().all(|b| b.is_ascii_digit())) {
        return Err(VersionError::NotDigits(owned()));
    }
    Ok(Version(
        parts
            .iter()
            .map(|p| {
                let digits = p.trim_start_matches('0');
                Part(if digits.is_empty() { "0" } else { digits }.to_owned())
            })
            .collect(),
    ))
}

/// The operator a comparison starts with, and the rest.
fn operator(piece: &str) -> Option<(Op, &str)> {
    [Op::Ge, Op::Le, Op::Gt, Op::Lt, Op::Eq]
        .into_iter()
        .find_map(|op| piece.strip_prefix(op.as_str()).map(|rest| (op, rest)))
}

/// One comparison, its surrounding spaces already checked.
fn comparison(piece: &str) -> Result<Comparison, VersionError> {
    let Some((op, rest)) = operator(piece) else {
        return Err(match piece.chars().next() {
            Some(c @ ('~' | '^')) => VersionError::Shorthand(c),
            Some('*') => VersionError::Star,
            Some(c) if c.is_ascii_digit() || c == 'v' || c == 'V' => {
                VersionError::NoOperator(piece.to_owned())
            }
            _ => VersionError::UnknownOperator(piece.to_owned()),
        });
    };
    let version = rest.trim_start_matches(' ');
    match version.chars().next() {
        None => Err(VersionError::MissingVersion(piece.to_owned())),
        Some(c @ ('~' | '^')) => Err(VersionError::Shorthand(c)),
        Some('*') => Err(VersionError::Star),
        Some('<' | '>' | '=' | '!') => Err(VersionError::UnknownOperator(piece.to_owned())),
        Some(_) => Ok(Comparison {
            op,
            version: parse_version(version)?,
        }),
    }
}

/// Parses a range's comparisons, without judging whether any version
/// meets them all.
pub fn parse_comparisons(s: &str) -> Result<Vec<Comparison>, VersionError> {
    if s.is_empty() {
        return Err(VersionError::Empty);
    }
    if s.contains("||") {
        return Err(VersionError::Or);
    }
    s.split(',')
        .enumerate()
        .map(|(i, piece)| {
            let piece = if i == 0 {
                piece
            } else {
                piece.trim_start_matches(' ')
            };
            if piece.is_empty() {
                return Err(VersionError::EmptyComparison(i + 1));
            }
            if piece.starts_with(char::is_whitespace) || piece.ends_with(char::is_whitespace) {
                return Err(VersionError::Space(piece.to_owned()));
            }
            comparison(piece)
        })
        .collect()
}

/// Whether no version meets every comparison: the comparisons are
/// intervals of the version order, intersected.
pub fn is_empty(cs: &[Comparison]) -> bool {
    let (mut low, mut high): (Option<Version>, Option<Version>) = (None, None);
    for c in cs {
        let (l, h) = c.interval();
        if let Some(l) = l {
            low = Some(low.map_or(l.clone(), |x| x.max(l)));
        }
        if let Some(h) = h {
            high = Some(high.map_or(h.clone(), |x| x.min(h)));
        }
    }
    match (low, high) {
        (_, None) => false,
        (Some(l), Some(h)) => l >= h,
        (None, Some(h)) => h.is_least(),
    }
}

/// Parses a range and refuses one no version can meet.
pub fn parse_range(s: &str) -> Result<Vec<Comparison>, VersionError> {
    let cs = parse_comparisons(s)?;
    if is_empty(&cs) {
        return Err(VersionError::Unsatisfiable(s.to_owned()));
    }
    Ok(cs)
}

/// Checks `exact`'s values: at least one, none empty, none a version.
pub fn check_exact(values: &[&str]) -> Result<(), VersionError> {
    if values.is_empty() {
        return Err(VersionError::ExactNone);
    }
    for v in values {
        if v.trim().is_empty() {
            return Err(VersionError::ExactEmpty);
        }
        if parse_version(v).is_ok() {
            return Err(VersionError::ExactIsVersion((*v).to_owned()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use VersionError::*;

    fn v(s: &str) -> Version {
        parse_version(s).unwrap_or_else(|e| panic!("{s}: {e}"))
    }

    fn refused(s: &str) -> VersionError {
        match parse_range(s) {
            Err(e) => e,
            Ok(cs) => panic!("{s:?} parsed as {cs:?}"),
        }
    }

    #[test]
    fn versions_parse_with_a_v_and_leading_zeros() {
        assert_eq!(v("1.2.3").to_string(), "1.2.3");
        assert_eq!(v("v4.36.0").to_string(), "4.36.0");
        assert_eq!(v("2026.01").to_string(), "2026.1");
        assert_eq!(v("00.1.0.7").to_string(), "0.1.0.7");
        assert_eq!(v("2026.10.18"), v("v2026.010.18"));
    }

    #[test]
    fn versions_compare_as_numbers_part_by_part_a_prefix_first() {
        assert!(v("1.10") > v("1.9"));
        assert!(v("1.2") < v("1.2.0"));
        assert!(v("1.2.0") < v("1.2.0.1"));
        assert!(v("1.2.0.1") < v("1.2.1"));
        assert!(v("99999999999999999999999") > v("99999999999999999999998"));
        assert!(v("100000000000000000000000") > v("99999999999999999999999"));
    }

    #[test]
    fn real_version_strings_parse() {
        for s in [
            "=1.99.1",
            ">=0.23.48, <0.24",
            ">= 8.4.2,< 9",
            "=2026.10.18",
            "=v4.5.0",
            ">=v4.36.0",
            "=6.12.5",
            ">1.4, <=2",
            ">=1, >=2",
            ">9, <11",
            ">1.199, <=1.200",
        ] {
            let cs = parse_range(s).unwrap_or_else(|e| panic!("{s}: {e}"));
            assert!(!cs.is_empty(), "{s}");
        }
        assert_eq!(
            parse_range(">= 1.2, <2").unwrap(),
            [
                Comparison {
                    op: Op::Ge,
                    version: v("1.2")
                },
                Comparison {
                    op: Op::Lt,
                    version: v("2")
                },
            ]
        );
    }

    #[test]
    fn every_refusal_of_the_grammar_names_its_reason() {
        let cases: &[(&str, VersionError)] = &[
            ("", Empty),
            (">=1,", EmptyComparison(2)),
            (">=1,,<2", EmptyComparison(2)),
            (",>=1", EmptyComparison(1)),
            (" >=1", Space(" >=1".into())),
            (">=1 ", Space(">=1 ".into())),
            (">=1 ,<2", Space(">=1 ".into())),
            (">=1. 2", Space("1. 2".into())),
            (">=1,\t<2", Space("\t<2".into())),
            ("1.2", NoOperator("1.2".into())),
            (">=1, 2", NoOperator("2".into())),
            ("v1.2", NoOperator("v1.2".into())),
            ("~1.2", Shorthand('~')),
            ("^1.2", Shorthand('^')),
            (">=~1.2", Shorthand('~')),
            ("*", Star),
            ("=1.*", Star),
            (">=1 || <0.5", Or),
            ("!=1", UnknownOperator("!=1".into())),
            ("=>1", UnknownOperator("=>1".into())),
            ("==1", UnknownOperator("==1".into())),
            ("go1.23", UnknownOperator("go1.23".into())),
            (">=", MissingVersion(">=".into())),
            ("< ", Space("< ".into())),
            ("=1..2", EmptyPart("1..2".into())),
            ("=.1", EmptyPart(".1".into())),
            ("=v", EmptyPart("v".into())),
            ("=1.2.", TrailingDot("1.2.".into())),
            ("=V1.2", Prefix("V1.2".into())),
            ("=vv1.2", Prefix("vv1.2".into())),
            ("=1.2.0-rc1", Suffix("1.2.0-rc1".into())),
            ("=1.2.0+build5", Suffix("1.2.0+build5".into())),
            (
                "=3.4.5-600.toy7.arm64",
                Suffix("3.4.5-600.toy7.arm64".into()),
            ),
            ("=1.2.x", NotDigits("1.2.x".into())),
            ("=go1.23", NotDigits("go1.23".into())),
            (">=2, <1", Unsatisfiable(">=2, <1".into())),
            (">=1.2, <1.2", Unsatisfiable(">=1.2, <1.2".into())),
            ("<0", Unsatisfiable("<0".into())),
            ("<00", Unsatisfiable("<00".into())),
            ("=1, =2", Unsatisfiable("=1, =2".into())),
            ("=1, <1", Unsatisfiable("=1, <1".into())),
            (">1.4, <=1.4.9", Unsatisfiable(">1.4, <=1.4.9".into())),
            (">9, <10", Unsatisfiable(">9, <10".into())),
            (">1.199, <1.200", Unsatisfiable(">1.199, <1.200".into())),
            ("<=0.9, >=0.10", Unsatisfiable("<=0.9, >=0.10".into())),
        ];
        for (s, want) in cases {
            assert_eq!(&refused(s), want, "{s:?}");
        }
    }

    #[test]
    fn exact_takes_values_that_arent_versions() {
        assert_eq!(check_exact(&["sha256:0a1b2c3d"]), Ok(()));
        assert_eq!(check_exact(&["2000-01-02", "2001-02-03"]), Ok(()));
        assert_eq!(check_exact(&["3.4.5-600.toy7.arm64"]), Ok(()));
        assert_eq!(check_exact(&[]), Err(ExactNone));
        assert_eq!(check_exact(&["a", ""]), Err(ExactEmpty));
        assert_eq!(check_exact(&["a", " "]), Err(ExactEmpty));
        assert_eq!(
            check_exact(&["sha256:a", "1.2.0"]),
            Err(ExactIsVersion("1.2.0".into()))
        );
        assert_eq!(check_exact(&["v4"]), Err(ExactIsVersion("v4".into())));
    }

    #[test]
    fn prefix_blocks_read_as_cargo_reads_them() {
        let c = |s: &str| parse_range(s).unwrap_or_else(|e| panic!("{s}: {e}"));
        let meets = |r: &str, x: &str| c(r).iter().all(|k| k.contains(&v(x)));
        assert!(meets("=1.2", "1.2.7") && meets("=1.2", "1.2") && !meets("=1.2", "1.3"));
        // Every written part is a prefix: `=1.2.0` holds `1.2.0.1` too, and
        // not `1.2`, which comes before its block.
        assert!(meets("=1.2.0", "1.2.0") && meets("=1.2.0", "1.2.0.1"));
        assert!(!meets("=1.2.0", "1.2.1") && !meets("=1.2.0", "1.2"));
        assert!(meets("<=1.4", "1.4.1") && !meets("<=1.4", "1.5"));
        assert!(!meets(">1.4", "1.4.9") && meets(">1.4", "1.5"));
        assert!(meets(">=1.2", "1.2") && !meets(">=1.2", "1.1.9"));
        assert!(meets("<2", "1.99") && !meets("<2", "2.0"));
    }

    /// Versions written in comparisons: one to three parts, each 0 to 2.
    fn written() -> Vec<Version> {
        let mut out = Vec::new();
        for len in 1..=3 {
            let mut parts = vec![0u32; len];
            loop {
                let s: Vec<String> = parts.iter().map(u32::to_string).collect();
                out.push(v(&s.join(".")));
                let mut i = len;
                loop {
                    if i == 0 {
                        break;
                    }
                    i -= 1;
                    if parts[i] < 2 {
                        parts[i] += 1;
                        break;
                    }
                    parts[i] = 0;
                }
                if parts.iter().all(|p| *p == 0) {
                    break;
                }
            }
        }
        out
    }

    /// Versions to test against: one to three parts, each 0 to 3, so a
    /// block's successor (`>2` starts at 3) is among them.
    fn enumerated() -> Vec<Version> {
        let mut out = Vec::new();
        for len in 1..=3u32 {
            for n in 0..4u32.pow(len) {
                let parts: Vec<String> = (0..len)
                    .map(|i| ((n / 4u32.pow(len - 1 - i)) % 4).to_string())
                    .collect();
                out.push(v(&parts.join(".")));
            }
        }
        out
    }

    fn comparisons() -> Vec<Comparison> {
        let mut out = Vec::new();
        for w in written() {
            for op in Op::ALL {
                out.push(Comparison {
                    op,
                    version: w.clone(),
                });
            }
        }
        out
    }

    #[test]
    fn the_enumerations_have_the_sizes_they_claim() {
        assert_eq!(written().len(), 3 + 9 + 27);
        assert_eq!(enumerated().len(), 4 + 16 + 64);
        assert_eq!(comparisons().len(), 5 * 39);
    }

    #[test]
    fn the_order_is_a_total_preorder_over_written_strings() {
        let mut strings = Vec::new();
        for w in written() {
            let s = w.to_string();
            strings.push(s.clone());
            strings.push(format!("v{s}"));
            strings.push(
                s.split('.')
                    .map(|p| format!("0{p}"))
                    .collect::<Vec<_>>()
                    .join("."),
            );
        }
        let parsed: Vec<(&str, Version)> = strings.iter().map(|s| (s.as_str(), v(s))).collect();
        for (a, x) in &parsed {
            assert!(x <= x, "reflexive: {a}");
            for (b, y) in &parsed {
                assert!(x <= y || y <= x, "total: {a} {b}");
                for (c, z) in &parsed {
                    if x <= y && y <= z {
                        assert!(x <= z, "transitive: {a} {b} {c}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_v_and_leading_zeros_change_nothing() {
        for w in written() {
            let s = w.to_string();
            let padded: String = s
                .split('.')
                .map(|p| format!("00{p}"))
                .collect::<Vec<_>>()
                .join(".");
            for other in [format!("v{s}"), padded.clone(), format!("v{padded}")] {
                assert_eq!(v(&other), w, "{other}");
                for x in written() {
                    assert_eq!(v(&other).cmp(&x), w.cmp(&x), "{other} against {x}");
                }
            }
        }
    }

    #[test]
    fn equals_agrees_with_at_least_together_with_at_most() {
        for w in written() {
            let at = |op| Comparison {
                op,
                version: w.clone(),
            };
            for x in enumerated() {
                assert_eq!(
                    at(Op::Eq).contains(&x),
                    at(Op::Ge).contains(&x) && at(Op::Le).contains(&x),
                    "={w} against {x}"
                );
            }
        }
    }

    #[test]
    fn the_intersection_is_empty_exactly_when_no_version_meets_it() {
        let all = enumerated();
        let cs = comparisons();
        let met = |set: &[&Comparison]| all.iter().any(|x| set.iter().all(|c| c.contains(x)));
        let mut empties = 0;
        for a in &cs {
            let one = [a.clone()];
            assert_eq!(is_empty(&one), !met(&[a]), "{a:?}");
            for b in &cs {
                let two = [a.clone(), b.clone()];
                let empty = is_empty(&two);
                assert_eq!(empty, !met(&[a, b]), "{a:?}, {b:?}");
                empties += usize::from(empty);
            }
        }
        assert!(empties > 0 && empties < cs.len() * cs.len());
    }
}
