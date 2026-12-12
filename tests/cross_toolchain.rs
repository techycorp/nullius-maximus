//! scripts/release/fetch-cross-toolchain (P2's plan, 1a; A27): fetches napi's
//! cross toolchain tarball, checks its sha512 against release/toolchains.txt,
//! and only then unpacks it where `napi build --use-napi-cross` reuses it
//! instead of downloading its own, `~/.napi-rs/cross-toolchain/<version>/<triple>`
//! holding `package.json`. Tested against a local registry serving a
//! tarball built here, shaped like the real one (`package/<triple>.tar.xz`).

mod common;

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};

use common::{output_within, text};

const X64_PATH: &str =
    "/@napi-rs/cross-toolchain-x64-target-x86_64/-/cross-toolchain-x64-target-x86_64-1.0.5.tgz";
const ARM64_PATH: &str = "/@napi-rs/cross-toolchain-arm64-target-aarch64/-/cross-toolchain-arm64-target-aarch64-1.0.5.tgz";

/// A registry answering every path with `body`, recording the paths asked.
struct Stub {
    base: String,
    seen: Arc<Mutex<Vec<String>>>,
}

impl Stub {
    fn serving(body: Vec<u8>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let seen: Arc<Mutex<Vec<String>>> = Arc::default();
        let log = Arc::clone(&seen);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    continue;
                }
                log.lock()
                    .unwrap()
                    .push(line.split(' ').nth(1).unwrap_or("").to_owned());
                loop {
                    let mut header = String::new();
                    if reader.read_line(&mut header).unwrap_or(0) == 0 || header == "\r\n" {
                        break;
                    }
                }
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(&body);
                let _ = stream.flush();
            }
        });
        Self { base, seen }
    }

    fn seen(&self) -> Vec<String> {
        self.seen.lock().unwrap().clone()
    }
}

fn run(cmd: &mut Command) -> Output {
    let out = output_within(cmd);
    assert!(out.status.success(), "{}", text(&out));
    out
}

/// A tarball shaped like @napi-rs/cross-toolchain-*-target-*: its
/// `package/<triple>.tar.xz` holds `./package.json` and a gcc.
fn tarball(dir: &Path, triple: &str) -> Vec<u8> {
    let tree = dir.join("tree");
    std::fs::create_dir_all(tree.join("bin")).unwrap();
    std::fs::write(tree.join("package.json"), "{\"name\":\"verified\"}\n").unwrap();
    std::fs::write(tree.join(format!("bin/{triple}-gcc")), "gcc\n").unwrap();
    let package = dir.join("package");
    std::fs::create_dir_all(&package).unwrap();
    run(Command::new("tar")
        .arg("-cJf")
        .arg(package.join(format!("{triple}.tar.xz")))
        .arg("-C")
        .arg(&tree)
        .arg("."));
    let tgz = dir.join("t.tgz");
    run(Command::new("tar")
        .arg("-czf")
        .arg(&tgz)
        .arg("-C")
        .arg(dir)
        .arg("package"));
    std::fs::read(tgz).unwrap()
}

/// `sha512-<base64>`, npm's integrity form, by openssl.
fn integrity(bytes: &[u8], dir: &Path) -> String {
    let file = dir.join("hashed");
    std::fs::write(&file, bytes).unwrap();
    let out = run(Command::new("sh")
        .arg("-c")
        .arg("openssl dgst -sha512 -binary \"$1\" | base64 | tr -d '\\n'")
        .arg("sh")
        .arg(&file));
    format!("sha512-{}", String::from_utf8(out.stdout).unwrap())
}

struct Setup {
    dir: tempfile::TempDir,
    stub: Stub,
    list: PathBuf,
    cli: PathBuf,
    home: PathBuf,
}

/// A registry serving a toolchain tarball for `triple`, a list vendoring
/// `vendored` (or the tarball's own sha512) for `package`@`listed`, and the
/// CLI's cross-toolchain at 1.0.5.
fn setup(triple: &str, package: &str, listed: &str, vendored: Option<&str>) -> Setup {
    let dir = tempfile::tempdir().unwrap();
    let bytes = tarball(&dir.path().join("build"), triple);
    let sha = vendored
        .map(str::to_owned)
        .unwrap_or_else(|| integrity(&bytes, dir.path()));
    let list = dir.path().join("toolchains.txt");
    std::fs::write(&list, format!("# comment\n{package} {listed} {sha}\n")).unwrap();
    let cli = dir.path().join("cross-toolchain-package.json");
    std::fs::write(
        &cli,
        "{\"name\":\"@napi-rs/cross-toolchain\",\"version\":\"1.0.5\"}\n",
    )
    .unwrap();
    let home = dir.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    Setup {
        stub: Stub::serving(bytes),
        dir,
        list,
        cli,
        home,
    }
}

fn fetch(s: &Setup, triple: &str, arch: &str) -> Output {
    output_within(
        Command::new(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/release/fetch-cross-toolchain"),
        )
        .args([triple, "--arch", arch])
        .arg("--home")
        .arg(&s.home)
        .arg("--list")
        .arg(&s.list)
        .arg("--cli-toolchain")
        .arg(&s.cli)
        .env("NMAX_RELEASE_TEST_BASE", &s.stub.base)
        .env_remove("GITHUB_ACTIONS"),
    )
}

fn toolchain(s: &Setup, triple: &str) -> PathBuf {
    s.home.join(".napi-rs/cross-toolchain/1.0.5").join(triple)
}

#[test]
fn a_matching_sha512_unpacks_the_toolchain_where_napi_reuses_it() {
    let triple = "x86_64-unknown-linux-gnu";
    let s = setup(
        triple,
        "@napi-rs/cross-toolchain-x64-target-x86_64",
        "1.0.5",
        None,
    );
    let out = fetch(&s, triple, "x64");
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert_eq!(s.stub.seen(), [X64_PATH]);
    let dir = toolchain(&s, triple);
    assert_eq!(
        std::fs::read_to_string(dir.join("package.json")).unwrap(),
        "{\"name\":\"verified\"}\n"
    );
    assert!(dir.join(format!("bin/{triple}-gcc")).is_file());
    assert!(
        String::from_utf8_lossy(&out.stdout)
            .contains("@napi-rs/cross-toolchain-x64-target-x86_64@1.0.5 verified"),
        "{}",
        text(&out)
    );
}

#[test]
fn an_arm64_runner_fetches_the_arm64_hosted_aarch64_toolchain() {
    let triple = "aarch64-unknown-linux-gnu";
    let s = setup(
        triple,
        "@napi-rs/cross-toolchain-arm64-target-aarch64",
        "1.0.5",
        None,
    );
    let out = fetch(&s, triple, "arm64");
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert_eq!(s.stub.seen(), [ARM64_PATH]);
    assert!(toolchain(&s, triple).join("package.json").is_file());
}

#[test]
fn a_stale_toolchain_napi_would_reuse_is_replaced_by_the_verified_one() {
    let triple = "x86_64-unknown-linux-gnu";
    let s = setup(
        triple,
        "@napi-rs/cross-toolchain-x64-target-x86_64",
        "1.0.5",
        None,
    );
    let dir = toolchain(&s, triple);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("package.json"), "stale\n").unwrap();
    std::fs::write(dir.join("planted"), "x\n").unwrap();
    let out = fetch(&s, triple, "x64");
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert_eq!(
        std::fs::read_to_string(dir.join("package.json")).unwrap(),
        "{\"name\":\"verified\"}\n"
    );
    assert!(!dir.join("planted").exists());
}

#[test]
fn a_mismatched_sha512_fails_and_unpacks_nothing() {
    let triple = "x86_64-unknown-linux-gnu";
    let wrong = "sha512-AAAA";
    let s = setup(
        triple,
        "@napi-rs/cross-toolchain-x64-target-x86_64",
        "1.0.5",
        Some(wrong),
    );
    let out = fetch(&s, triple, "x64");
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains(
            "@napi-rs/cross-toolchain-x64-target-x86_64@1.0.5: the fetched tarball's sha512 is sha512-"
        ) && stderr.contains(&format!(", not the vendored {wrong}; nothing unpacked")),
        "{stderr}"
    );
    assert!(!toolchain(&s, triple).join("package.json").exists());
}

#[test]
fn a_toolchain_with_no_vendored_sha512_fails_before_fetching() {
    let triple = "x86_64-unknown-linux-gnu";
    let s = setup(
        triple,
        "@napi-rs/cross-toolchain-x64-target-x86_64",
        "1.0.4",
        None,
    );
    let out = fetch(&s, triple, "x64");
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    let wanted = format!(
        "{} has no sha512 for @napi-rs/cross-toolchain-x64-target-x86_64@1.0.5",
        s.list.display()
    );
    assert!(text(&out).contains(&wanted), "{}", text(&out));
    assert!(s.stub.seen().is_empty(), "{:?}", s.stub.seen());
    assert!(!toolchain(&s, triple).join("package.json").exists());
    drop(s.dir);
}

#[test]
fn the_repo_vendors_both_release_toolchains_at_the_clis_version() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let list = std::fs::read_to_string(root.join("release/toolchains.txt")).unwrap_or_default();
    let lock = std::fs::read_to_string(root.join("bindings/node/bun.lock")).unwrap();
    let version = lock
        .split("\"@napi-rs/cross-toolchain\": [\"@napi-rs/cross-toolchain@")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("bun.lock pins @napi-rs/cross-toolchain");
    for package in [
        "@napi-rs/cross-toolchain-x64-target-x86_64",
        "@napi-rs/cross-toolchain-arm64-target-aarch64",
    ] {
        let entry = list
            .lines()
            .find(|l| l.starts_with(&format!("{package} {version} ")))
            .unwrap_or_else(|| panic!("release/toolchains.txt has no {package} {version}"));
        let sha = entry.split(' ').nth(2).unwrap();
        assert!(sha.starts_with("sha512-") && sha.len() == 7 + 88, "{entry}");
    }
}
