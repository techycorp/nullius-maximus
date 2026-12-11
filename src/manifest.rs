//! Parses `vendor-claims.toml` into plain domain values.
//!
//! Missing fields are left for the checker to diagnose. Wrong-type fields and
//! entries are rejected so malformed configuration cannot silently disable checks.
//! Keys the checker does not know are collected in `unknown_keys`, so that a
//! stale or misspelled setting is reported instead of silently ignored.

use toml::{Table, Value};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    /// The claim, trimmed; empty when absent.
    pub behaviour: String,
    /// `path::test name` of the vendor test that proves the claim.
    pub verified_by: Option<String>,
    /// What was seen in the real system, when no vendor test can check the claim.
    pub observed: Option<String>,
    /// Why the claim cannot practically be verified.
    pub unverified: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fake {
    /// Path of the fake, relative to the repo root; empty when absent.
    pub path: String,
    /// The vendor the fake stands in for; `none` for our own interfaces, empty when absent.
    pub vendor: String,
    pub claims: Vec<Claim>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Manifest {
    /// Globs, relative to the repo root, matching every fake file.
    pub fake_globs: Vec<String>,
    pub fakes: Vec<Fake>,
    /// Keys the checker does not read, each with where it is (`fake_globs`-level keys bare).
    pub unknown_keys: Vec<String>,
}

const MANIFEST_KEYS: &[&str] = &["fake_globs", "fake"];
const FAKE_KEYS: &[&str] = &["path", "vendor", "claim"];
const CLAIM_KEYS: &[&str] = &["behaviour", "verified_by", "observed", "unverified"];

pub fn parse(text: &str) -> Result<Manifest, String> {
    let table: Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
    validate_shape(&table)?;
    Ok(Manifest {
        fake_globs: strings(table.get("fake_globs")),
        fakes: tables(table.get("fake")).map(fake).collect(),
        unknown_keys: unknown_keys(&table),
    })
}

fn validate_shape(table: &Table) -> Result<(), String> {
    fn strings(table: &Table, keys: &[&str], at: &str) -> Result<(), String> {
        for key in keys {
            if table.get(*key).is_some_and(|v| !v.is_str()) {
                return Err(format!("{at}.{key}: expected a string"));
            }
        }
        Ok(())
    }
    fn entries<'a>(table: &'a Table, key: &str, at: &str) -> Result<Vec<&'a Table>, String> {
        let Some(value) = table.get(key) else {
            return Ok(vec![]);
        };
        let array = value
            .as_array()
            .ok_or_else(|| format!("{at}.{key}: expected an array"))?;
        array
            .iter()
            .enumerate()
            .map(|(i, value)| {
                value
                    .as_table()
                    .ok_or_else(|| format!("{at}.{key}[{i}]: expected a table"))
            })
            .collect()
    }
    if let Some(value) = table.get("fake_globs")
        && !value
            .as_array()
            .is_some_and(|items| items.iter().all(Value::is_str))
    {
        return Err("fake_globs: expected an array of strings".into());
    }
    for (i, fake) in entries(table, "fake", "manifest")?.into_iter().enumerate() {
        let at = format!("fake[{i}]");
        strings(fake, &["path", "vendor"], &at)?;
        for (j, claim) in entries(fake, "claim", &at)?.into_iter().enumerate() {
            strings(claim, CLAIM_KEYS, &format!("{at}.claim[{j}]"))?;
        }
    }
    Ok(())
}

fn unknown_keys(table: &Table) -> Vec<String> {
    let fakes = tables(table.get("fake")).enumerate().flat_map(|(i, fake)| {
        let at = format!(
            "[[fake]] {}",
            text(fake.get("path")).unwrap_or_else(|| format!("#{}", i + 1))
        );
        let claims = tables(fake.get("claim")).enumerate().flat_map({
            let at = at.clone();
            move |(j, claim)| unknown_in(claim, CLAIM_KEYS, &format!("{at}, claim #{}", j + 1))
        });
        unknown_in(fake, FAKE_KEYS, &at)
            .into_iter()
            .chain(claims)
            .collect::<Vec<_>>()
    });
    unknown_in(table, MANIFEST_KEYS, "top level")
        .into_iter()
        .chain(fakes)
        .collect()
}

fn unknown_in(table: &Table, known: &[&str], at: &str) -> Vec<String> {
    table
        .keys()
        .filter(|key| !known.contains(&key.as_str()))
        .map(|key| format!("{key} ({at})"))
        .collect()
}

fn fake(table: &Table) -> Fake {
    Fake {
        path: text(table.get("path")).unwrap_or_default(),
        vendor: text(table.get("vendor")).unwrap_or_default(),
        claims: tables(table.get("claim")).map(claim).collect(),
    }
}

fn claim(table: &Table) -> Claim {
    Claim {
        behaviour: text(table.get("behaviour"))
            .unwrap_or_default()
            .trim()
            .to_string(),
        verified_by: text(table.get("verified_by")),
        observed: text(table.get("observed")),
        unverified: text(table.get("unverified")),
    }
}

fn text(value: Option<&Value>) -> Option<String> {
    value.and_then(Value::as_str).map(str::to_string)
}

fn strings(value: Option<&Value>) -> Vec<String> {
    array(value).filter_map(|v| text(Some(v))).collect()
}

fn tables(value: Option<&Value>) -> impl Iterator<Item = &Table> {
    array(value).filter_map(Value::as_table)
}

fn array(value: Option<&Value>) -> impl Iterator<Item = &Value> {
    value.and_then(Value::as_array).into_iter().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claim(behaviour: &str, verified_by: Option<&str>, unverified: Option<&str>) -> Claim {
        Claim {
            behaviour: behaviour.to_string(),
            verified_by: verified_by.map(str::to_string),
            observed: None,
            unverified: unverified.map(str::to_string),
        }
    }

    #[test]
    fn parses_globs_fakes_and_claims() {
        let manifest = parse(
            r#"
            fake_globs = ["tests/fakes/*.py", "spec/fakes/*.rb"]

            [[fake]]
            path = "tests/fakes/google.py"
            vendor = "google-maps"

            [[fake.claim]]
            behaviour = "no match answers ZERO_RESULTS"
            verified_by = "tests/vendor/test_google.py::test_zero"

            [[fake.claim]]
            behaviour = "an idle key stays valid for a day"
            observed = "2026-11-09: a key left idle 26 h still worked"

            [[fake.claim]]
            behaviour = "quota exhaustion answers OVER_QUERY_LIMIT"
            unverified = "cannot exhaust the real quota"

            [[fake]]
            path = "tests/fakes/clock.py"
            vendor = "none"
            "#,
        )
        .unwrap();

        assert_eq!(manifest.fake_globs, ["tests/fakes/*.py", "spec/fakes/*.rb"]);
        assert_eq!(
            manifest.fakes,
            [
                Fake {
                    path: "tests/fakes/google.py".into(),
                    vendor: "google-maps".into(),
                    claims: vec![
                        claim(
                            "no match answers ZERO_RESULTS",
                            Some("tests/vendor/test_google.py::test_zero"),
                            None
                        ),
                        Claim {
                            observed: Some("2026-11-09: a key left idle 26 h still worked".into()),
                            ..claim("an idle key stays valid for a day", None, None)
                        },
                        claim(
                            "quota exhaustion answers OVER_QUERY_LIMIT",
                            None,
                            Some("cannot exhaust the real quota")
                        ),
                    ],
                },
                Fake {
                    path: "tests/fakes/clock.py".into(),
                    vendor: "none".into(),
                    claims: vec![]
                },
            ]
        );
    }

    #[test]
    fn reads_an_empty_file_as_an_empty_manifest() {
        assert_eq!(parse("").unwrap(), Manifest::default());
    }

    #[test]
    fn refuses_invalid_toml() {
        assert!(parse("fake_globs = [").is_err());
    }

    #[test]
    fn trims_the_behaviour() {
        let manifest =
            parse("[[fake]]\npath = 'f'\n[[fake.claim]]\nbehaviour = '  spaced  '\n").unwrap();
        assert_eq!(manifest.fakes[0].claims[0].behaviour, "spaced");
    }

    #[test]
    fn reads_missing_fields_as_empty_or_absent() {
        let manifest = parse("[[fake]]\n[[fake.claim]]\n").unwrap();
        assert_eq!(
            manifest.fakes,
            [Fake {
                path: String::new(),
                vendor: String::new(),
                claims: vec![claim("", None, None)]
            }]
        );
    }

    #[test]
    fn rejects_fields_of_the_wrong_type() {
        let manifest = parse(
            "[[fake]]\npath = 1\nvendor = true\n[[fake.claim]]\nbehaviour = 2\nverified_by = []\nobserved = 3\nunverified = {}\n",
        )
        .unwrap_err();
        assert!(manifest.contains("expected a string"));
    }

    #[test]
    fn rejects_entries_of_the_wrong_type() {
        let manifest =
            parse("fake_globs = ['a', 1, 'b']\nfake = [1, 'x', { path = 'p', claim = [2, {}] }]\n")
                .unwrap_err();
        assert!(manifest.contains("array of strings"));
        assert!(parse("fake = [1]").is_err());
        assert!(parse("[[fake]]\nclaim = [{ behaviour = 'ok' }, 'lost']").is_err());
    }

    #[test]
    fn rejects_fake_and_claim_lists_of_the_wrong_type() {
        assert!(parse("fake_globs = 'tests/*.py'\nfake = 'x'\n").is_err());
        assert!(parse("fake = 'x'").is_err());
        assert!(parse("[[fake]]\npath = 'p'\nclaim = 'x'\n").is_err());
    }

    #[test]
    fn collects_unknown_keys_at_every_level() {
        let manifest = parse(
            r#"
            fake_globs = []
            max_unverified = 0

            [[fake]]
            path = "tests/fakes/google.py"
            vendor = "google-maps"
            owner = "me"

            [[fake.claim]]
            behaviour = "x"
            verified = "tests/vendor/test_google.py::test_x"
            "#,
        )
        .unwrap();

        assert_eq!(
            manifest.unknown_keys,
            [
                "max_unverified (top level)",
                "owner ([[fake]] tests/fakes/google.py)",
                "verified ([[fake]] tests/fakes/google.py, claim #1)",
            ]
        );
    }

    #[test]
    fn known_keys_are_not_unknown() {
        let manifest = parse(
            r#"
            fake_globs = []
            [[fake]]
            path = "a"
            vendor = "v"
            [[fake.claim]]
            behaviour = "b"
            unverified = "why"
            [[fake.claim]]
            behaviour = "c"
            observed = "seen"
            "#,
        )
        .unwrap();
        assert!(manifest.unknown_keys.is_empty());
    }
}
