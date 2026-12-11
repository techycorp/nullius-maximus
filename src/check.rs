//! Checks a manifest against what the repo holds. Pure: the repo arrives as
//! plain data gathered by `repo::gather`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::manifest::{Claim, Fake, Manifest};
use crate::repr::repr;
use crate::test_id;

/// The vendor of a fake of our own interface, which makes no claims.
pub const NO_VENDOR: &str = "none";

/// Package markers that match a fake glob without being fakes.
const NOT_FAKES: &[&str] = &["__init__.py"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    Missing,
    Text(String),
    Unreadable(String),
}

/// What the checker needs to know about the repo, paths relative to its root.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Repo {
    /// Files matching `fake_globs`.
    pub glob_matches: BTreeSet<String>,
    /// Listed fake paths that exist (file or directory).
    pub existing: BTreeSet<String>,
    /// Test files named by `verified_by`, keyed by path.
    pub sources: BTreeMap<String, Source>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Summary {
    pub fakes: usize,
    pub claims: usize,
    pub observed: usize,
    pub unverified: usize,
}

impl fmt::Display for Summary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} fakes, {} claims, {} observed, {} unverified",
            self.fakes, self.claims, self.observed, self.unverified
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub problems: Vec<String>,
    pub summary: Summary,
}

/// Paths the checker asks about: every listed fake, and every test file a claim names.
pub fn paths_to_probe(manifest: &Manifest) -> (BTreeSet<String>, BTreeSet<String>) {
    let fakes = manifest
        .fakes
        .iter()
        .filter(|f| !f.path.is_empty())
        .map(|f| f.path.clone())
        .collect();
    let tests = claims(manifest)
        .filter_map(|c| c.verified_by.as_deref())
        .filter_map(test_id::parse)
        .map(|id| id.path.to_string())
        .collect();
    (fakes, tests)
}

pub fn check(manifest: &Manifest, repo: &Repo) -> Report {
    let listed: BTreeSet<&str> = manifest.fakes.iter().map(|f| f.path.as_str()).collect();
    let unlisted = repo
        .glob_matches
        .iter()
        .filter(|path| !NOT_FAKES.contains(&file_name(path)) && !listed.contains(path.as_str()))
        .map(|path| format!("{path}: matches fake_globs but is not listed"));

    let unknown = manifest
        .unknown_keys
        .iter()
        .map(|key| format!("vendor-claims.toml: unknown key {key}"));

    let problems = unknown
        .chain(unlisted)
        .chain(
            manifest
                .fakes
                .iter()
                .flat_map(|fake| fake_problems(repo, fake)),
        )
        .collect();
    let summary = Summary {
        fakes: manifest.fakes.len(),
        claims: claims(manifest).count(),
        observed: claims(manifest).filter(|c| c.observed.is_some()).count(),
        unverified: claims(manifest).filter(|c| c.unverified.is_some()).count(),
    };
    Report { problems, summary }
}

fn claims(manifest: &Manifest) -> impl Iterator<Item = &Claim> {
    manifest.fakes.iter().flat_map(|f| &f.claims)
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn fake_problems(repo: &Repo, fake: &Fake) -> Vec<String> {
    let path = &fake.path;
    if path.is_empty() {
        return vec!["a [[fake]] entry has no path".to_string()];
    }
    let mut problems = Vec::new();
    if !repo.existing.contains(path) {
        problems.push(format!("{path}: listed as a fake but does not exist"));
    }
    match (fake.vendor.as_str(), fake.claims.is_empty()) {
        ("", _) => problems.push(format!(
            "{path}: set vendor (or vendor = \"{NO_VENDOR}\" for our own interfaces)"
        )),
        (NO_VENDOR, false) => problems.push(format!(
            "{path}: vendor = \"{NO_VENDOR}\" but it declares claims"
        )),
        (NO_VENDOR, true) | (_, false) => {}
        (vendor, true) => problems.push(format!("{path}: fakes {vendor} but declares no claims")),
    }
    problems.extend(
        fake.claims
            .iter()
            .flat_map(|claim| claim_problems(repo, path, claim)),
    );
    problems
}

fn claim_problems(repo: &Repo, fake: &str, claim: &Claim) -> Vec<String> {
    let behaviour = if claim.behaviour.is_empty() {
        "(no behaviour)"
    } else {
        &claim.behaviour
    };
    let at = format!("{fake}: claim {}", repr(behaviour));
    let mut problems = Vec::new();
    if claim.behaviour.is_empty() {
        problems.push(format!("{at}: describe the behaviour"));
    }
    let backing: Vec<&str> = [
        ("verified_by", claim.verified_by.is_some()),
        ("observed", claim.observed.is_some()),
        ("unverified", claim.unverified.is_some()),
    ]
    .into_iter()
    .filter_map(|(key, set)| set.then_some(key))
    .collect();
    match (backing.as_slice(), claim) {
        ([], _) => problems.push(format!("{at}: needs verified_by, observed or unverified")),
        (
            [_],
            Claim {
                verified_by: Some(id),
                ..
            },
        ) => problems.extend(missing_test(repo, id).map(|why| format!("{at}: {why}"))),
        (
            [_],
            Claim {
                observed: Some(what),
                ..
            },
        ) if what.trim().is_empty() => {
            problems.push(format!("{at}: observed needs what was seen and when"))
        }
        (
            [_],
            Claim {
                unverified: Some(reason),
                ..
            },
        ) if reason.trim().is_empty() => problems.push(format!("{at}: unverified needs a reason")),
        ([_], _) => {}
        ([a, b], _) => problems.push(format!("{at}: has both {a} and {b}")),
        (keys, _) => problems.push(format!("{at}: has all of {}", keys.join(", "))),
    }
    problems
}

/// None when `id` names an existing test; otherwise why not.
fn missing_test(repo: &Repo, id: &str) -> Option<String> {
    let quoted = repr(id);
    let Some(test) = test_id::parse(id) else {
        return Some(format!("{quoted} is not \"path::test name\""));
    };
    let suffix = test_id::suffix(test.path);
    let Some(language) = test_id::language(suffix) else {
        let what = if suffix.is_empty() {
            "files without a suffix"
        } else {
            suffix
        };
        return Some(format!("{quoted}: no test finder for {what}"));
    };
    match repo.sources.get(test.path).unwrap_or(&Source::Missing) {
        Source::Missing => Some(format!("{quoted}: {} does not exist", test.path)),
        Source::Unreadable(why) => Some(format!("{quoted}: cannot read {}: {why}", test.path)),
        Source::Text(source) => match test_id::defines(language, source, test.name) {
            Ok(true) => None,
            Ok(false) => Some(format!(
                "{quoted}: no test named {} in {}",
                repr(test.name),
                test.path
            )),
            Err(why) => Some(format!("{quoted}: cannot search for the test: {why}")),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_FILE: &str = "tests/vendor/test_google.py";
    const TEST_SOURCE: &str = "def test_zero():\n    pass\n";

    fn claim(behaviour: &str, verified_by: Option<&str>, unverified: Option<&str>) -> Claim {
        Claim {
            behaviour: behaviour.into(),
            verified_by: verified_by.map(Into::into),
            observed: None,
            unverified: unverified.map(Into::into),
        }
    }

    fn observed(what: &str) -> Claim {
        Claim {
            observed: Some(what.into()),
            ..claim("a fact", None, None)
        }
    }

    fn verified(id: &str) -> Claim {
        claim("a fact", Some(id), None)
    }

    fn fake(path: &str, vendor: &str, claims: Vec<Claim>) -> Fake {
        Fake {
            path: path.into(),
            vendor: vendor.into(),
            claims,
        }
    }

    fn manifest(fakes: Vec<Fake>) -> Manifest {
        Manifest {
            fake_globs: vec!["tests/fakes/*.py".into()],
            fakes,
            unknown_keys: vec![],
        }
    }

    /// A repo holding every listed fake and the one test file.
    fn repo_for(manifest: &Manifest) -> Repo {
        Repo {
            glob_matches: manifest
                .fakes
                .iter()
                .map(|f| f.path.clone())
                .filter(|p| !p.is_empty())
                .collect(),
            existing: manifest.fakes.iter().map(|f| f.path.clone()).collect(),
            sources: BTreeMap::from([(TEST_FILE.into(), Source::Text(TEST_SOURCE.into()))]),
        }
    }

    fn problems(manifest: &Manifest) -> Vec<String> {
        check(manifest, &repo_for(manifest)).problems
    }

    fn one_claim(c: Claim) -> Vec<String> {
        problems(&manifest(vec![fake("tests/fakes/g.py", "google", vec![c])]))
    }

    #[test]
    fn passes_verified_observed_and_unverified_claims() {
        let m = manifest(vec![fake(
            "tests/fakes/g.py",
            "google",
            vec![
                verified(&format!("{TEST_FILE}::test_zero")),
                observed("2026-11-09: stayed up 6 min idle"),
                claim("quota", None, Some("cannot exhaust it")),
            ],
        )]);
        assert_eq!(problems(&m), Vec::<String>::new());
    }

    #[test]
    fn passes_a_fake_of_our_own_interface_without_claims() {
        assert_eq!(
            problems(&manifest(vec![fake(
                "tests/fakes/clock.py",
                NO_VENDOR,
                vec![]
            )])),
            Vec::<String>::new()
        );
    }

    #[test]
    fn reports_a_glob_match_that_is_not_listed() {
        let m = manifest(vec![]);
        let repo = Repo {
            glob_matches: BTreeSet::from(["tests/fakes/toy_geo.py".into()]),
            ..Repo::default()
        };
        assert_eq!(
            check(&m, &repo).problems,
            ["tests/fakes/toy_geo.py: matches fake_globs but is not listed"]
        );
    }

    #[test]
    fn does_not_count_package_markers_as_fakes() {
        let repo = Repo {
            glob_matches: BTreeSet::from(["tests/fakes/__init__.py".into()]),
            ..Repo::default()
        };
        assert_eq!(
            check(&manifest(vec![]), &repo).problems,
            Vec::<String>::new()
        );
    }

    #[test]
    fn reports_a_listed_fake_that_does_not_exist() {
        let m = manifest(vec![fake("tests/fakes/gone.py", NO_VENDOR, vec![])]);
        assert_eq!(
            check(&m, &Repo::default()).problems,
            ["tests/fakes/gone.py: listed as a fake but does not exist"]
        );
    }

    #[test]
    fn reports_a_fake_without_a_path_and_skips_its_claims() {
        let m = manifest(vec![fake("", "", vec![claim("", None, None)])]);
        assert_eq!(problems(&m), ["a [[fake]] entry has no path"]);
    }

    #[test]
    fn reports_a_fake_without_a_vendor() {
        let m = manifest(vec![fake("tests/fakes/g.py", "", vec![])]);
        assert_eq!(
            problems(&m),
            ["tests/fakes/g.py: set vendor (or vendor = \"none\" for our own interfaces)"]
        );
    }

    #[test]
    fn reports_claims_on_a_fake_of_our_own_interface() {
        let m = manifest(vec![fake(
            "tests/fakes/g.py",
            NO_VENDOR,
            vec![claim("q", None, Some("r"))],
        )]);
        assert_eq!(
            problems(&m),
            ["tests/fakes/g.py: vendor = \"none\" but it declares claims"]
        );
    }

    #[test]
    fn reports_a_vendor_fake_without_claims() {
        let m = manifest(vec![fake("tests/fakes/g.py", "google", vec![])]);
        assert_eq!(
            problems(&m),
            ["tests/fakes/g.py: fakes google but declares no claims"]
        );
    }

    #[test]
    fn reports_a_claim_without_a_behaviour() {
        assert_eq!(
            one_claim(claim("", None, Some("reason"))),
            ["tests/fakes/g.py: claim '(no behaviour)': describe the behaviour"]
        );
    }

    #[test]
    fn reports_a_claim_with_neither_verified_by_nor_unverified() {
        assert_eq!(
            one_claim(claim("a fact", None, None)),
            ["tests/fakes/g.py: claim 'a fact': needs verified_by, observed or unverified"]
        );
    }

    #[test]
    fn reports_a_claim_with_both_verified_by_and_unverified() {
        assert_eq!(
            one_claim(claim(
                "a fact",
                Some(&format!("{TEST_FILE}::test_zero")),
                Some("r")
            )),
            ["tests/fakes/g.py: claim 'a fact': has both verified_by and unverified"]
        );
    }

    #[test]
    fn reports_a_claim_both_observed_and_unverified() {
        assert_eq!(
            one_claim(Claim {
                unverified: Some("r".into()),
                ..observed("seen")
            }),
            ["tests/fakes/g.py: claim 'a fact': has both observed and unverified"]
        );
    }

    #[test]
    fn reports_a_claim_with_all_three() {
        assert_eq!(
            one_claim(Claim {
                verified_by: Some(format!("{TEST_FILE}::test_zero")),
                unverified: Some("r".into()),
                ..observed("seen")
            }),
            ["tests/fakes/g.py: claim 'a fact': has all of verified_by, observed, unverified"]
        );
    }

    #[test]
    fn reports_an_observed_claim_that_says_nothing() {
        assert_eq!(
            one_claim(observed(" ")),
            ["tests/fakes/g.py: claim 'a fact': observed needs what was seen and when"]
        );
    }

    #[test]
    fn reports_an_unverified_claim_without_a_reason() {
        assert_eq!(
            one_claim(claim("a fact", None, Some("  "))),
            ["tests/fakes/g.py: claim 'a fact': unverified needs a reason"]
        );
    }

    #[test]
    fn reports_both_a_missing_behaviour_and_a_missing_proof() {
        assert_eq!(
            one_claim(claim("", None, None)),
            [
                "tests/fakes/g.py: claim '(no behaviour)': describe the behaviour",
                "tests/fakes/g.py: claim '(no behaviour)': needs verified_by, observed or unverified",
            ]
        );
    }

    #[test]
    fn reports_a_test_id_without_a_name() {
        assert_eq!(
            one_claim(verified(TEST_FILE)),
            [format!(
                "tests/fakes/g.py: claim 'a fact': '{TEST_FILE}' is not \"path::test name\""
            )]
        );
    }

    #[test]
    fn reports_a_test_file_no_finder_reads() {
        assert_eq!(
            one_claim(verified("tests/vendor/test.go::TestZero")),
            [
                "tests/fakes/g.py: claim 'a fact': 'tests/vendor/test.go::TestZero': no test finder for .go"
            ]
        );
        assert_eq!(
            one_claim(verified("tests/vendor/Makefile::zero")),
            [
                "tests/fakes/g.py: claim 'a fact': 'tests/vendor/Makefile::zero': no test finder for files without a suffix"
            ]
        );
    }

    #[test]
    fn reports_a_test_file_that_does_not_exist() {
        assert_eq!(
            one_claim(verified("tests/vendor/test_gone.py::test_zero")),
            [
                "tests/fakes/g.py: claim 'a fact': 'tests/vendor/test_gone.py::test_zero': tests/vendor/test_gone.py does not exist"
            ]
        );
    }

    #[test]
    fn reports_a_test_file_that_cannot_be_read() {
        let m = manifest(vec![fake(
            "tests/fakes/g.py",
            "google",
            vec![verified(&format!("{TEST_FILE}::test_zero"))],
        )]);
        let mut repo = repo_for(&m);
        repo.sources
            .insert(TEST_FILE.into(), Source::Unreadable("invalid UTF-8".into()));
        assert_eq!(
            check(&m, &repo).problems,
            [format!(
                "tests/fakes/g.py: claim 'a fact': '{TEST_FILE}::test_zero': cannot read {TEST_FILE}: invalid UTF-8"
            )]
        );
    }

    #[test]
    fn reports_a_test_name_the_file_does_not_define() {
        assert_eq!(
            one_claim(verified(&format!("{TEST_FILE}::test_quota"))),
            [format!(
                "tests/fakes/g.py: claim 'a fact': '{TEST_FILE}::test_quota': no test named 'test_quota' in {TEST_FILE}"
            )]
        );
    }

    #[test]
    fn lists_unlisted_fakes_first_then_each_fake_in_manifest_order() {
        let m = manifest(vec![
            fake("tests/fakes/b.py", "", vec![]),
            fake("tests/fakes/a.py", "x", vec![]),
        ]);
        let mut repo = repo_for(&m);
        repo.glob_matches.insert("tests/fakes/z.py".into());
        assert_eq!(
            check(&m, &repo).problems,
            [
                "tests/fakes/z.py: matches fake_globs but is not listed",
                "tests/fakes/b.py: set vendor (or vendor = \"none\" for our own interfaces)",
                "tests/fakes/a.py: fakes x but declares no claims",
            ]
        );
    }

    #[test]
    fn counts_every_fake_claim_observed_and_unverified_claim() {
        let m = manifest(vec![
            fake(
                "tests/fakes/g.py",
                "google",
                vec![
                    verified("x::y"),
                    observed("seen"),
                    claim("q", None, Some("r")),
                ],
            ),
            fake("", "", vec![claim("q", None, Some("r"))]),
        ]);
        assert_eq!(
            check(&m, &repo_for(&m)).summary,
            Summary {
                fakes: 2,
                claims: 4,
                observed: 1,
                unverified: 2
            }
        );
    }

    #[test]
    fn writes_the_summary_as_a_sentence() {
        assert_eq!(
            Summary {
                fakes: 3,
                claims: 32,
                observed: 1,
                unverified: 2
            }
            .to_string(),
            "3 fakes, 32 claims, 1 observed, 2 unverified"
        );
    }

    #[test]
    fn probes_each_listed_fake_and_each_named_test_file() {
        let m = manifest(vec![
            fake(
                "tests/fakes/g.py",
                "google",
                vec![
                    verified("tests/a.py::t"),
                    verified("tests/a.py::u"),
                    verified("bad"),
                ],
            ),
            fake(
                "",
                "",
                vec![verified("tests/b.rb::t"), claim("q", None, Some("r"))],
            ),
        ]);
        let (fakes, tests) = paths_to_probe(&m);
        assert_eq!(fakes, BTreeSet::from(["tests/fakes/g.py".to_string()]));
        assert_eq!(
            tests,
            BTreeSet::from(["tests/a.py".to_string(), "tests/b.rb".to_string()])
        );
    }

    #[test]
    fn reports_unknown_keys() {
        let mut manifest = manifest(vec![]);
        manifest.unknown_keys = vec!["max_unverified (top level)".into()];
        let report = check(&manifest, &Repo::default());
        assert_eq!(
            report.problems,
            ["vendor-claims.toml: unknown key max_unverified (top level)"]
        );
    }
}
