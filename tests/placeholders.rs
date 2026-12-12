//! `scripts/release/placeholders` (docs/releasing.md, step 1): the 0.0.0
//! placeholder crates and npm packages that create the names before CI
//! publishes 0.6.0. `build` writes them; `publish` runs each one's publish
//! command through `scripts/release/publish-if-missing`.
//!
//! No test publishes anything. `publish` runs against stand-in `cargo` and
//! `npm` programs first on PATH, which record their arguments, with the
//! registry check pointed at a local stub through `NMAX_RELEASE_TEST_BASE`;
//! HOME, CARGO_HOME and npm's user config point at empty temp dirs, so even a
//! real `cargo` or `npm` found by mistake would hold no credentials. The
//! dry-run test is the refusals' positive control: the same setup, allowed,
//! runs every command.

mod common;

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::Duration;

use common::{bounded_output, text};

const REPO: &str = "https://github.com/techycorp/nullius-maximus";
const DESCRIPTION: &str = "Reserved for nmax (https://github.com/techycorp/nullius-maximus); its releases are published from CI.";
const REFUSAL_CI: &str = "placeholders: refusing to publish under GitHub Actions (GITHUB_ACTIONS is set); placeholders are published by hand, once";

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn script() -> PathBuf {
    root().join("scripts/release/placeholders")
}

/// The crate and npm names release/expected.txt lists, in its order.
fn names() -> (Vec<String>, Vec<String>) {
    let expected = std::fs::read_to_string(root().join("release/expected.txt")).unwrap();
    let (mut crates, mut npm) = (Vec::new(), Vec::new());
    for line in expected.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        match fields.as_slice() {
            ["crates", name, ..] => crates.push((*name).to_owned()),
            ["npm", name, ..] => npm.push((*name).to_owned()),
            _ => {}
        }
    }
    assert_eq!(crates.len(), 7, "release/expected.txt lists 7 crates");
    assert_eq!(npm.len(), 4, "release/expected.txt lists 4 npm packages");
    (crates, npm)
}

/// The directory an npm package's placeholder is written to: its name
/// without the scope.
fn npm_dir(name: &str) -> &str {
    name.rsplit('/').next().unwrap()
}

fn readme(name: &str) -> String {
    format!(
        "# {name}\n\nThis name is reserved for nmax ({REPO}). Version 0.0.0 holds no code; nmax's releases are \
         published from its CI, starting at 0.6.0.\n"
    )
}

fn cargo_toml(name: &str) -> String {
    format!(
        "[package]\nname = \"{name}\"\nversion = \"0.0.0\"\nedition = \"2024\"\nlicense = \"MIT\"\n\
         description = \"{DESCRIPTION}\"\nrepository = \"{REPO}\"\nreadme = \"README.md\"\n\
         include = [\"Cargo.toml\", \"README.md\", \"LICENSE\", \"src/lib.rs\"]\n\n[workspace]\n"
    )
}

fn package_json(name: &str) -> String {
    format!(
        "{{\n  \"name\": \"{name}\",\n  \"version\": \"0.0.0\",\n  \"description\": \"{DESCRIPTION}\",\n  \
         \"license\": \"MIT\",\n  \"repository\": {{\n    \"type\": \"git\",\n    \
         \"url\": \"git+https://github.com/techycorp/nullius-maximus.git\"\n  }},\n  \"files\": [\n    \
         \"README.md\",\n    \"LICENSE\"\n  ]\n}}\n"
    )
}

const LIB_RS: &str = "//! Reserved for nmax; this version holds no code.\n";

/// Every file under `dir`, as sorted paths relative to it.
fn files(dir: &Path) -> Vec<String> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(base, &path, out);
            } else {
                out.push(
                    path.strip_prefix(base)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                );
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

fn run(mut cmd: Command) -> Output {
    let child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    bounded_output(child, Duration::from_secs(60))
}

fn build(out: &Path) {
    let mut cmd = Command::new(script());
    cmd.arg("build").arg(out);
    let o = run(cmd);
    assert!(o.status.success(), "build failed: {}", text(&o));
}

/// A registry that answers 200 for a path containing any of `published`, 404
/// for everything else.
fn stub_registry(published: &'static [&'static str]) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            if reader.read_line(&mut line).is_err() {
                continue;
            }
            loop {
                let mut header = String::new();
                if reader.read_line(&mut header).unwrap_or(0) == 0 || header == "\r\n" {
                    break;
                }
            }
            let target = line.split(' ').nth(1).unwrap_or("");
            let found = published.iter().any(|p| target.contains(p));
            let (status, body) = if found {
                ("200 OK", "{}")
            } else {
                ("404 Not Found", "{}")
            };
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    base
}

/// A setup for `publish`: stand-in `cargo` and `npm` that append their
/// arguments to `log`, first on PATH; empty HOME, CARGO_HOME and npm config.
struct Sandbox {
    _dir: tempfile::TempDir,
    bin: PathBuf,
    home: PathBuf,
    log: PathBuf,
}

impl Sandbox {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("bin");
        let home = dir.path().join("home");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(&home).unwrap();
        let log = dir.path().join("commands.log");
        for program in ["cargo", "npm"] {
            let path = bin.join(program);
            std::fs::write(
                &path,
                format!(
                    "#!/bin/sh\nprintf '%s\\n' \"{program} $*\" >> '{}'\n",
                    log.display()
                ),
            )
            .unwrap();
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        Sandbox {
            _dir: dir,
            bin,
            home,
            log,
        }
    }

    fn publish(
        &self,
        out: &Path,
        extra: &[&str],
        registry: &str,
        github_actions: Option<&str>,
    ) -> Output {
        let path = format!("{}:{}", self.bin.display(), std::env::var("PATH").unwrap());
        let npmrc = self.home.join(".npmrc");
        std::fs::write(&npmrc, "").unwrap();
        let mut cmd = Command::new(script());
        cmd.arg("publish")
            .arg(out)
            .args(extra)
            .env("PATH", path)
            .env("HOME", &self.home)
            .env("CARGO_HOME", self.home.join(".cargo"))
            .env("npm_config_userconfig", &npmrc)
            .env("NMAX_RELEASE_TEST_BASE", registry);
        match github_actions {
            Some(v) => cmd.env("GITHUB_ACTIONS", v),
            None => cmd.env_remove("GITHUB_ACTIONS"),
        };
        run(cmd)
    }

    /// The commands the stand-ins ran, one per line; empty when none ran.
    fn commands(&self) -> Vec<String> {
        std::fs::read_to_string(&self.log)
            .map(|s| s.lines().map(str::to_owned).collect())
            .unwrap_or_default()
    }
}

fn expected_commands(out: &Path, dry_run: bool) -> Vec<String> {
    let (crates, npm) = names();
    let flag = if dry_run { " --dry-run" } else { "" };
    let mut commands: Vec<String> = crates
        .iter()
        .map(|c| {
            format!(
                "cargo publish --registry crates-io --manifest-path {}{flag}",
                out.join("crates").join(c).join("Cargo.toml").display()
            )
        })
        .collect();
    commands.extend(npm.iter().map(|n| {
        format!(
            "npm publish {} --access public --registry https://registry.npmjs.org/ --ignore-scripts{flag}",
            out.join("npm").join(npm_dir(n)).display()
        )
    }));
    commands
}

#[test]
fn build_writes_exactly_the_placeholder_files() {
    let out = tempfile::tempdir().unwrap();
    build(out.path());
    let (crates, npm) = names();
    let license = std::fs::read(root().join("LICENSE")).unwrap();

    let mut want: Vec<String> = Vec::new();
    for c in &crates {
        for f in ["Cargo.toml", "README.md", "LICENSE", "src/lib.rs"] {
            want.push(format!("crates/{c}/{f}"));
        }
    }
    for n in &npm {
        for f in ["package.json", "README.md", "LICENSE"] {
            want.push(format!("npm/{}/{f}", npm_dir(n)));
        }
    }
    want.sort();
    assert_eq!(files(out.path()), want);

    for c in &crates {
        let dir = out.path().join("crates").join(c);
        assert_eq!(
            std::fs::read_to_string(dir.join("Cargo.toml")).unwrap(),
            cargo_toml(c),
            "{c}/Cargo.toml"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("README.md")).unwrap(),
            readme(c),
            "{c}/README.md"
        );
        assert_eq!(
            std::fs::read(dir.join("LICENSE")).unwrap(),
            license,
            "{c}/LICENSE"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("src/lib.rs")).unwrap(),
            LIB_RS,
            "{c}/src/lib.rs"
        );
    }
    for n in &npm {
        let dir = out.path().join("npm").join(npm_dir(n));
        assert_eq!(
            std::fs::read_to_string(dir.join("package.json")).unwrap(),
            package_json(n),
            "{n} package.json"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("README.md")).unwrap(),
            readme(n),
            "{n} README.md"
        );
        assert_eq!(
            std::fs::read(dir.join("LICENSE")).unwrap(),
            license,
            "{n} LICENSE"
        );
    }
}

#[test]
fn publish_dry_run_runs_every_dry_run_command() {
    let out = tempfile::tempdir().unwrap();
    build(out.path());
    let sandbox = Sandbox::new();
    let o = sandbox.publish(out.path(), &["--dry-run"], &stub_registry(&[]), None);
    assert!(o.status.success(), "{}", text(&o));
    assert_eq!(sandbox.commands(), expected_commands(out.path(), true));
}

#[test]
fn publish_runs_every_real_command_without_dry_run() {
    let out = tempfile::tempdir().unwrap();
    build(out.path());
    let sandbox = Sandbox::new();
    let o = sandbox.publish(out.path(), &[], &stub_registry(&[]), None);
    assert!(o.status.success(), "{}", text(&o));
    assert_eq!(sandbox.commands(), expected_commands(out.path(), false));
}

#[test]
fn publish_skips_a_name_already_published() {
    let out = tempfile::tempdir().unwrap();
    build(out.path());
    let sandbox = Sandbox::new();
    let o = sandbox.publish(
        out.path(),
        &["--dry-run"],
        &stub_registry(&["/crates/nmax-html/"]),
        None,
    );
    assert!(o.status.success(), "{}", text(&o));
    let want: Vec<String> = expected_commands(out.path(), true)
        .into_iter()
        .filter(|c| !c.contains("/crates/nmax-html/"))
        .collect();
    assert_eq!(want.len(), 10);
    assert_eq!(sandbox.commands(), want);
    assert!(
        text(&o).contains("nmax-html 0.0.0 is already on crates"),
        "{}",
        text(&o)
    );
}

#[test]
fn publish_refuses_under_github_actions_set_to_any_value() {
    for value in ["true", ""] {
        let out = tempfile::tempdir().unwrap();
        build(out.path());
        let sandbox = Sandbox::new();
        let o = sandbox.publish(out.path(), &["--dry-run"], &stub_registry(&[]), Some(value));
        assert!(
            !o.status.success(),
            "GITHUB_ACTIONS={value:?}: {}",
            text(&o)
        );
        assert!(
            text(&o).contains(REFUSAL_CI),
            "GITHUB_ACTIONS={value:?}: {}",
            text(&o)
        );
        assert_eq!(
            sandbox.commands(),
            Vec::<String>::new(),
            "GITHUB_ACTIONS={value:?}"
        );
    }
}

#[test]
fn publish_refuses_a_crate_whose_version_is_not_0_0_0() {
    let out = tempfile::tempdir().unwrap();
    build(out.path());
    let manifest = out.path().join("crates/nmax/Cargo.toml");
    let edited = std::fs::read_to_string(&manifest)
        .unwrap()
        .replace("version = \"0.0.0\"", "version = \"0.6.0\"");
    std::fs::write(&manifest, edited).unwrap();
    let sandbox = Sandbox::new();
    let o = sandbox.publish(out.path(), &["--dry-run"], &stub_registry(&[]), None);
    assert!(!o.status.success(), "{}", text(&o));
    assert!(
        text(&o).contains(&format!(
            "placeholders: {} has version 0.6.0; placeholders are 0.0.0 only",
            manifest.display()
        )),
        "{}",
        text(&o)
    );
    assert_eq!(sandbox.commands(), Vec::<String>::new());
}

#[test]
fn publish_refuses_an_npm_package_whose_version_is_not_0_0_0() {
    let out = tempfile::tempdir().unwrap();
    build(out.path());
    let manifest = out.path().join("npm/nmax/package.json");
    let edited = std::fs::read_to_string(&manifest)
        .unwrap()
        .replace("\"version\": \"0.0.0\"", "\"version\": \"0.6.0\"");
    std::fs::write(&manifest, edited).unwrap();
    let sandbox = Sandbox::new();
    let o = sandbox.publish(out.path(), &["--dry-run"], &stub_registry(&[]), None);
    assert!(!o.status.success(), "{}", text(&o));
    assert!(
        text(&o).contains(&format!(
            "placeholders: {} has version 0.6.0; placeholders are 0.0.0 only",
            manifest.display()
        )),
        "{}",
        text(&o)
    );
    assert_eq!(sandbox.commands(), Vec::<String>::new());
}

#[test]
fn publish_refuses_a_directory_missing_a_placeholder() {
    let out = tempfile::tempdir().unwrap();
    build(out.path());
    std::fs::remove_dir_all(out.path().join("crates/nmax-fetch")).unwrap();
    let sandbox = Sandbox::new();
    let o = sandbox.publish(out.path(), &["--dry-run"], &stub_registry(&[]), None);
    assert!(!o.status.success(), "{}", text(&o));
    let missing = out.path().join("crates/nmax-fetch/Cargo.toml");
    assert!(
        text(&o).contains(&format!(
            "placeholders: no {}; run `placeholders build` first",
            missing.display()
        )),
        "{}",
        text(&o)
    );
    assert_eq!(sandbox.commands(), Vec::<String>::new());
}

/// `just --show <recipe>`'s body.
fn recipe(name: &str) -> String {
    let o = Command::new("just")
        .arg("--show")
        .arg(name)
        .current_dir(root())
        .output()
        .unwrap();
    assert!(o.status.success(), "just --show {name}: {}", text(&o));
    String::from_utf8(o.stdout).unwrap()
}

#[test]
fn the_dry_run_recipe_builds_then_publishes_with_dry_run() {
    let body = recipe("placeholders-dry-run");
    let build_at = body
        .find("scripts/release/placeholders build \"$out\"")
        .expect(&body);
    let publish_at = body
        .find("scripts/release/placeholders publish \"$out\" --dry-run")
        .expect(&body);
    assert!(build_at < publish_at, "{body}");
}

#[test]
fn the_publish_recipe_builds_then_publishes_without_dry_run() {
    let body = recipe("placeholders-publish");
    let build_at = body
        .find("scripts/release/placeholders build \"$out\"")
        .expect(&body);
    let publish_at = body
        .find("scripts/release/placeholders publish \"$out\"")
        .expect(&body);
    assert!(build_at < publish_at, "{body}");
    assert!(!body.contains("--dry-run"), "{body}");
}
