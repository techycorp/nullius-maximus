//! `scripts/mise-pinned`: runs the mise every workflow's mise-action installs
//! (its version and per-platform sha256s, held equal to the workflows' here),
//! downloading the release's raw binary once into the user's cache and
//! checking its sha256 on every run. `just mise-lock` and the mise claims'
//! real tier run it. No test here downloads: `curl` and `uname` are stand-ins
//! of our own on PATH, and the cached binary is a fake that leaves a mark.

mod common;
mod workflow;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::{output_within, text, write_exec};
use workflow::{block, lines, steps};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn script() -> PathBuf {
    root().join("scripts/mise-pinned")
}

/// The script's `NAME=value` assignment, which must be there once.
fn assignment(text: &str, name: &str) -> String {
    let prefix = format!("{name}=");
    let found: Vec<&str> = text
        .lines()
        .filter_map(|l| l.strip_prefix(&prefix))
        .collect();
    assert_eq!(found.len(), 1, "{name}: {found:?}");
    found[0].trim_matches('"').to_owned()
}

/// A workflow env value `NAME: value` at two spaces, which must be there once.
fn env_value(text: &str, name: &str) -> String {
    let prefix = format!("  {name}: ");
    let found: Vec<&str> = text
        .lines()
        .filter_map(|l| l.strip_prefix(&prefix))
        .collect();
    assert_eq!(found.len(), 1, "{name}: {found:?}");
    found[0].trim_matches('"').to_owned()
}

#[test]
fn its_version_and_sums_are_the_workflows() {
    assert!(script().is_file(), "no scripts/mise-pinned");
    let own = std::fs::read_to_string(script()).unwrap();
    let version = assignment(&own, "VERSION");

    // ci.yml: the check job's mise-action version and its matrix's sum per runner.
    let ci = workflow::read("ci.yml");
    let ci_ls = lines(&ci);
    let check = block(&ci_ls, "check", 2);
    let mise = steps(&check)
        .into_iter()
        .find(|s| workflow::field(s, "uses").is_some_and(|u| u.starts_with("jdx/mise-action@")))
        .expect("a mise-action step");
    assert_eq!(workflow::field(&mise, "version"), Some(version.as_str()));
    let include = block(&block(&check, "strategy", 4), "include", 8);
    for (runner, name) in [
        ("ubuntu-24.04", "SHA256_LINUX_X64"),
        ("ubuntu-24.04-arm", "SHA256_LINUX_ARM64"),
        ("macos-latest", "SHA256_MACOS_ARM64"),
    ] {
        let at = include
            .iter()
            .position(|l| l.trim() == format!("- os: {runner}"))
            .unwrap_or_else(|| panic!("no {runner} in ci.yml's matrix"));
        let ci_sum = include[at + 1]
            .trim()
            .strip_prefix("mise_sha256: ")
            .unwrap_or_else(|| panic!("{runner}: no mise_sha256"));
        assert_eq!(assignment(&own, name), ci_sum, "{runner}");
    }

    // release.yml: the workflow env values every mise-action reads.
    let release = workflow::read("release.yml");
    assert_eq!(env_value(&release, "MISE_VERSION"), version);
    for name in [
        "SHA256_LINUX_X64",
        "SHA256_LINUX_ARM64",
        "SHA256_MACOS_ARM64",
    ] {
        assert_eq!(
            env_value(&release, &format!("MISE_{name}")),
            assignment(&own, name),
            "{name}"
        );
    }
}

/// The sha256 of `file`, by the host's own tool.
fn sha256(file: &Path) -> String {
    let tool = if Path::new("/usr/bin/sha256sum").exists() {
        vec!["sha256sum"]
    } else {
        vec!["shasum", "-a", "256"]
    };
    let out = output_within(Command::new(tool[0]).args(&tool[1..]).arg(file));
    assert!(out.status.success(), "{}", text(&out));
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .next()
        .unwrap()
        .to_owned()
}

/// A temp dir with the script (perturbed by `edit`), a cache dir and a
/// directory for stand-ins, prepended to PATH.
struct Setup {
    dir: tempfile::TempDir,
}

impl Setup {
    fn new(edit: impl Fn(String) -> String) -> Setup {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("scripts")).unwrap();
        std::fs::create_dir_all(dir.path().join("cache")).unwrap();
        std::fs::create_dir_all(dir.path().join("bin")).unwrap();
        let own = std::fs::read_to_string(script()).unwrap();
        write_exec(&dir.path().join("scripts/mise-pinned"), &edit(own));
        Setup { dir }
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn version_dir(&self) -> PathBuf {
        let own = std::fs::read_to_string(self.path().join("scripts/mise-pinned")).unwrap();
        self.path()
            .join("cache/nmax")
            .join(format!("mise-{}", assignment(&own, "VERSION")))
    }

    fn mark(&self) -> PathBuf {
        self.path().join("mark")
    }

    /// A fake mise that writes its arguments to the mark.
    fn fake_mise(&self) -> String {
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" > '{}'\n",
            self.mark().display()
        )
    }

    fn run(&self, args: &[&str]) -> Output {
        let path = format!(
            "{}:{}",
            self.path().join("bin").display(),
            std::env::var("PATH").unwrap_or_default()
        );
        output_within(
            Command::new(self.path().join("scripts/mise-pinned"))
                .args(args)
                .env("XDG_CACHE_HOME", self.path().join("cache"))
                .env("PATH", path),
        )
    }
}

/// The script with every platform's pin replaced by `sum`.
fn pinned_to(sum: &str) -> impl Fn(String) -> String + '_ {
    move |own: String| {
        own.lines()
            .map(|l| match l.split_once('=') {
                Some((name, _)) if name.starts_with("SHA256_") => format!("{name}={sum}"),
                _ => l.to_owned(),
            })
            .collect::<Vec<_>>()
            .join("\n")
            + "\n"
    }
}

#[test]
fn a_cached_binary_with_another_sha256_is_refused_and_not_run() {
    let s = Setup::new(|t| t);
    let bin = s.version_dir().join("mise");
    write_exec(&bin, &s.fake_mise());
    let out = s.run(&["--version"]);
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("sha256"), "{stderr}");
    assert!(stderr.contains(&bin.display().to_string()), "{stderr}");
    assert!(!s.mark().exists(), "the fake ran");
    // Kept as evidence, not deleted.
    assert!(bin.exists());
}

/// The control: the same fake, pinned, runs with the arguments passed through.
#[test]
fn a_cached_binary_with_the_pinned_sha256_runs() {
    let probe = Setup::new(|t| t);
    let fake = probe.path().join("fake");
    write_exec(&fake, &probe.fake_mise());
    let sum = sha256(&fake);
    let s = Setup::new(pinned_to(&sum));
    write_exec(&s.version_dir().join("mise"), &probe.fake_mise());
    let out = s.run(&["lock", "--platform", "linux-x64"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert_eq!(
        std::fs::read_to_string(probe.mark()).unwrap(),
        "lock --platform linux-x64\n"
    );
}

/// A curl stand-in that logs its arguments and copies `body` to its `-o` file.
fn fake_curl(s: &Setup, body: &str) {
    let log = s.path().join("curl.log");
    let served = s.path().join("served");
    std::fs::write(&served, body).unwrap();
    let script = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{log}'\nout=\nwhile [ $# -gt 0 ]; do\n  if [ \"$1\" = -o ]; then out=$2; shift; fi\n  shift\ndone\ncp '{served}' \"$out\"\n",
        log = log.display(),
        served = served.display()
    );
    write_exec(&s.path().join("bin/curl"), &script);
}

/// A download whose sha256 isn't the pin is refused: nothing is installed or run.
#[test]
fn a_download_with_another_sha256_is_refused() {
    let s = Setup::new(|t| t);
    fake_curl(&s, &s.fake_mise());
    let out = s.run(&["--version"]);
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("sha256"),
        "{}",
        text(&out)
    );
    assert!(!s.version_dir().join("mise").exists());
    assert!(!s.mark().exists(), "the download ran");
}

/// A pinned download is installed, run, and replaces older pinned versions;
/// it is fetched from the release's raw binary for this platform.
#[test]
fn a_pinned_download_is_installed_run_and_replaces_older_versions() {
    let probe = Setup::new(|t| t);
    let body = probe.fake_mise();
    let fake = probe.path().join("fake");
    std::fs::write(&fake, &body).unwrap();
    let sum = sha256(&fake);
    let s = Setup::new(pinned_to(&sum));
    let old = s.path().join("cache/nmax/mise-2000.1.1");
    write_exec(&old.join("mise"), "#!/bin/sh\n");
    fake_curl(&s, &body);
    let out = s.run(&["--version"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert_eq!(
        std::fs::read_to_string(probe.mark()).unwrap(),
        "--version\n"
    );
    assert!(s.version_dir().join("mise").is_file());
    assert!(!old.exists(), "the older version is still cached");
    let log = std::fs::read_to_string(s.path().join("curl.log")).unwrap();
    let own = std::fs::read_to_string(script()).unwrap();
    let v = assignment(&own, "VERSION");
    let platform = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => "macos-arm64",
        ("linux", "x86_64") => "linux-x64",
        ("linux", "aarch64") => "linux-arm64",
        other => panic!("no pin for {other:?}"),
    };
    assert!(
        log.contains(&format!(
            "https://github.com/jdx/mise/releases/download/v{v}/mise-v{v}-{platform}"
        )),
        "{log}"
    );
}

/// Installing removes only older version directories: a sibling that isn't
/// mise's, a plain file and symlinks (one named like a version) stay, and
/// what a link points to is untouched.
#[test]
fn installing_removes_nothing_but_older_version_directories() {
    let probe = Setup::new(|t| t);
    let body = probe.fake_mise();
    let fake = probe.path().join("fake");
    std::fs::write(&fake, &body).unwrap();
    let s = Setup::new(pinned_to(&sha256(&fake)));
    let cache = s.path().join("cache/nmax");
    let outside = s.path().join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("keep"), "kept\n").unwrap();
    std::fs::create_dir_all(cache.join("other")).unwrap();
    std::fs::write(cache.join("other/keep"), "kept\n").unwrap();
    std::fs::write(cache.join("mise-x"), "kept\n").unwrap();
    std::os::unix::fs::symlink(&outside, cache.join("mise-link")).unwrap();
    std::os::unix::fs::symlink(&outside, cache.join("mise-1999.0.0")).unwrap();
    fake_curl(&s, &body);
    let out = s.run(&["--version"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(s.version_dir().join("mise").is_file());
    for file in [cache.join("other/keep"), cache.join("mise-x")] {
        assert_eq!(kept(&file), Some("kept\n".to_owned()), "{}", file.display());
    }
    for link in ["mise-link", "mise-1999.0.0"] {
        let meta = std::fs::symlink_metadata(cache.join(link));
        assert!(
            meta.is_ok_and(|m| m.file_type().is_symlink()),
            "{link} is gone or no longer a symlink"
        );
    }
    assert_eq!(kept(&outside.join("keep")), Some("kept\n".to_owned()));
}

/// The file's text, or None when it is gone.
fn kept(file: &Path) -> Option<String> {
    std::fs::read_to_string(file).ok()
}

#[test]
fn an_unknown_platform_is_refused() {
    let s = Setup::new(|t| t);
    write_exec(
        &s.path().join("bin/uname"),
        "#!/bin/sh\ncase $1 in -s) echo FreeBSD ;; *) echo amd64 ;; esac\n",
    );
    fake_curl(&s, "x");
    let out = s.run(&["--version"]);
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("FreeBSD amd64"),
        "{}",
        text(&out)
    );
    assert!(!s.path().join("curl.log").exists(), "it downloaded");
}
