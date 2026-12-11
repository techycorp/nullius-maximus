//! Reads what the checker needs from disk. Thin: no decisions beyond
//! turning the file system into `check::Repo` values.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use crate::check::{Repo, Source, paths_to_probe};
use crate::manifest::Manifest;

pub fn read_manifest(path: &Path) -> Result<String, String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == ErrorKind::NotFound || path.is_dir() => {
            Err(format!("{} not found", path.display()))
        }
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

pub fn gather(root: &Path, manifest: &Manifest) -> Result<Repo, String> {
    let (fakes, tests) = paths_to_probe(manifest);
    Ok(Repo {
        glob_matches: glob_matches(root, &manifest.fake_globs)?,
        existing: fakes
            .into_iter()
            .filter(|path| root.join(path).exists())
            .collect(),
        sources: tests
            .into_iter()
            .map(|path| (path.clone(), source(&root.join(&path))))
            .collect::<BTreeMap<_, _>>(),
    })
}

fn glob_matches(root: &Path, globs: &[String]) -> Result<BTreeSet<String>, String> {
    let base = glob::Pattern::escape(&root.to_string_lossy());
    let mut matches = BTreeSet::new();
    for pattern in globs {
        let paths = glob::glob(&format!("{base}/{pattern}"))
            .map_err(|e| format!("fake_globs: {pattern:?}: {e}"))?;
        matches.extend(
            paths
                .filter_map(Result::ok)
                .filter(|path| path.is_file())
                .filter_map(|path| {
                    path.strip_prefix(root)
                        .ok()
                        .map(|p| p.to_string_lossy().into_owned())
                })
                .filter(|path| !in_unnamed_dot_dir(path, pattern)),
        );
    }
    Ok(matches)
}

/// Whether `path` lies in a directory whose name starts with `.` (`.git`,
/// `.claude/worktrees`, …) that `pattern` doesn't name with a literal `.` at
/// that place: a wildcard never reaches into one.
fn in_unnamed_dot_dir(path: &str, pattern: &str) -> bool {
    let path = Path::new(path);
    let in_dot_dir = path
        .parent()
        .into_iter()
        .flat_map(Path::components)
        .any(|c| c.as_os_str().to_string_lossy().starts_with('.'));
    if !in_dot_dir {
        return false;
    }
    let mut pattern = pattern;
    while let Some(rest) = pattern.strip_prefix("./") {
        pattern = rest;
    }
    let literal_dots = glob::MatchOptions {
        require_literal_leading_dot: true,
        ..glob::MatchOptions::new()
    };
    !glob::Pattern::new(pattern).is_ok_and(|p| p.matches_path_with(path, literal_dots))
}

fn source(path: &Path) -> Source {
    if !path.is_file() {
        return Source::Missing;
    }
    match fs::read_to_string(path) {
        Ok(text) => Source::Text(text),
        Err(e) => Source::Unreadable(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{Claim, Fake};
    use tempfile::TempDir;

    fn write(root: &Path, path: &str, contents: &[u8]) {
        let full = root.join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, contents).unwrap();
    }

    fn manifest(globs: &[&str], fakes: Vec<Fake>) -> Manifest {
        Manifest {
            fake_globs: globs.iter().map(|g| g.to_string()).collect(),
            fakes,
            unknown_keys: vec![],
        }
    }

    fn fake_verified_by(path: &str, ids: &[&str]) -> Fake {
        Fake {
            path: path.into(),
            vendor: "v".into(),
            claims: ids
                .iter()
                .map(|id| Claim {
                    behaviour: "b".into(),
                    verified_by: Some(id.to_string()),
                    observed: None,
                    unverified: None,
                })
                .collect(),
        }
    }

    fn set(paths: &[&str]) -> BTreeSet<String> {
        paths.iter().map(|p| p.to_string()).collect()
    }

    #[test]
    fn reads_the_manifest() {
        let dir = TempDir::new().unwrap();
        write(dir.path(), "vendor-claims.toml", b"fake_globs = []\n");
        assert_eq!(
            read_manifest(&dir.path().join("vendor-claims.toml")).unwrap(),
            "fake_globs = []\n"
        );
    }

    #[test]
    fn reports_a_missing_manifest_as_not_found() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("vendor-claims.toml");
        assert_eq!(
            read_manifest(&path),
            Err(format!("{} not found", path.display()))
        );
        assert_eq!(
            read_manifest(dir.path()),
            Err(format!("{} not found", dir.path().display()))
        );
    }

    #[test]
    fn matches_files_under_each_glob_relative_to_the_root() {
        let dir = TempDir::new().unwrap();
        for path in [
            "tests/fakes/a.py",
            "tests/fakes/_private.py",
            "tests/fakes/.hidden.py",
            "spec/fakes/deep/b.rb",
            "other/c.py",
        ] {
            write(dir.path(), path, b"");
        }
        fs::create_dir_all(dir.path().join("tests/fakes/dir.py")).unwrap();

        let repo = gather(
            dir.path(),
            &manifest(&["tests/fakes/[!_]*.py", "spec/**/*.rb"], vec![]),
        )
        .unwrap();

        assert_eq!(
            repo.glob_matches,
            set(&[
                "spec/fakes/deep/b.rb",
                "tests/fakes/.hidden.py",
                "tests/fakes/a.py"
            ])
        );
    }

    #[test]
    fn a_glob_skips_dot_directories_unless_it_names_them() {
        let dir = TempDir::new().unwrap();
        for path in [
            "tests/fakes/a.py",
            "tests/fakes/.hidden.py",
            ".claude/worktrees/wt/tests/fakes/a.py",
            ".git/fakes/x.py",
            ".fakes/b.py",
            ".claude/x/c.py",
            ".claude/worktrees/wt/.claude/x/c.py",
            ".hid/fakes/d.py",
        ] {
            write(dir.path(), path, b"");
        }

        let walked = gather(dir.path(), &manifest(&["**/fakes/*.py"], vec![])).unwrap();
        assert_eq!(
            walked.glob_matches,
            set(&["tests/fakes/.hidden.py", "tests/fakes/a.py"])
        );

        let named = gather(dir.path(), &manifest(&[".fakes/*.py"], vec![])).unwrap();
        assert_eq!(named.glob_matches, set(&[".fakes/b.py"]));

        let nested = gather(dir.path(), &manifest(&["**/.claude/x/*.py"], vec![])).unwrap();
        assert_eq!(nested.glob_matches, set(&[".claude/x/c.py"]));

        let dotted = gather(dir.path(), &manifest(&[".*/fakes/*.py"], vec![])).unwrap();
        assert_eq!(
            dotted.glob_matches,
            set(&[".git/fakes/x.py", ".hid/fakes/d.py"])
        );

        let dot_slash = gather(dir.path(), &manifest(&["./tests/fakes/a.py"], vec![])).unwrap();
        assert_eq!(dot_slash.glob_matches, set(&["tests/fakes/a.py"]));
    }

    #[test]
    fn matches_under_a_root_whose_path_has_glob_characters() {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("repo[1]");
        write(&root, "tests/fakes/a.py", b"");

        let repo = gather(&root, &manifest(&["tests/fakes/*.py"], vec![])).unwrap();

        assert_eq!(repo.glob_matches, set(&["tests/fakes/a.py"]));
    }

    #[test]
    fn refuses_an_invalid_glob() {
        let dir = TempDir::new().unwrap();
        assert!(
            gather(dir.path(), &manifest(&["tests/***.py"], vec![]))
                .unwrap_err()
                .starts_with("fake_globs: ")
        );
    }

    #[test]
    fn records_which_listed_fakes_exist() {
        let dir = TempDir::new().unwrap();
        write(dir.path(), "tests/fakes/a.py", b"");
        fs::create_dir_all(dir.path().join("tests/fakes/pkg")).unwrap();

        let m = manifest(
            &[],
            vec![
                fake_verified_by("tests/fakes/a.py", &[]),
                fake_verified_by("tests/fakes/pkg", &[]),
                fake_verified_by("tests/fakes/gone.py", &[]),
            ],
        );
        let repo = gather(dir.path(), &m).unwrap();

        assert_eq!(repo.existing, set(&["tests/fakes/a.py", "tests/fakes/pkg"]));
    }

    #[test]
    fn reads_each_named_test_file_once_and_marks_missing_and_unreadable_ones() {
        let dir = TempDir::new().unwrap();
        write(
            dir.path(),
            "tests/vendor/test_a.py",
            b"def test_a(): pass\n",
        );
        write(dir.path(), "tests/vendor/test_bin.py", &[0xff, 0xfe]);
        fs::create_dir_all(dir.path().join("tests/vendor/dir.py")).unwrap();

        let m = manifest(
            &[],
            vec![fake_verified_by(
                "f",
                &[
                    "tests/vendor/test_a.py::test_a",
                    "tests/vendor/test_a.py::test_b",
                    "tests/vendor/test_bin.py::t",
                    "tests/vendor/gone.py::t",
                    "tests/vendor/dir.py::t",
                ],
            )],
        );
        let repo = gather(dir.path(), &m).unwrap();

        assert_eq!(repo.sources.len(), 4);
        assert_eq!(
            repo.sources["tests/vendor/test_a.py"],
            Source::Text("def test_a(): pass\n".into())
        );
        assert!(matches!(
            repo.sources["tests/vendor/test_bin.py"],
            Source::Unreadable(_)
        ));
        assert_eq!(repo.sources["tests/vendor/gone.py"], Source::Missing);
        assert_eq!(repo.sources["tests/vendor/dir.py"], Source::Missing);
    }
}
