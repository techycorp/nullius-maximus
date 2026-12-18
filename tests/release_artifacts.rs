//! `scripts/release/artifact-check` and `scripts/release/verify-served`
//! (P2's plan, 2.8), on fixture artifacts.
//!
//! The fixtures are the 18 artifacts release/expected.txt lists, each built
//! from the repo's committed file lists, LICENSE and notices, by writers
//! other than the reader: bsdtar (a .crate in GNU format, as cargo writes,
//! and an npm .tgz in ustar), Info-ZIP's zip (a deflated .whl) and RubyGems'
//! own Gem::Package (a .gem holding data.tar.gz). Their native libraries are
//! Mach-O dylibs from cc (macOS 11.0) and ELF files from
//! bindings/ruby/spec/support/elf_fixture.rb, each holding the commit and a
//! remapped source path (REMAPPED), as scripts/remap-rustflags leaves them. The
//! good set passing is the control for every refusal: each refusal test
//! changes one artifact of it.
//!
//! macOS only: artifact-check reads Mach-O with otool and lipo, as the
//! release runs it on macos-latest. The real artifacts' bytes are not checked
//! here; the release workflow's dry run (P2 part 7c) is to check them.

#![cfg(target_os = "macos")]

mod common;

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use common::{output_within, write_exec};
use serde_json::{Value, json};

const VERSION: &str = "0.6.0";
const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
const OTHER: &str = "fedcba9876543210fedcba9876543210fedcba98";
const X86_64: u16 = 62;
const AARCH64: u16 = 183;
const LIBS: &[&str] = &["libc.so.6", "libm.so.6", "libgcc_s.so.1"];
const GLIBC_2_17: &[&str] = &["GLIBC_2.2.5", "GLIBC_2.17"];
const GLIBC_2_28: &[&str] = &["GLIBC_2.17", "GLIBC_2.28"];
// A source path as the native builds remap it; path-check --expect-remapped
// needs one in each native library.
const REMAPPED: &str = "/nmax/crates/nmax-core/src/lib.rs";
const PLATFORM_KEYS: [&str; 3] = ["darwin-arm64", "linux-arm64-gnu", "linux-x64-gnu"];
// A crate's sources may hold a fixture's home and cargo paths (as
// crates/nmax-core/src/quote/own.rs does): text members are scanned for the
// build roots only.
const CRATE_SOURCE: &str =
    "// file:///home/me/.cargo/registry/src/index.crates.io-0/x-1.0.0/src/lib.rs\n";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn repo(rel: &str) -> Vec<u8> {
    std::fs::read(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn repo_text(rel: &str) -> String {
    String::from_utf8(repo(rel)).unwrap()
}

fn lines(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(str::to_string)
        .collect()
}

fn fresh(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("release-artifacts-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn scratch() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    fresh(&format!("scratch-{}", NEXT.fetch_add(1, Ordering::SeqCst)))
}

fn run(cmd: &mut Command) -> Output {
    let out = output_within(cmd);
    assert!(
        out.status.success(),
        "{cmd:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    out
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

/// One line of release/expected.txt, with the file name the release gives it.
#[derive(Clone, Debug)]
struct Entry {
    registry: String,
    name: String,
    key: Option<String>,
    file: String,
}

fn entries() -> Vec<Entry> {
    lines(&repo_text("release/expected.txt").replace("{version}", VERSION))
        .iter()
        .map(|line| {
            let f: Vec<&str> = line.split_whitespace().collect();
            let (registry, name, key) = (f[0], f[1], f.get(3).map(|k| k.to_string()));
            let file = match (registry, key.as_deref()) {
                ("crates", _) => format!("{name}-{VERSION}.crate"),
                ("npm", _) => format!(
                    "{}-{VERSION}.tgz",
                    name.trim_start_matches('@').replace('/', "-")
                ),
                ("pypi", Some(wheel)) => wheel.to_string(),
                ("rubygems", Some("ruby")) => format!("{name}-{VERSION}.gem"),
                ("rubygems", Some(platform)) => format!("{name}-{VERSION}-{platform}.gem"),
                _ => panic!("expected.txt: {line}"),
            };
            Entry {
                registry: registry.into(),
                name: name.into(),
                key,
                file,
            }
        })
        .collect()
}

fn entry(file: &str) -> Entry {
    entries()
        .into_iter()
        .find(|e| e.file == file)
        .unwrap_or_else(|| panic!("expected.txt lists no {file}"))
}

type Stage = BTreeMap<String, Vec<u8>>;

fn memo(key: String, make: impl FnOnce() -> Vec<u8>) -> Vec<u8> {
    static MEMO: OnceLock<Mutex<HashMap<String, Vec<u8>>>> = OnceLock::new();
    let memo = MEMO.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(bytes) = memo.lock().unwrap().get(&key) {
        return bytes.clone();
    }
    let bytes = make();
    memo.lock().unwrap().insert(key, bytes.clone());
    bytes
}

/// An ELF library for `machine` linking `needed`, needing `glibc` from
/// libc.so.6, followed by `holds` as the commit compiled in and REMAPPED.
fn elf(machine: u16, needed: &[&str], glibc: &[&str], holds: &str) -> Vec<u8> {
    let mut bytes = elf_unremapped(machine, needed, glibc, holds);
    bytes.extend_from_slice(format!("{REMAPPED}\0").as_bytes());
    bytes
}

/// `elf` without REMAPPED.
fn elf_unremapped(machine: u16, needed: &[&str], glibc: &[&str], holds: &str) -> Vec<u8> {
    memo(
        format!("elf {machine} {needed:?} {glibc:?} {holds}"),
        || {
            let out = scratch().join("lib.so");
            run(Command::new("ruby")
                .arg("-e")
                .arg(
                    r#"require ARGV[0]
File.binwrite(ARGV[1], ElfFixture.bytes(needed: ARGV[2].split(","),
                                         versions: { "libc.so.6" => ARGV[3].split(",") },
                                         machine: Integer(ARGV[4])))"#,
                )
                .arg(root().join("bindings/ruby/spec/support/elf_fixture.rb"))
                .arg(&out)
                .arg(needed.join(","))
                .arg(glibc.join(","))
                .arg(machine.to_string()));
            let mut bytes = std::fs::read(&out).unwrap();
            bytes.extend_from_slice(format!("\0{holds}\0").as_bytes());
            bytes
        },
    )
}

/// An arm64 Mach-O dylib for macOS `minos` and on, holding `holds` as the
/// commit, and REMAPPED.
fn macho(minos: &str, holds: &str) -> Vec<u8> {
    macho_for("arm64", minos, holds)
}

/// `macho` for the architecture `arch`.
fn macho_for(arch: &str, minos: &str, holds: &str) -> Vec<u8> {
    memo(format!("macho {arch} {minos} {holds}"), || {
        let dir = scratch();
        let src = dir.join("x.c");
        std::fs::write(
            &src,
            format!(
                "__attribute__((used)) const char nmax_commit[] = \"{holds}\";\n\
                 __attribute__((used)) const char nmax_source[] = \"{REMAPPED}\";\n"
            ),
        )
        .unwrap();
        run(Command::new("cc")
            .arg("-dynamiclib")
            .args(["-arch", arch])
            .arg(format!("-mmacosx-version-min={minos}"))
            .arg("-Wl,-install_name,@rpath/nmax.dylib")
            .arg("-o")
            .arg(dir.join("x.dylib"))
            .arg(&src));
        std::fs::read(dir.join("x.dylib")).unwrap()
    })
}

fn node_native(key: &str) -> Vec<u8> {
    match key {
        "darwin-arm64" => macho("11.0", COMMIT),
        "linux-x64-gnu" => elf(X86_64, LIBS, GLIBC_2_17, COMMIT),
        "linux-arm64-gnu" => elf(AARCH64, LIBS, GLIBC_2_17, COMMIT),
        _ => panic!("{key}"),
    }
}

fn wheel_native(platform: &str) -> Vec<u8> {
    match platform {
        "macosx_11_0_arm64" => macho("11.0", COMMIT),
        "manylinux_2_28_x86_64" => elf(X86_64, LIBS, GLIBC_2_28, COMMIT),
        "manylinux_2_28_aarch64" => elf(AARCH64, LIBS, GLIBC_2_28, COMMIT),
        _ => panic!("{platform}"),
    }
}

fn gem_native(platform: &str) -> Vec<u8> {
    match platform {
        "arm64-darwin" => macho("11.0", COMMIT),
        "x86_64-linux" => elf(X86_64, LIBS, GLIBC_2_17, COMMIT),
        "aarch64-linux" => elf(AARCH64, LIBS, GLIBC_2_17, COMMIT),
        _ => panic!("{platform}"),
    }
}

fn stage(e: &Entry) -> Stage {
    match (e.registry.as_str(), e.key.as_deref()) {
        ("crates", _) => crate_stage(&e.name),
        ("npm", _) => match e.name.strip_prefix("@techycorp/nmax-") {
            Some(key) => npm_platform_stage(key),
            None => npm_main_stage(),
        },
        ("pypi", Some(wheel)) => wheel_stage(wheel),
        ("rubygems", Some(platform)) => gem_stage(platform),
        _ => panic!("{e:?}"),
    }
}

fn crate_dir(name: &str) -> String {
    if name == "nullius-maximus" {
        String::new()
    } else {
        format!("crates/{name}/")
    }
}

fn vcs_info(dir: &str, commit: &str) -> Vec<u8> {
    format!(
        "{{\n  \"git\": {{\n    \"sha1\": \"{commit}\"\n  }},\n  \"path_in_vcs\": \"{}\"\n}}\n",
        dir.trim_end_matches('/')
    )
    .into_bytes()
}

fn crate_stage(name: &str) -> Stage {
    let dir = crate_dir(name);
    lines(&repo_text(&format!("{dir}package-files.txt")))
        .into_iter()
        .map(|path| {
            let bytes = match path.as_str() {
                "LICENSE" | "THIRD-PARTY-NOTICES" => repo(&format!("{dir}{path}")),
                "Cargo.toml" => {
                    format!("[package]\nname = \"{name}\"\nversion = \"{VERSION}\"\n").into_bytes()
                }
                ".cargo_vcs_info.json" => vcs_info(&dir, COMMIT),
                _ => CRATE_SOURCE.as_bytes().to_vec(),
            };
            (path, bytes)
        })
        .collect()
}

fn pins(version: &str) -> Value {
    Value::Object(
        PLATFORM_KEYS
            .iter()
            .map(|k| (format!("@techycorp/nmax-{k}"), json!(version)))
            .collect(),
    )
}

fn main_package_json(pins: Value) -> Vec<u8> {
    serde_json::to_vec_pretty(&json!({
        "name": "@techycorp/nmax",
        "version": VERSION,
        "optionalDependencies": pins,
    }))
    .unwrap()
}

fn npm_main_stage() -> Stage {
    lines(&repo_text("bindings/node/ts/package-files.txt"))
        .into_iter()
        .map(|path| {
            let bytes = match path.as_str() {
                "LICENSE" | "THIRD-PARTY-NOTICES" => repo(&format!("bindings/node/{path}")),
                "package.json" => main_package_json(pins(VERSION)),
                _ => b"// fixture\n".to_vec(),
            };
            (path, bytes)
        })
        .collect()
}

fn record(key: &str) -> &'static str {
    match key {
        "darwin-arm64" => "darwin-arm64",
        "linux-arm64-gnu" => "linux-arm64",
        "linux-x64-gnu" => "linux-x64",
        _ => panic!("{key}"),
    }
}

fn node_build_json(record: &str, commit: &str) -> Vec<u8> {
    serde_json::to_vec_pretty(&json!({ "version": VERSION, "commit": commit, "platform": record }))
        .unwrap()
}

fn npm_platform_stage(key: &str) -> Stage {
    let committed: Value =
        serde_json::from_slice(&repo(&format!("bindings/node/npm/{key}/package.json"))).unwrap();
    let files = committed["files"].as_array().unwrap();
    assert!(!files.is_empty());
    files
        .iter()
        .map(|f| f.as_str().unwrap().to_string())
        .chain(["package.json".to_string()])
        .map(|path| {
            let bytes = match path.as_str() {
                "LICENSE" | "THIRD-PARTY-NOTICES" => {
                    repo(&format!("bindings/node/npm/{key}/{path}"))
                }
                "build.json" => node_build_json(record(key), COMMIT),
                "package.json" => serde_json::to_vec_pretty(
                    &json!({ "name": format!("@techycorp/nmax-{key}"), "version": VERSION }),
                )
                .unwrap(),
                addon if addon == format!("nmax.{key}.node") => node_native(key),
                other => panic!("{key}'s files list {other}"),
            };
            (path, bytes)
        })
        .collect()
}

fn wheel_platform(wheel: &str) -> &str {
    wheel
        .strip_prefix(&format!("nmax-{VERSION}-cp310-abi3-"))
        .and_then(|rest| rest.strip_suffix(".whl"))
        .unwrap_or_else(|| panic!("{wheel}"))
}

fn info(name: &str) -> String {
    format!("nmax-{VERSION}.dist-info/{name}")
}

fn wheel_stage(wheel: &str) -> Stage {
    let platform = wheel_platform(wheel);
    lines(&repo_text("bindings/python/wheel-files.txt").replace("{version}", VERSION))
        .into_iter()
        .map(|path| {
            let bytes = match path.as_str() {
                p if p == info("METADATA") => {
                    format!("Metadata-Version: 2.4\nName: nmax\nVersion: {VERSION}\n").into_bytes()
                }
                p if p == info("WHEEL") => format!(
                    "Wheel-Version: 1.0\nGenerator: fixture\nRoot-Is-Purelib: false\nTag: cp310-abi3-{platform}\n"
                )
                .into_bytes(),
                p if p == info("licenses/LICENSE") => repo("bindings/python/LICENSE"),
                p if p == info("licenses/THIRD-PARTY-NOTICES") => repo("bindings/python/THIRD-PARTY-NOTICES"),
                "nmax/_core.abi3.so" => wheel_native(platform),
                _ => b"# fixture\n".to_vec(),
            };
            (path, bytes)
        })
        .collect()
}

fn minors() -> Vec<String> {
    lines(&repo_text("bindings/ruby/ruby-abis.txt"))
        .iter()
        .map(|v| v.split('.').take(2).collect::<Vec<_>>().join("."))
        .collect()
}

fn gem_build_json(platform: &str, commit: &str) -> Vec<u8> {
    let record = if platform == "ruby" {
        json!({ "version": VERSION, "platform": null })
    } else {
        json!({ "version": VERSION, "commit": commit, "abis": minors(), "platform": platform })
    };
    serde_json::to_vec_pretty(&record).unwrap()
}

fn gem_bundle(platform: &str) -> &'static str {
    if platform == "arm64-darwin" {
        "nmax.bundle"
    } else {
        "nmax.so"
    }
}

fn gem_stage(platform: &str) -> Stage {
    let list = if platform == "ruby" {
        "bindings/ruby/gem-files-fallback.txt"
    } else {
        "bindings/ruby/gem-files.txt"
    };
    let bundle = gem_bundle(platform);
    lines(&repo_text(list))
        .into_iter()
        .flat_map(|line| match line.contains("{abi}") {
            true => minors()
                .iter()
                .map(|m| line.replace("{abi}", m).replace("{bundle}", bundle))
                .collect::<Vec<_>>(),
            false => vec![line],
        })
        .map(|path| {
            let bytes = match path.as_str() {
                "LICENSE" | "THIRD-PARTY-NOTICES" => repo(&format!("bindings/ruby/{path}")),
                "lib/nmax/build.json" => gem_build_json(platform, COMMIT),
                p if platform != "ruby" && p.ends_with(&format!("/{bundle}")) => {
                    gem_native(platform)
                }
                _ => b"# fixture\n".to_vec(),
            };
            (path, bytes)
        })
        .collect()
}

fn write_stage(dir: &Path, stage: &Stage) {
    for (path, bytes) in stage {
        let file = dir.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, bytes).unwrap();
    }
}

fn tar(dir: &Path, top: &str, format: &str, out: &Path) {
    run(Command::new("tar")
        .env("COPYFILE_DISABLE", "1")
        .args(["--format", format, "-czf"])
        .arg(out)
        .arg("-C")
        .arg(dir)
        .arg(top));
}

/// A dependency a fixture gem declares: its name, requirements and type
/// (`runtime` or `development`).
type Dep<'a> = (&'a str, &'a [&'a str], &'a str);

/// What every gem nmax ships declares, as nmax.gemspec does.
const RSPEC_CORE: Dep = ("rspec-core", &[">= 3.13", "< 4"], "runtime");

/// A .gem of `stage`'s files for `platform`, built by RubyGems itself.
fn gem(stage: &Stage, platform: &str, out: &Path) {
    gem_spec(stage, platform, VERSION, "", out);
}

/// `gem` with the gemspec's version and description (none when empty).
fn gem_spec(stage: &Stage, platform: &str, version: &str, description: &str, out: &Path) {
    gem_with(stage, platform, version, description, &[RSPEC_CORE], out);
}

/// `gem_spec` declaring `deps` as its dependencies.
fn gem_with(
    stage: &Stage,
    platform: &str,
    version: &str,
    description: &str,
    deps: &[Dep],
    out: &Path,
) {
    let work = scratch();
    write_stage(&work, stage);
    run(Command::new("ruby")
        .arg("-e")
        .arg(
            r#"require "rubygems/package"
require "fileutils"
require "json"
dir, platform, version, out, description, deps = ARGV
Dir.chdir(dir) do
  spec = Gem::Specification.new do |s|
    s.name = "techycorp-nmax"
    s.version = version
    s.summary = "fixture"
    s.authors = ["fixture"]
    s.files = Dir.glob("**/*", File::FNM_DOTMATCH).select { |f| File.file?(f) }.sort
    s.platform = platform
    s.description = description unless description.empty?
    JSON.parse(deps).each do |name, requirements, type|
      type == "development" ? s.add_development_dependency(name, *requirements) : s.add_dependency(name, *requirements)
    end
  end
  FileUtils.mv(Gem::Package.build(spec), out)
end"#,
        )
        .arg(&work)
        .arg(platform)
        .arg(version)
        .arg(out)
        .arg(description)
        .arg(serde_json::to_string(deps).unwrap()));
}

fn pack(e: &Entry, stage: &Stage, out: &Path) {
    let _ = std::fs::remove_file(out);
    let work = scratch();
    match (e.registry.as_str(), e.key.as_deref()) {
        ("crates", _) => {
            let top = format!("{}-{VERSION}", e.name);
            write_stage(&work.join(&top), stage);
            tar(&work, &top, "gnutar", out);
        }
        ("npm", _) => {
            write_stage(&work.join("package"), stage);
            tar(&work, "package", "ustar", out);
        }
        ("pypi", _) => {
            write_stage(&work, stage);
            run(Command::new("zip")
                .args(["-X", "-q", "-r"])
                .arg(out)
                .arg(".")
                .current_dir(&work));
        }
        ("rubygems", Some(platform)) => gem(stage, platform, out),
        _ => panic!("{e:?}"),
    }
}

/// The 18 artifacts, built once.
fn good() -> &'static Path {
    static GOOD: OnceLock<PathBuf> = OnceLock::new();
    GOOD.get_or_init(|| {
        let dir = fresh("good-set");
        let all = entries();
        assert_eq!(all.len(), 18);
        for e in &all {
            pack(e, &stage(e), &dir.join(&e.file));
        }
        dir
    })
}

/// Copies `from`'s bytes to `to`, a new file with the default mode: the
/// artifacts are read, never run.
fn copy_file(from: &Path, to: &Path) {
    std::fs::write(to, std::fs::read(from).unwrap()).unwrap();
}

/// A copy of the good set in its own directory.
fn artifacts(name: &str) -> PathBuf {
    let dir = fresh(name).join("artifacts");
    std::fs::create_dir_all(&dir).unwrap();
    for f in std::fs::read_dir(good()).unwrap() {
        let f = f.unwrap();
        copy_file(&f.path(), &dir.join(f.file_name()));
    }
    dir
}

/// Rebuilds `file` in `dir` from the good stage with `change` applied.
fn rebuild(dir: &Path, file: &str, change: impl FnOnce(&mut Stage)) {
    let e = entry(file);
    let mut s = stage(&e);
    change(&mut s);
    pack(&e, &s, &dir.join(file));
}

fn manifest_path(dir: &Path) -> PathBuf {
    dir.parent().unwrap().join("manifest.json")
}

fn check(dir: &Path) -> Output {
    check_with(dir, &[])
}

fn check_with(dir: &Path, extra: &[&str]) -> Output {
    output_within(
        Command::new(root().join("scripts/release/artifact-check"))
            .arg(dir)
            .arg(VERSION)
            .arg(COMMIT)
            .args(["--node-glibc-floor", "2.17"])
            .args(["--gem-glibc-floor", "2.17", "--manifest"])
            .arg(manifest_path(dir))
            .args(extra),
    )
}

// No floor is assumed for the npm addons: the release names its own.
#[test]
fn artifact_check_requires_the_node_glibc_floor() {
    let dir = artifacts("node-floor-required");
    let out = output_within(
        Command::new(root().join("scripts/release/artifact-check"))
            .arg(&dir)
            .arg(VERSION)
            .arg(COMMIT)
            .args(["--gem-glibc-floor", "2.17", "--manifest"])
            .arg(manifest_path(&dir)),
    );
    assert_eq!(out.status.code(), Some(2), "{}", stderr(&out));
    assert!(
        stderr(&out).contains("--node-glibc-floor is required"),
        "{}",
        stderr(&out)
    );
    assert!(!manifest_path(&dir).exists());
}

/// Asserts the check refused with a line holding every one of `parts`, and
/// wrote no manifest.
fn assert_refused(dir: &Path, out: &Output, parts: &[&str]) {
    let err = stderr(out);
    assert!(
        err.lines().any(|l| parts.iter().all(|p| l.contains(p))),
        "no line holding {parts:?} in:\n{err}"
    );
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert!(!manifest_path(dir).exists());
}

fn gem_file(platform: &str) -> String {
    format!("techycorp-nmax-{VERSION}-{platform}.gem")
}

fn wheel_file(platform: &str) -> String {
    format!("nmax-{VERSION}-cp310-abi3-{platform}.whl")
}

fn npm_file(key: &str) -> String {
    format!("techycorp-nmax-{key}-{VERSION}.tgz")
}

fn npm_main_file() -> String {
    format!("techycorp-nmax-{VERSION}.tgz")
}

fn crate_file(name: &str) -> String {
    format!("{name}-{VERSION}.crate")
}

fn sha256(file: &Path) -> String {
    let out = run(Command::new("shasum").args(["-a", "256"]).arg(file));
    stdout(&out).split_whitespace().next().unwrap().to_string()
}

fn integrity(file: &Path) -> String {
    let out = run(Command::new("sh")
        .arg("-c")
        .arg("openssl dgst -sha512 -binary \"$1\" | openssl base64 -A")
        .arg("sh")
        .arg(file));
    format!("sha512-{}", stdout(&out).trim())
}

#[test]
fn artifact_check_must_pass_the_18_artifacts_and_write_their_manifest() {
    let dir = artifacts("good");
    let out = check(&dir);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "artifact-check: ok (18 artifacts)\n");
    let manifest: Value =
        serde_json::from_slice(&std::fs::read(manifest_path(&dir)).unwrap()).unwrap();
    assert_eq!(manifest["version"], VERSION);
    assert_eq!(manifest["commit"], COMMIT);
    let listed = manifest["artifacts"].as_array().unwrap();
    assert_eq!(listed.len(), 18);
    for e in entries() {
        let a = listed
            .iter()
            .find(|a| a["file"] == e.file.as_str())
            .unwrap_or_else(|| panic!("the manifest lacks {}", e.file));
        assert_eq!(a["registry"], e.registry.as_str());
        assert_eq!(a["name"], e.name.as_str());
        assert_eq!(a["version"], VERSION);
        assert_eq!(a["key"], e.key.as_deref().map_or(Value::Null, |k| json!(k)));
        assert_eq!(a["sha256"], sha256(&dir.join(&e.file)).as_str());
        assert_eq!(a["integrity"], integrity(&dir.join(&e.file)).as_str());
    }
}

#[test]
fn artifact_check_must_name_every_artifact_an_empty_directory_lacks() {
    let dir = fresh("empty").join("artifacts");
    std::fs::create_dir_all(&dir).unwrap();
    let out = check(&dir);
    let err = stderr(&out);
    let missing: Vec<&str> = err
        .lines()
        .filter(|l| l.contains("which the directory doesn't hold"))
        .collect();
    assert_eq!(missing.len(), 18, "{err}");
    assert_refused(
        &dir,
        &out,
        &["expected.txt lists", &gem_file("aarch64-linux")],
    );
}

#[test]
fn artifact_check_must_name_a_missing_artifact_and_an_extra_file() {
    let dir = artifacts("short");
    let fallback = format!("techycorp-nmax-{VERSION}.gem");
    std::fs::remove_file(dir.join(&fallback)).unwrap();
    std::fs::write(dir.join("notes.txt"), "x").unwrap();
    let out = check(&dir);
    assert_refused(
        &dir,
        &out,
        &[
            "expected.txt lists",
            &fallback,
            "which the directory doesn't hold",
        ],
    );
    assert_refused(
        &dir,
        &out,
        &["the directory holds notes.txt, which expected.txt doesn't list"],
    );
}

#[test]
fn artifact_check_must_name_a_build_path_in_a_gems_data_tar_gz() {
    let dir = artifacts("leak-gem");
    let file = gem_file("x86_64-linux");
    rebuild(&dir, &file, |s| {
        s.get_mut("lib/nmax/3.3/nmax.so")
            .unwrap()
            .extend_from_slice(b"\0/Users/x/leak.rs\0");
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[&format!("{file}/lib/nmax/3.3/nmax.so"), "/Users/x/leak.rs"],
    );
}

#[test]
fn artifact_check_must_name_a_build_path_in_a_wheels_deflated_extension() {
    let dir = artifacts("leak-wheel");
    let file = wheel_file("manylinux_2_28_x86_64");
    rebuild(&dir, &file, |s| {
        s.get_mut("nmax/_core.abi3.so")
            .unwrap()
            .extend_from_slice(b"\0/Users/x/leak.rs\0");
    });
    let wheel = std::fs::read(dir.join(&file)).unwrap();
    assert_eq!(
        u16_at(&wheel, zip_entry(&wheel, "nmax/_core.abi3.so") + 10),
        8,
        "not deflated"
    );
    assert_refused(
        &dir,
        &check(&dir),
        &[&format!("{file}/nmax/_core.abi3.so"), "/Users/x/leak.rs"],
    );
}

#[test]
fn artifact_check_must_name_a_build_path_in_an_npm_tarballs_addon() {
    let dir = artifacts("leak-npm");
    let file = npm_file("linux-x64-gnu");
    rebuild(&dir, &file, |s| {
        s.get_mut("nmax.linux-x64-gnu.node")
            .unwrap()
            .extend_from_slice(b"\0/Users/x/leak.rs\0");
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[
            &format!("{file}/nmax.linux-x64-gnu.node"),
            "/Users/x/leak.rs",
        ],
    );
}

#[test]
fn artifact_check_must_name_an_addon_holding_no_remapped_path() {
    let dir = artifacts("unremapped");
    let file = npm_file("linux-x64-gnu");
    rebuild(&dir, &file, |s| {
        s.insert(
            "nmax.linux-x64-gnu.node".into(),
            elf_unremapped(X86_64, LIBS, GLIBC_2_17, COMMIT),
        );
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[
            &format!("{file}/nmax.linux-x64-gnu.node"),
            "holds no remapped path",
        ],
    );
}

#[test]
fn artifact_check_must_name_an_empty_extension() {
    let dir = artifacts("empty-native");
    let file = wheel_file("manylinux_2_28_aarch64");
    rebuild(&dir, &file, |s| {
        s.insert("nmax/_core.abi3.so".into(), Vec::new());
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[
            &format!("{file}/nmax/_core.abi3.so"),
            "holds no remapped path",
        ],
    );
}

#[test]
fn artifact_check_must_name_a_path_under_the_sysroot_it_is_given() {
    let dir = artifacts("sysroot");
    let file = gem_file("aarch64-linux");
    let leak = "/opt/fake-sysroot/lib/rustlib/src/rust/library/core/src/lib.rs";
    rebuild(&dir, &file, |s| {
        s.get_mut("lib/nmax/3.2/nmax.so")
            .unwrap()
            .extend_from_slice(format!("{leak}\0").as_bytes());
    });
    assert_refused(
        &dir,
        &check_with(&dir, &["--sysroot", "/opt/fake-sysroot"]),
        &[&format!("{file}/lib/nmax/3.2/nmax.so"), leak],
    );
}

#[test]
fn artifact_check_must_name_the_build_root_in_a_crates_source() {
    let dir = artifacts("leak-crate");
    let file = crate_file("nmax-core");
    let leak = format!("// {}/crates/nmax-core/src/lib.rs\n", root().display());
    rebuild(&dir, &file, |s| {
        s.insert("src/lib.rs".into(), leak.clone().into_bytes());
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[&format!("{file}/src/lib.rs"), &root().display().to_string()],
    );
}

#[test]
fn artifact_check_must_name_a_license_that_differs_from_the_committed_one() {
    let dir = artifacts("license");
    let file = wheel_file("manylinux_2_28_aarch64");
    let member = info("licenses/LICENSE");
    rebuild(&dir, &file, |s| {
        s.insert(member.clone(), b"another license\n".to_vec());
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[&file, &member, "differs from bindings/python/LICENSE"],
    );
}

#[test]
fn artifact_check_must_name_notices_that_differ_from_the_committed_ones() {
    let dir = artifacts("notices");
    let file = gem_file("aarch64-linux");
    rebuild(&dir, &file, |s| {
        s.get_mut("THIRD-PARTY-NOTICES")
            .unwrap()
            .extend_from_slice(b"one more crate\n");
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[
            &file,
            "THIRD-PARTY-NOTICES differs from bindings/ruby/THIRD-PARTY-NOTICES",
        ],
    );
}

#[test]
fn artifact_check_must_name_a_file_its_list_lacks() {
    let dir = artifacts("extra-file");
    let file = npm_file("linux-arm64-gnu");
    rebuild(&dir, &file, |s| {
        s.insert("extra.txt".into(), b"x".to_vec());
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[&file, "ships extra.txt, which its list doesn't name"],
    );
}

#[test]
fn artifact_check_must_name_a_listed_file_that_does_not_ship() {
    let dir = artifacts("missing-file");
    let file = gem_file("arm64-darwin");
    rebuild(&dir, &file, |s| {
        s.remove("exe/nmax-ratchet").unwrap();
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[&file, "its list names exe/nmax-ratchet, which doesn't ship"],
    );
}

#[test]
fn artifact_check_must_name_a_package_json_at_another_version() {
    let dir = artifacts("npm-version");
    let file = npm_file("darwin-arm64");
    rebuild(&dir, &file, |s| {
        s.insert(
            "package.json".into(),
            serde_json::to_vec(
                &json!({ "name": "@techycorp/nmax-darwin-arm64", "version": "0.5.0" }),
            )
            .unwrap(),
        );
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[&file, "package.json records version 0.5.0, not 0.6.0"],
    );
}

#[test]
fn artifact_check_must_name_a_gems_build_json_from_another_commit() {
    let dir = artifacts("gem-commit");
    let file = gem_file("x86_64-linux");
    rebuild(&dir, &file, |s| {
        s.insert(
            "lib/nmax/build.json".into(),
            gem_build_json("x86_64-linux", OTHER),
        );
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[
            &file,
            &format!("lib/nmax/build.json records commit {OTHER}, not {COMMIT}"),
        ],
    );
}

#[test]
fn artifact_check_must_name_an_addons_build_json_for_another_platform() {
    let dir = artifacts("node-platform");
    let file = npm_file("linux-arm64-gnu");
    rebuild(&dir, &file, |s| {
        s.insert("build.json".into(), node_build_json("linux-x64", COMMIT));
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[
            &file,
            "build.json records platform linux-x64, not linux-arm64",
        ],
    );
}

#[test]
fn artifact_check_must_name_a_crate_manifest_at_another_version() {
    let dir = artifacts("crate-version");
    let file = crate_file("nmax-html");
    rebuild(&dir, &file, |s| {
        s.insert(
            "Cargo.toml".into(),
            b"[package]\nname = \"nmax-html\"\nversion = \"0.5.0\"\n".to_vec(),
        );
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[&file, "Cargo.toml records version 0.5.0, not 0.6.0"],
    );
}

#[test]
fn artifact_check_must_name_a_crate_from_another_commit_or_a_dirty_tree() {
    let dir = artifacts("crate-commit");
    let other = crate_file("nmax-fetch");
    rebuild(&dir, &other, |s| {
        s.insert(
            ".cargo_vcs_info.json".into(),
            vcs_info("crates/nmax-fetch/", OTHER),
        );
    });
    let dirty = crate_file("nmax-source");
    rebuild(&dir, &dirty, |s| {
        s.insert(
            ".cargo_vcs_info.json".into(),
            format!("{{\"git\":{{\"sha1\":\"{COMMIT}\",\"dirty\":true}},\"path_in_vcs\":\"crates/nmax-source\"}}")
                .into_bytes(),
        );
    });
    let out = check(&dir);
    assert_refused(
        &dir,
        &out,
        &[
            &other,
            &format!(".cargo_vcs_info.json records commit {OTHER}, not {COMMIT}"),
        ],
    );
    assert_refused(
        &dir,
        &out,
        &[&dirty, ".cargo_vcs_info.json records a dirty tree"],
    );
}

#[test]
fn artifact_check_must_name_a_wheel_metadata_at_another_version() {
    let dir = artifacts("wheel-version");
    let file = wheel_file("macosx_11_0_arm64");
    rebuild(&dir, &file, |s| {
        s.insert(
            info("METADATA"),
            b"Metadata-Version: 2.4\nName: nmax\nVersion: 0.5.0\n".to_vec(),
        );
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[&file, "METADATA records version 0.5.0, not 0.6.0"],
    );
}

#[test]
fn artifact_check_must_name_a_wheel_extension_holding_only_a_dirty_commit() {
    let dir = artifacts("wheel-dirty");
    let file = wheel_file("manylinux_2_28_x86_64");
    let dirty = format!("{COMMIT}-dirty");
    rebuild(&dir, &file, |s| {
        s.insert(
            "nmax/_core.abi3.so".into(),
            elf(X86_64, LIBS, GLIBC_2_28, &dirty),
        );
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[
            &file,
            &format!("nmax/_core.abi3.so doesn't hold the commit {COMMIT}"),
        ],
    );
}

// The darwin wheel of dry run 3 (run 49044963170) held
// `0.6.0commit<sha>features`, the commit followed by hex letters.
#[test]
fn artifact_check_must_pass_a_wheel_extension_holding_the_commit_before_hex_letters() {
    let dir = artifacts("wheel-commit-hex");
    let file = wheel_file("macosx_11_0_arm64");
    let held = format!("0.6.0commit{COMMIT}features");
    rebuild(&dir, &file, |s| {
        s.insert("nmax/_core.abi3.so".into(), macho("11.0", &held));
    });
    let out = check(&dir);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "artifact-check: ok (18 artifacts)\n");
}

// The literal after the commit may start with `-`; only `-dirty` is the
// mark the addon and gem builds add for a dirty tree (the wheel build adds
// none; its release jobs refuse a dirty tree).
#[test]
fn artifact_check_must_pass_a_wheel_extension_holding_the_commit_before_a_dash_literal() {
    let dir = artifacts("wheel-commit-dash");
    let file = wheel_file("manylinux_2_28_x86_64");
    let held = format!("commit{COMMIT}-features");
    rebuild(&dir, &file, |s| {
        s.insert(
            "nmax/_core.abi3.so".into(),
            elf(X86_64, LIBS, GLIBC_2_28, &held),
        );
    });
    let out = check(&dir);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "artifact-check: ok (18 artifacts)\n");
}

#[test]
fn artifact_check_must_name_a_wheel_tagged_other_than_cp310_abi3() {
    let dir = artifacts("wheel-tag");
    let file = wheel_file("manylinux_2_28_x86_64");
    rebuild(&dir, &file, |s| {
        s.insert(
            info("WHEEL"),
            b"Wheel-Version: 1.0\nRoot-Is-Purelib: false\nTag: cp312-cp312-manylinux_2_28_x86_64\n"
                .to_vec(),
        );
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[
            &file,
            "WHEEL's tag is cp312-cp312-manylinux_2_28_x86_64, not cp310-abi3-manylinux_2_28_x86_64",
        ],
    );
}

#[test]
fn artifact_check_must_name_an_optional_dependency_pinned_loosely() {
    let dir = artifacts("pins-loose");
    let file = npm_main_file();
    rebuild(&dir, &file, |s| {
        let mut loose = pins(VERSION);
        loose["@techycorp/nmax-linux-x64-gnu"] = json!("^0.6.0");
        s.insert("package.json".into(), main_package_json(loose));
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[
            &file,
            "optionalDependencies pins @techycorp/nmax-linux-x64-gnu at ^0.6.0, not 0.6.0",
        ],
    );
}

#[test]
fn artifact_check_must_name_a_platform_package_missing_from_the_optional_dependencies() {
    let dir = artifacts("pins-missing");
    let file = npm_main_file();
    rebuild(&dir, &file, |s| {
        let mut short = pins(VERSION);
        short
            .as_object_mut()
            .unwrap()
            .remove("@techycorp/nmax-darwin-arm64");
        s.insert("package.json".into(), main_package_json(short));
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[
            &file,
            "optionalDependencies lacks @techycorp/nmax-darwin-arm64",
        ],
    );
}

#[test]
fn artifact_check_must_name_a_gem_whose_gemspec_has_another_platform() {
    let dir = artifacts("gem-platform");
    let file = gem_file("x86_64-linux");
    gem(&stage(&entry(&file)), "aarch64-linux", &dir.join(&file));
    assert_refused(
        &dir,
        &check(&dir),
        &[
            &file,
            "its gemspec's platform is aarch64-linux, not x86_64-linux",
        ],
    );
}

/// Each gem file the release ships: the platform gems and the fallback.
fn gem_files() -> Vec<String> {
    let mut files: Vec<String> = ["arm64-darwin", "x86_64-linux", "aarch64-linux"]
        .iter()
        .map(|p| gem_file(p))
        .collect();
    files.push(format!("techycorp-nmax-{VERSION}.gem"));
    files
}

/// `file` in `dir` rebuilt from its good stage declaring `deps` instead.
fn gem_declaring(dir: &Path, file: &str, deps: &[Dep]) {
    let e = entry(file);
    let platform = e.key.clone().unwrap();
    gem_with(&stage(&e), &platform, VERSION, "", deps, &dir.join(file));
}

// nmax/rspec requires rspec-core: a gem that doesn't declare it fails to
// load wherever rspec-core isn't installed already.
#[test]
fn artifact_check_must_name_each_gem_not_declaring_rspec_core() {
    let dir = artifacts("gem-no-rspec-core");
    for file in gem_files() {
        gem_declaring(&dir, &file, &[]);
    }
    let out = check(&dir);
    for file in gem_files() {
        assert_refused(
            &dir,
            &out,
            &[
                &format!("{file}: its gemspec declares no runtime dependency on rspec-core"),
                ">= 3.13, < 4",
            ],
        );
    }
}

#[test]
fn artifact_check_must_name_a_gem_declaring_another_rspec_core_range() {
    let dir = artifacts("gem-rspec-core-range");
    let file = gem_file("aarch64-linux");
    gem_declaring(&dir, &file, &[("rspec-core", &[">= 3.12"], "runtime")]);
    assert_refused(
        &dir,
        &check(&dir),
        &[&format!(
            "{file}: its gemspec declares rspec-core >= 3.12, not >= 3.13, < 4"
        )],
    );
}

#[test]
fn artifact_check_must_name_a_gem_declaring_another_runtime_dependency() {
    let dir = artifacts("gem-extra-dependency");
    let file = format!("techycorp-nmax-{VERSION}.gem");
    gem_declaring(
        &dir,
        &file,
        &[RSPEC_CORE, ("webmock", &["~> 3.42.0"], "runtime")],
    );
    assert_refused(
        &dir,
        &check(&dir),
        &[&format!(
            "{file}: its gemspec declares the runtime dependency webmock, which nmax doesn't"
        )],
    );
}

// A development dependency isn't installed with the gem, so it doesn't count.
#[test]
fn artifact_check_must_name_a_gem_declaring_rspec_core_for_development_only() {
    let dir = artifacts("gem-rspec-core-development");
    let file = gem_file("x86_64-linux");
    gem_declaring(
        &dir,
        &file,
        &[("rspec-core", &[">= 3.13", "< 4"], "development")],
    );
    assert_refused(
        &dir,
        &check(&dir),
        &[&format!(
            "{file}: its gemspec declares no runtime dependency on rspec-core (>= 3.13, < 4)"
        )],
    );
}

#[test]
fn artifact_check_must_name_an_addon_needing_glibc_above_2_17() {
    let dir = artifacts("node-floor");
    let file = npm_file("linux-x64-gnu");
    rebuild(&dir, &file, |s| {
        s.insert(
            "nmax.linux-x64-gnu.node".into(),
            elf(X86_64, LIBS, GLIBC_2_28, COMMIT),
        );
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[
            &format!("{file}/nmax.linux-x64-gnu.node"),
            "needs GLIBC_2.28, above the floor 2.17",
        ],
    );
}

#[test]
fn artifact_check_must_name_a_wheel_extension_needing_glibc_above_2_28() {
    let dir = artifacts("wheel-floor");
    let file = wheel_file("manylinux_2_28_aarch64");
    rebuild(&dir, &file, |s| {
        s.insert(
            "nmax/_core.abi3.so".into(),
            elf(AARCH64, LIBS, &["GLIBC_2.17", "GLIBC_2.34"], COMMIT),
        );
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[
            &format!("{file}/nmax/_core.abi3.so"),
            "needs GLIBC_2.34, above the floor 2.28",
        ],
    );
}

#[test]
fn artifact_check_must_name_a_gem_bundle_needing_glibc_above_its_floor() {
    let dir = artifacts("gem-floor");
    let file = gem_file("aarch64-linux");
    rebuild(&dir, &file, |s| {
        s.insert(
            "lib/nmax/3.4/nmax.so".into(),
            elf(AARCH64, LIBS, GLIBC_2_28, COMMIT),
        );
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[
            &format!("{file}/lib/nmax/3.4/nmax.so"),
            "needs GLIBC_2.28, above the floor 2.17",
        ],
    );
}

#[test]
fn artifact_check_must_name_an_addon_built_for_another_machine() {
    let dir = artifacts("node-machine");
    let file = npm_file("linux-arm64-gnu");
    rebuild(&dir, &file, |s| {
        s.insert(
            "nmax.linux-arm64-gnu.node".into(),
            elf(X86_64, LIBS, GLIBC_2_17, COMMIT),
        );
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[
            &format!("{file}/nmax.linux-arm64-gnu.node"),
            "is built for x86_64, not aarch64",
        ],
    );
}

#[test]
fn artifact_check_must_name_a_library_outside_the_systems() {
    let dir = artifacts("foreign");
    let file = wheel_file("manylinux_2_28_x86_64");
    rebuild(&dir, &file, |s| {
        s.insert(
            "nmax/_core.abi3.so".into(),
            elf(X86_64, &["libc.so.6", "libssl.so.3"], GLIBC_2_28, COMMIT),
        );
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[&format!("{file}/nmax/_core.abi3.so"), "links libssl.so.3"],
    );
}

#[test]
fn artifact_check_must_name_a_mach_o_addon_needing_macos_above_11() {
    let dir = artifacts("macho-minos");
    let file = npm_file("darwin-arm64");
    rebuild(&dir, &file, |s| {
        s.insert("nmax.darwin-arm64.node".into(), macho("13.0", COMMIT));
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[
            &format!("{file}/nmax.darwin-arm64.node"),
            "needs macOS 13.0 (minos), above 11.0",
        ],
    );
}

// verify-served: the manifest of the good set, the registries' answers and
// served files, and the pre-states the publish jobs wrote.

fn good_manifest() -> &'static Value {
    static MANIFEST: OnceLock<Value> = OnceLock::new();
    MANIFEST.get_or_init(|| {
        let dir = artifacts("manifest");
        let out = check(&dir);
        assert!(out.status.success(), "{}", stderr(&out));
        serde_json::from_slice(&std::fs::read(manifest_path(&dir)).unwrap()).unwrap()
    })
}

fn listed() -> Vec<Value> {
    good_manifest()["artifacts"].as_array().unwrap().clone()
}

fn of(registry: &str) -> Vec<Value> {
    listed()
        .into_iter()
        .filter(|a| a["registry"] == registry)
        .collect()
}

fn str_of<'a>(a: &'a Value, field: &str) -> &'a str {
    a[field]
        .as_str()
        .unwrap_or_else(|| panic!("{field} in {a}"))
}

/// What the registries serve for the good set, as verify-published fetches
/// it into a directory.
struct Served {
    pypi: Value,
    rubygems: Value,
    npm: BTreeMap<String, Value>,
    crates: BTreeMap<String, Value>,
}

fn served() -> Served {
    let pypi = json!({ "urls": of("pypi").iter().map(|a| json!({
        "filename": str_of(a, "file"),
        "digests": { "sha256": str_of(a, "sha256") },
    })).collect::<Vec<_>>() });
    let older = json!({ "number": "0.5.0", "platform": "ruby", "sha": "00" });
    let rubygems = Value::Array(
        of("rubygems")
            .iter()
            .map(|a| json!({ "number": VERSION, "platform": str_of(a, "key"), "sha": str_of(a, "sha256") }))
            .chain([older])
            .collect(),
    );
    let npm = of("npm")
        .iter()
        .map(|a| {
            let stem = str_of(a, "file").trim_end_matches(".tgz").to_string();
            (stem, json!({ "name": str_of(a, "name"), "version": VERSION, "dist": { "integrity": str_of(a, "integrity") } }))
        })
        .collect();
    let crates = of("crates")
        .iter()
        .map(|a| {
            (
                str_of(a, "name").to_string(),
                json!({ "version": { "num": VERSION, "checksum": str_of(a, "sha256") } }),
            )
        })
        .collect();
    Served {
        pypi,
        rubygems,
        npm,
        crates,
    }
}

/// The served directory: the registries' JSON and the served files (a copy
/// of `artifacts`).
fn write_served(base: &Path, served: &Served, artifacts: &Path) -> PathBuf {
    let dir = base.join("served");
    std::fs::create_dir_all(dir.join("files")).unwrap();
    std::fs::create_dir_all(dir.join("npm")).unwrap();
    std::fs::create_dir_all(dir.join("crates")).unwrap();
    std::fs::write(dir.join("pypi.json"), served.pypi.to_string()).unwrap();
    std::fs::write(dir.join("rubygems.json"), served.rubygems.to_string()).unwrap();
    for (stem, doc) in &served.npm {
        std::fs::write(
            dir.join("npm").join(format!("{stem}.json")),
            doc.to_string(),
        )
        .unwrap();
    }
    for (name, doc) in &served.crates {
        std::fs::write(
            dir.join("crates").join(format!("{name}.json")),
            doc.to_string(),
        )
        .unwrap();
    }
    for f in std::fs::read_dir(artifacts).unwrap() {
        let f = f.unwrap();
        copy_file(&f.path(), &dir.join("files").join(f.file_name()));
    }
    dir
}

/// Pre-state files: per registry and attempt, each artifact's state before
/// the first push. `published` lists the files already there; every other
/// file of the registry is `missing`.
fn write_pre_state(base: &Path, registry: &str, attempt: u32, published: &[&str]) {
    let dir = base.join("pre-state");
    std::fs::create_dir_all(&dir).unwrap();
    let text: String = of(registry)
        .iter()
        .map(|a| {
            let file = str_of(a, "file");
            let state = if published.contains(&file) {
                "published"
            } else {
                "missing"
            };
            format!("{file} {state}\n")
        })
        .collect();
    std::fs::write(
        dir.join(format!("pre-state-{registry}-attempt-{attempt}")),
        text,
    )
    .unwrap();
}

/// A base directory with the good set's manifest, artifacts and served
/// files, every artifact published by this run (attempt 1).
fn setup(name: &str) -> (PathBuf, PathBuf) {
    let artifacts = artifacts(name);
    let base = artifacts.parent().unwrap().to_path_buf();
    std::fs::write(base.join("manifest.json"), good_manifest().to_string()).unwrap();
    for registry in ["crates", "npm", "pypi", "rubygems"] {
        write_pre_state(&base, registry, 1, &[]);
    }
    (base, artifacts)
}

fn verify(base: &Path, artifacts: &Path, served: &Path) -> Output {
    output_within(
        Command::new(root().join("scripts/release/verify-served"))
            .arg(base.join("manifest.json"))
            .arg(artifacts)
            .arg(base.join("pre-state"))
            .arg(served),
    )
}

fn assert_named(out: &Output, parts: &[&str]) {
    let err = stderr(out);
    assert!(
        err.lines().any(|l| parts.iter().all(|p| l.contains(p))),
        "no line holding {parts:?} in:\n{err}"
    );
    assert_eq!(out.status.code(), Some(1), "{err}");
}

fn assert_verified(out: &Output) {
    assert!(out.status.success(), "{}", stderr(out));
    assert_eq!(stdout(out), "verify-served: ok (18 artifacts)\n");
}

#[test]
fn verify_served_must_pass_what_this_run_published_as_built() {
    let (base, artifacts) = setup("served-good");
    let served = write_served(&base, &served(), &artifacts);
    assert_verified(&verify(&base, &artifacts, &served));
}

#[test]
fn verify_served_must_name_an_extra_pypi_file() {
    let (base, artifacts) = setup("served-extra-pypi");
    let mut s = served();
    let extra = format!("nmax-{VERSION}-cp312-cp312-manylinux_2_28_x86_64.whl");
    s.pypi["urls"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "filename": extra, "digests": { "sha256": "00" } }));
    let served = write_served(&base, &s, &artifacts);
    assert_named(
        &verify(&base, &artifacts, &served),
        &[&format!(
            "PyPI serves {extra} for nmax {VERSION}, which expected.txt doesn't list"
        )],
    );
}

#[test]
fn verify_served_must_name_a_gem_platform_not_served() {
    let (base, artifacts) = setup("served-gem-platform");
    let mut s = served();
    s.rubygems
        .as_array_mut()
        .unwrap()
        .retain(|v| v["platform"] != "aarch64-linux");
    let served = write_served(&base, &s, &artifacts);
    assert_named(
        &verify(&base, &artifacts, &served),
        &[&format!(
            "RubyGems serves no techycorp-nmax {VERSION} for aarch64-linux"
        )],
    );
}

#[test]
fn verify_served_must_name_a_published_wheel_served_with_another_sha256() {
    let (base, artifacts) = setup("served-sha");
    let mut s = served();
    let file = wheel_file("manylinux_2_28_aarch64");
    for url in s.pypi["urls"].as_array_mut().unwrap() {
        if url["filename"] == file.as_str() {
            url["digests"]["sha256"] = json!("ab".repeat(32));
        }
    }
    let served = write_served(&base, &s, &artifacts);
    assert_named(
        &verify(&base, &artifacts, &served),
        &[
            &file,
            &format!("PyPI serves sha256 {}, not the built", "ab".repeat(32)),
        ],
    );
}

#[test]
fn verify_served_must_name_a_published_npm_package_served_with_another_integrity() {
    let (base, artifacts) = setup("served-integrity");
    let mut s = served();
    let file = npm_file("linux-arm64-gnu");
    let stem = file.trim_end_matches(".tgz").to_string();
    s.npm.get_mut(&stem).unwrap()["dist"]["integrity"] = json!("sha512-AAAA");
    let served = write_served(&base, &s, &artifacts);
    assert_named(
        &verify(&base, &artifacts, &served),
        &[&file, "npm serves integrity sha512-AAAA, not the built"],
    );
}

#[test]
fn verify_served_must_name_an_entry_the_manifest_lacks() {
    let (base, artifacts) = setup("served-short-manifest");
    let mut manifest = good_manifest().clone();
    let file = crate_file("nmax-macros");
    manifest["artifacts"]
        .as_array_mut()
        .unwrap()
        .retain(|a| a["file"] != file.as_str());
    std::fs::write(base.join("manifest.json"), manifest.to_string()).unwrap();
    let served = write_served(&base, &served(), &artifacts);
    assert_named(
        &verify(&base, &artifacts, &served),
        &[&format!(
            "expected.txt lists {file}, which the manifest lacks"
        )],
    );
}

#[test]
fn verify_served_must_name_every_entry_an_empty_manifest_lacks() {
    let (base, artifacts) = setup("served-empty-manifest");
    let mut manifest = good_manifest().clone();
    manifest["artifacts"] = json!([]);
    std::fs::write(base.join("manifest.json"), manifest.to_string()).unwrap();
    let served = write_served(&base, &served(), &artifacts);
    let out = verify(&base, &artifacts, &served);
    let err = stderr(&out);
    assert_eq!(
        err.lines()
            .filter(|l| l.contains("which the manifest lacks"))
            .count(),
        18,
        "{err}"
    );
    assert_eq!(out.status.code(), Some(1));
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn write_json(path: &Path, value: &Value) {
    std::fs::write(path, value.to_string()).unwrap();
}

/// Sets the digest the registry lists for `file` to that of the served copy.
fn list_served_digest(served: &Path, file: &str) {
    let e = entry(file);
    let bytes = served.join("files").join(file);
    match e.registry.as_str() {
        "pypi" => {
            let mut doc = read_json(&served.join("pypi.json"));
            for url in doc["urls"].as_array_mut().unwrap() {
                if url["filename"] == file {
                    url["digests"]["sha256"] = json!(sha256(&bytes));
                }
            }
            write_json(&served.join("pypi.json"), &doc);
        }
        "rubygems" => {
            let mut doc = read_json(&served.join("rubygems.json"));
            for v in doc.as_array_mut().unwrap() {
                if v["number"] == VERSION && v["platform"] == e.key.as_deref().unwrap() {
                    v["sha"] = json!(sha256(&bytes));
                }
            }
            write_json(&served.join("rubygems.json"), &doc);
        }
        "npm" => {
            let path = served
                .join("npm")
                .join(format!("{}.json", file.trim_end_matches(".tgz")));
            let mut doc = read_json(&path);
            doc["dist"]["integrity"] = json!(integrity(&bytes));
            write_json(&path, &doc);
        }
        "crates" => {
            let path = served.join("crates").join(format!("{}.json", e.name));
            let mut doc = read_json(&path);
            doc["version"]["checksum"] = json!(sha256(&bytes));
            write_json(&path, &doc);
        }
        other => panic!("{other}"),
    }
}

/// Rebuilds the served copy of `file` from the good stage with `change`
/// applied, and lists its digest as the registry would.
fn rebuild_served(served: &Path, file: &str, change: impl FnOnce(&mut Stage)) {
    rebuild(&served.join("files"), file, change);
    list_served_digest(served, file);
}

#[test]
fn verify_served_must_name_a_served_file_other_than_the_registry_lists() {
    let (base, artifacts) = setup("served-file-digest");
    let file = gem_file("arm64-darwin");
    write_pre_state(&base, "rubygems", 1, &[&file]);
    let served = write_served(&base, &served(), &artifacts);
    rebuild(&served.join("files"), &file, |s| {
        s.insert("README.md".into(), b"# fetched from elsewhere\n".to_vec());
    });
    let fetched = sha256(&served.join("files").join(&file));
    assert_named(
        &verify(&base, &artifacts, &served),
        &[
            &file,
            &format!(
                "the served file's sha256 is {fetched}, not the {} RubyGems lists",
                sha256(&artifacts.join(&file))
            ),
        ],
    );
}

#[test]
fn verify_served_must_pass_a_gem_already_published_from_this_commit() {
    let (base, artifacts) = setup("served-already-same");
    let file = gem_file("x86_64-linux");
    write_pre_state(&base, "rubygems", 1, &[&file]);
    let served = write_served(&base, &served(), &artifacts);
    rebuild_served(&served, &file, |s| {
        s.insert("README.md".into(), b"# served earlier\n".to_vec());
    });
    assert_verified(&verify(&base, &artifacts, &served));
}

#[test]
fn verify_served_must_name_a_gem_already_published_from_another_commit() {
    let (base, artifacts) = setup("served-already-other");
    let file = gem_file("x86_64-linux");
    write_pre_state(&base, "rubygems", 1, &[&file]);
    let served = write_served(&base, &served(), &artifacts);
    rebuild_served(&served, &file, |s| {
        s.insert(
            "lib/nmax/build.json".into(),
            gem_build_json("x86_64-linux", OTHER),
        );
    });
    assert_named(
        &verify(&base, &artifacts, &served),
        &[
            &file,
            &format!("was already published, from commit {OTHER}, not {COMMIT}"),
        ],
    );
}

#[test]
fn verify_served_must_name_a_wheel_already_published_from_another_commit() {
    let (base, artifacts) = setup("served-already-wheel");
    let file = wheel_file("manylinux_2_28_x86_64");
    write_pre_state(&base, "pypi", 1, &[&file]);
    let served = write_served(&base, &served(), &artifacts);
    rebuild_served(&served, &file, |s| {
        s.insert(
            "nmax/_core.abi3.so".into(),
            elf(X86_64, LIBS, GLIBC_2_28, OTHER),
        );
    });
    assert_named(
        &verify(&base, &artifacts, &served),
        &[
            &file,
            &format!("was already published, and doesn't hold the commit {COMMIT}"),
        ],
    );
}

#[test]
fn verify_served_must_name_an_npm_package_already_published_with_other_contents() {
    let (base, artifacts) = setup("served-already-npm");
    let file = npm_main_file();
    write_pre_state(&base, "npm", 1, &[&file]);
    let served = write_served(&base, &served(), &artifacts);
    rebuild_served(&served, &file, |s| {
        s.insert("README.md".into(), b"# another readme\n".to_vec());
    });
    assert_named(
        &verify(&base, &artifacts, &served),
        &[
            &file,
            "was already published, and its README.md differs from the built one",
        ],
    );
}

#[test]
fn verify_served_must_pass_a_crate_differing_only_in_cargo_vcs_info() {
    let (base, artifacts) = setup("served-crate-vcs");
    let file = crate_file("nmax");
    write_pre_state(&base, "crates", 1, &[&file]);
    let served = write_served(&base, &served(), &artifacts);
    rebuild_served(&served, &file, |s| {
        s.insert(
            ".cargo_vcs_info.json".into(),
            vcs_info("crates/nmax/", OTHER),
        );
    });
    assert_verified(&verify(&base, &artifacts, &served));
}

#[test]
fn verify_served_must_name_a_crate_differing_outside_cargo_vcs_info() {
    let (base, artifacts) = setup("served-crate-contents");
    let file = crate_file("nmax");
    write_pre_state(&base, "crates", 1, &[&file]);
    let served = write_served(&base, &served(), &artifacts);
    rebuild_served(&served, &file, |s| {
        s.insert("src/lib.rs".into(), b"// changed\n".to_vec());
    });
    assert_named(
        &verify(&base, &artifacts, &served),
        &[
            &file,
            "src/lib.rs differs between the served and the built crate",
        ],
    );
}

#[test]
fn verify_served_must_read_the_first_attempts_pre_state() {
    let (base, artifacts) = setup("served-attempts");
    let file = gem_file("aarch64-linux");
    // Attempt 1 found the gem missing and published it; attempt 2, a re-run,
    // found it there. The served gem is not the one built: the sha check of
    // what this run published must name it.
    write_pre_state(&base, "rubygems", 2, &[&file]);
    let served = write_served(&base, &served(), &artifacts);
    rebuild_served(&served, &file, |stage| {
        stage.insert("README.md".into(), b"# not the built gem\n".to_vec());
    });
    let served_sha = sha256(&served.join("files").join(&file));
    assert_named(
        &verify(&base, &artifacts, &served),
        &[
            &file,
            &format!("RubyGems serves sha256 {served_sha}, not the built"),
        ],
    );
}

// Malformed archives, built by hand: a tar from tar_of (ustar headers), a
// zip from Python's zipfile (zip_of), a gem's outer tar from its members.

/// A ustar archive of `entries` (path, type flag, body), with its two
/// end-of-archive blocks.
fn tar_of(entries: &[(&str, u8, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    for (path, flag, body) in entries {
        let mut h = [0u8; 512];
        h[..path.len()].copy_from_slice(path.as_bytes());
        h[100..108].copy_from_slice(b"0000644\0");
        h[108..116].copy_from_slice(b"0000000\0");
        h[116..124].copy_from_slice(b"0000000\0");
        h[124..136].copy_from_slice(format!("{:011o}\0", body.len()).as_bytes());
        h[136..148].copy_from_slice(b"00000000000\0");
        h[148..156].copy_from_slice(b"        ");
        h[156] = *flag;
        h[257..263].copy_from_slice(b"ustar\0");
        h[263..265].copy_from_slice(b"00");
        let sum: u32 = h.iter().map(|&b| u32::from(b)).sum();
        h[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
        out.extend_from_slice(&h);
        out.extend_from_slice(body);
        out.resize(out.len().div_ceil(512) * 512, 0);
    }
    out.extend_from_slice(&[0u8; 1024]);
    out
}

fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut child = common::spawn(
        Command::new("gzip")
            .args(["-c", "-n"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped()),
    )
    .unwrap();
    std::io::Write::write_all(&mut child.stdin.take().unwrap(), bytes).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    out.stdout
}

/// The npm main package's files as tar entries under `package/`.
fn npm_main_entries() -> Vec<(String, u8, Vec<u8>)> {
    npm_main_stage()
        .into_iter()
        .map(|(path, bytes)| (format!("package/{path}"), b'0', bytes))
        .collect()
}

/// Writes the npm main package to `dir` as a gzipped tar of `entries`.
fn write_npm_main(dir: &Path, entries: &[(String, u8, Vec<u8>)]) {
    std::fs::write(dir.join(npm_main_file()), gzip(&tar_entries(entries))).unwrap();
}

fn tar_entries(entries: &[(String, u8, Vec<u8>)]) -> Vec<u8> {
    let refs: Vec<(&str, u8, &[u8])> = entries
        .iter()
        .map(|(p, f, b)| (p.as_str(), *f, b.as_slice()))
        .collect();
    tar_of(&refs)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A zip of `entries` (path, bytes, method: stored, deflated or bzip2),
/// written by Python's zipfile, which keeps any name and any duplicate.
fn zip_of(out: &Path, entries: &[(String, Vec<u8>, &str)]) {
    let spec: Vec<Value> = entries
        .iter()
        .map(|(p, b, m)| json!([p, hex(b), m]))
        .collect();
    let spec_file = scratch().join("spec.json");
    std::fs::write(&spec_file, Value::Array(spec).to_string()).unwrap();
    run(Command::new("python")
        .arg("-I")
        .arg("-c")
        .arg(
            r#"import json, sys, warnings, zipfile
warnings.simplefilter("ignore")
methods = {"stored": zipfile.ZIP_STORED, "deflated": zipfile.ZIP_DEFLATED, "bzip2": zipfile.ZIP_BZIP2}
with zipfile.ZipFile(sys.argv[2], "w") as z:
    for name, data, method in json.load(open(sys.argv[1])):
        info = zipfile.ZipInfo(name, date_time=(2026, 1, 1, 0, 0, 0))
        info.compress_type = methods[method]
        z.writestr(info, bytes.fromhex(data))"#,
        )
        .arg(&spec_file)
        .arg(out));
}

/// A wheel's files as zip entries, deflated, with `change` applied.
fn wheel_entries(
    file: &str,
    change: impl FnOnce(&mut Stage),
) -> Vec<(String, Vec<u8>, &'static str)> {
    let mut s = stage(&entry(file));
    change(&mut s);
    s.into_iter().map(|(p, b)| (p, b, "deflated")).collect()
}

fn u16_at(b: &[u8], at: usize) -> usize {
    usize::from(b[at]) | usize::from(b[at + 1]) << 8
}

fn u32_at(b: &[u8], at: usize) -> usize {
    u16_at(b, at) | u16_at(b, at + 2) << 16
}

/// The offset of each central directory entry of a zip, with its name.
fn zip_directory(bytes: &[u8]) -> Vec<(usize, String)> {
    let end = (0..=bytes.len() - 22)
        .rev()
        .find(|&i| bytes[i..i + 4] == [0x50, 0x4b, 0x05, 0x06])
        .unwrap();
    let mut at = u32_at(bytes, end + 16);
    let mut found = Vec::new();
    for _ in 0..u16_at(bytes, end + 10) {
        let name_len = u16_at(bytes, at + 28);
        found.push((
            at,
            String::from_utf8_lossy(&bytes[at + 46..at + 46 + name_len]).into_owned(),
        ));
        at += 46 + name_len + u16_at(bytes, at + 30) + u16_at(bytes, at + 32);
    }
    found
}

fn zip_entry(bytes: &[u8], name: &str) -> usize {
    zip_directory(bytes)
        .into_iter()
        .find(|(_, n)| n == name)
        .unwrap_or_else(|| panic!("no {name} in the zip"))
        .0
}

/// A good gem's outer members: metadata.gz, data.tar.gz, checksums.yaml.gz.
fn gem_outer(file: &str) -> BTreeMap<String, Vec<u8>> {
    let dir = scratch();
    run(Command::new("tar")
        .arg("-xf")
        .arg(good().join(file))
        .arg("-C")
        .arg(&dir));
    let members: BTreeMap<String, Vec<u8>> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|f| {
            let f = f.unwrap();
            (
                f.file_name().into_string().unwrap(),
                std::fs::read(f.path()).unwrap(),
            )
        })
        .collect();
    assert_eq!(
        members.keys().map(String::as_str).collect::<Vec<_>>(),
        ["checksums.yaml.gz", "data.tar.gz", "metadata.gz"]
    );
    members
}

fn write_gem_outer(dir: &Path, file: &str, members: &BTreeMap<String, Vec<u8>>) {
    let entries: Vec<(String, u8, Vec<u8>)> = members
        .iter()
        .map(|(p, b)| (p.clone(), b'0', b.clone()))
        .collect();
    std::fs::write(dir.join(file), tar_entries(&entries)).unwrap();
}

#[test]
fn artifact_check_must_name_a_truncated_tar() {
    let dir = artifacts("tar-truncated");
    let entries = npm_main_entries();
    let first = entries[0].0.clone();
    assert!(entries[0].2.len() > 10);
    let mut bytes = tar_entries(&entries);
    bytes.truncate(512 + 10);
    std::fs::write(dir.join(npm_main_file()), gzip(&bytes)).unwrap();
    assert_refused(
        &dir,
        &check(&dir),
        &[&npm_main_file(), &format!("tar: {first} is truncated")],
    );
}

#[test]
fn artifact_check_must_name_a_tar_without_its_end_blocks() {
    let dir = artifacts("tar-no-end");
    let mut bytes = tar_entries(&npm_main_entries());
    bytes.truncate(bytes.len() - 1024);
    std::fs::write(dir.join(npm_main_file()), gzip(&bytes)).unwrap();
    assert_refused(
        &dir,
        &check(&dir),
        &[&npm_main_file(), "tar: no end-of-archive blocks"],
    );
}

/// Refuses the npm main package holding one more tar entry of type `flag`.
fn assert_tar_type_refused(name: &str, flag: u8) {
    let dir = artifacts(name);
    let mut entries = npm_main_entries();
    entries.push((
        "package/odd".into(),
        flag,
        b"30 path=package/long\n".to_vec(),
    ));
    write_npm_main(&dir, &entries);
    assert_refused(
        &dir,
        &check(&dir),
        &[
            &npm_main_file(),
            &format!(
                "tar: package/odd has type '{}', not a file or directory",
                flag as char
            ),
        ],
    );
}

#[test]
fn artifact_check_must_name_a_tar_symlink() {
    assert_tar_type_refused("tar-symlink", b'2');
}

#[test]
fn artifact_check_must_name_a_tar_hardlink() {
    assert_tar_type_refused("tar-hardlink", b'1');
}

#[test]
fn artifact_check_must_name_a_tar_pax_header() {
    assert_tar_type_refused("tar-pax", b'x');
}

#[test]
fn artifact_check_must_name_a_tar_gnu_long_name() {
    assert_tar_type_refused("tar-gnu-long", b'L');
}

#[test]
fn artifact_check_must_name_a_path_twice_in_a_tar() {
    let dir = artifacts("tar-duplicate");
    let mut entries = npm_main_entries();
    let again = entries[0].clone();
    entries.push(again);
    write_npm_main(&dir, &entries);
    assert_refused(
        &dir,
        &check(&dir),
        &[
            &npm_main_file(),
            &format!("tar: {} appears twice", entries[0].0),
        ],
    );
}

#[test]
fn artifact_check_must_name_a_member_outside_package() {
    let dir = artifacts("outside-package");
    let mut entries = npm_main_entries();
    entries.push(("other/index.js".into(), b'0', b"x".to_vec()));
    write_npm_main(&dir, &entries);
    assert_refused(
        &dir,
        &check(&dir),
        &[&npm_main_file(), "other/index.js is outside package/"],
    );
}

#[test]
fn artifact_check_must_name_a_member_outside_the_crate_prefix() {
    let dir = artifacts("outside-crate");
    let file = crate_file("nmax-core");
    let prefix = format!("nmax-core-{VERSION}/");
    let mut entries: Vec<(String, u8, Vec<u8>)> = crate_stage("nmax-core")
        .into_iter()
        .map(|(p, b)| (format!("{prefix}{p}"), b'0', b))
        .collect();
    entries.push(("nmax-core-0.5.0/src/lib.rs".into(), b'0', b"x".to_vec()));
    std::fs::write(dir.join(&file), gzip(&tar_entries(&entries))).unwrap();
    assert_refused(
        &dir,
        &check(&dir),
        &[
            &file,
            &format!("nmax-core-0.5.0/src/lib.rs is outside {prefix}"),
        ],
    );
}

#[test]
fn artifact_check_must_name_a_zip_member_compressed_otherwise() {
    let dir = artifacts("zip-bzip2");
    let file = wheel_file("manylinux_2_28_x86_64");
    let mut entries = wheel_entries(&file, |_| {});
    entries
        .iter_mut()
        .find(|e| e.0 == "nmax/__init__.py")
        .unwrap()
        .2 = "bzip2";
    zip_of(&dir.join(&file), &entries);
    assert_refused(
        &dir,
        &check(&dir),
        &[&file, "zip: nmax/__init__.py uses compression method 12"],
    );
}

#[test]
fn artifact_check_must_name_a_path_twice_in_a_zip() {
    let dir = artifacts("zip-duplicate");
    let file = wheel_file("manylinux_2_28_x86_64");
    let mut entries = wheel_entries(&file, |_| {});
    entries.push(("nmax/__init__.py".into(), b"# again\n".to_vec(), "deflated"));
    zip_of(&dir.join(&file), &entries);
    assert_refused(
        &dir,
        &check(&dir),
        &[&file, "zip: nmax/__init__.py appears twice"],
    );
}

#[test]
fn artifact_check_must_name_a_zip_member_inflating_to_another_size() {
    let dir = artifacts("zip-size");
    let file = wheel_file("manylinux_2_28_x86_64");
    zip_of(&dir.join(&file), &wheel_entries(&file, |_| {}));
    let mut bytes = std::fs::read(dir.join(&file)).unwrap();
    let at = zip_entry(&bytes, "nmax/_core.abi3.so");
    let size = u32_at(&bytes, at + 24);
    bytes[at + 24..at + 28].copy_from_slice(&u32::try_from(size + 1).unwrap().to_le_bytes());
    std::fs::write(dir.join(&file), bytes).unwrap();
    assert_refused(
        &dir,
        &check(&dir),
        &[
            &file,
            &format!(
                "zip: nmax/_core.abi3.so inflates to {size} bytes, not the {} its directory records",
                size + 1
            ),
        ],
    );
}

#[test]
fn artifact_check_must_name_a_member_climbing_out_of_the_archive() {
    let dir = artifacts("zip-dotdot");
    let file = wheel_file("manylinux_2_28_x86_64");
    let mut entries = wheel_entries(&file, |_| {});
    entries.push(("nmax/../../evil.py".into(), b"x".to_vec(), "deflated"));
    zip_of(&dir.join(&file), &entries);
    assert_refused(
        &dir,
        &check(&dir),
        &[&file, "member nmax/../../evil.py leaves the archive"],
    );
}

#[test]
fn artifact_check_must_name_an_absolute_member() {
    let dir = artifacts("zip-absolute");
    let file = wheel_file("manylinux_2_28_x86_64");
    let mut entries = wheel_entries(&file, |_| {});
    entries.push(("/etc/evil.py".into(), b"x".to_vec(), "deflated"));
    zip_of(&dir.join(&file), &entries);
    assert_refused(
        &dir,
        &check(&dir),
        &[&file, "member /etc/evil.py leaves the archive"],
    );
}

#[test]
fn artifact_check_must_name_a_gem_without_data_tar_gz() {
    let dir = artifacts("gem-no-data");
    let file = gem_file("x86_64-linux");
    let mut members = gem_outer(&file);
    members.remove("data.tar.gz").unwrap();
    write_gem_outer(&dir, &file, &members);
    assert_refused(
        &dir,
        &check(&dir),
        &[&file, "not a gem: it holds no data.tar.gz"],
    );
}

#[test]
fn artifact_check_must_name_an_unexpected_outer_gem_member() {
    let dir = artifacts("gem-outer-extra");
    let file = gem_file("x86_64-linux");
    let mut members = gem_outer(&file);
    members.insert("extra.txt".into(), b"x".to_vec());
    write_gem_outer(&dir, &file, &members);
    assert_refused(
        &dir,
        &check(&dir),
        &[
            &file,
            "the gem holds extra.txt, besides metadata.gz, data.tar.gz and checksums.yaml.gz",
        ],
    );
}

#[test]
fn artifact_check_must_name_the_build_root_in_a_gems_metadata() {
    let dir = artifacts("gem-metadata-root");
    let file = gem_file("aarch64-linux");
    let built_in = format!("{}/bindings/ruby", root().display());
    gem_spec(
        &stage(&entry(&file)),
        "aarch64-linux",
        VERSION,
        &built_in,
        &dir.join(&file),
    );
    assert_refused(
        &dir,
        &check(&dir),
        &[&format!("{file}/metadata.gz"), &built_in],
    );
}

#[test]
fn artifact_check_must_name_an_addons_build_json_from_another_commit() {
    let dir = artifacts("node-commit");
    let file = npm_file("linux-x64-gnu");
    rebuild(&dir, &file, |s| {
        s.insert("build.json".into(), node_build_json("linux-x64", OTHER));
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[
            &file,
            &format!("build.json records commit {OTHER}, not {COMMIT}"),
        ],
    );
}

#[test]
fn artifact_check_must_name_an_addons_build_json_at_another_version() {
    let dir = artifacts("node-version");
    let file = npm_file("linux-x64-gnu");
    rebuild(&dir, &file, |s| {
        s.insert(
            "build.json".into(),
            serde_json::to_vec(
                &json!({ "version": "0.5.0", "commit": COMMIT, "platform": "linux-x64" }),
            )
            .unwrap(),
        );
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[&file, "build.json records version 0.5.0, not 0.6.0"],
    );
}

#[test]
fn artifact_check_must_name_a_gemspec_at_another_version() {
    let dir = artifacts("gemspec-version");
    let file = gem_file("x86_64-linux");
    gem_spec(
        &stage(&entry(&file)),
        "x86_64-linux",
        "0.5.0",
        "",
        &dir.join(&file),
    );
    assert_refused(
        &dir,
        &check(&dir),
        &[&file, "the gemspec records version 0.5.0, not 0.6.0"],
    );
}

#[test]
fn artifact_check_must_name_a_gems_build_json_at_another_version() {
    let dir = artifacts("gem-build-version");
    let file = gem_file("x86_64-linux");
    rebuild(&dir, &file, |s| {
        s.insert(
            "lib/nmax/build.json".into(),
            serde_json::to_vec(
                &json!({ "version": "0.5.0", "commit": COMMIT, "abis": minors(), "platform": "x86_64-linux" }),
            )
            .unwrap(),
        );
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[
            &file,
            "lib/nmax/build.json records version 0.5.0, not 0.6.0",
        ],
    );
}

#[test]
fn artifact_check_must_name_a_gems_build_json_for_another_platform() {
    let dir = artifacts("gem-build-platform");
    let file = gem_file("x86_64-linux");
    rebuild(&dir, &file, |s| {
        s.insert(
            "lib/nmax/build.json".into(),
            gem_build_json("aarch64-linux", COMMIT),
        );
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[
            &file,
            "lib/nmax/build.json records platform aarch64-linux, not x86_64-linux",
        ],
    );
}

#[test]
fn artifact_check_must_name_a_fallback_gems_build_json_naming_a_platform() {
    let dir = artifacts("fallback-platform");
    let file = format!("techycorp-nmax-{VERSION}.gem");
    rebuild(&dir, &file, |s| {
        s.insert(
            "lib/nmax/build.json".into(),
            serde_json::to_vec(&json!({ "version": VERSION, "platform": "x86_64-linux" })).unwrap(),
        );
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[
            &file,
            "lib/nmax/build.json records platform x86_64-linux, not null",
        ],
    );
}

#[test]
fn artifact_check_must_name_an_optional_dependency_on_no_platform_package() {
    let dir = artifacts("pins-extra");
    let file = npm_main_file();
    rebuild(&dir, &file, |s| {
        let mut extra = pins(VERSION);
        extra["@techycorp/nmax-win32-x64-msvc"] = json!(VERSION);
        s.insert("package.json".into(), main_package_json(extra));
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[
            &file,
            "optionalDependencies pins @techycorp/nmax-win32-x64-msvc, which is no platform package",
        ],
    );
}

const RUNNER_ROOT: &str = "/home/runner/work/nullius-maximus/nullius-maximus";

#[test]
fn artifact_check_must_name_a_second_build_root_in_a_text_member() {
    let dir = artifacts("second-root-text");
    let file = npm_main_file();
    let script = npm_main_stage()
        .into_keys()
        .find(|p| p.ends_with(".js"))
        .unwrap();
    let leak = format!("// {RUNNER_ROOT}/bindings/node/ts/src/index.ts\n");
    rebuild(&dir, &file, |s| {
        s.insert(script.clone(), leak.clone().into_bytes());
    });
    let repo = root().display().to_string();
    assert_refused(
        &dir,
        &check_with(&dir, &["--build-root", &repo, "--build-root", RUNNER_ROOT]),
        &[&format!("{file}/{script}"), RUNNER_ROOT],
    );
}

#[test]
fn artifact_check_must_name_a_second_build_root_in_a_native_library() {
    let dir = artifacts("second-root-native");
    let file = gem_file("x86_64-linux");
    let leak = "/opt/builder/nmax/crates/nmax-core/src/lib.rs";
    rebuild(&dir, &file, |s| {
        s.get_mut("lib/nmax/3.1/nmax.so")
            .unwrap()
            .extend_from_slice(format!("{leak}\0").as_bytes());
    });
    let repo = root().display().to_string();
    assert_refused(
        &dir,
        &check_with(
            &dir,
            &["--build-root", &repo, "--build-root", "/opt/builder/nmax"],
        ),
        &[&format!("{file}/lib/nmax/3.1/nmax.so"), leak],
    );
}

#[test]
fn artifact_check_must_name_a_mach_o_addon_built_for_x86_64() {
    let dir = artifacts("macho-arch");
    let file = npm_file("darwin-arm64");
    rebuild(&dir, &file, |s| {
        s.insert(
            "nmax.darwin-arm64.node".into(),
            macho_for("x86_64", "11.0", COMMIT),
        );
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[
            &format!("{file}/nmax.darwin-arm64.node"),
            "is built for x86_64, not arm64",
        ],
    );
}

#[test]
fn artifact_check_must_read_a_crate_version_after_an_array() {
    let dir = artifacts("cargo-toml-array");
    let file = crate_file("nmax-html");
    rebuild(&dir, &file, |s| {
        s.insert(
            "Cargo.toml".into(),
            format!("[package]\nname = \"nmax-html\"\nauthors = [\"Joe <x@example.com>\"]\nversion = \"{VERSION}\"\n")
                .into_bytes(),
        );
    });
    let out = check(&dir);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "artifact-check: ok (18 artifacts)\n");
}

#[test]
fn artifact_check_must_name_a_tool_refusing_without_a_message() {
    let dir = artifacts("silent-tool");
    let bin = scratch();
    let ruby = bin.join("ruby");
    write_exec(&ruby, "#!/bin/sh\nexit 1\n");
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let out = output_within(
        Command::new(root().join("scripts/release/artifact-check"))
            .arg(&dir)
            .arg(VERSION)
            .arg(COMMIT)
            .args(["--node-glibc-floor", "2.17"])
            .args(["--gem-glibc-floor", "2.17", "--manifest"])
            .arg(manifest_path(&dir))
            .env("PATH", path),
    );
    assert_refused(
        &dir,
        &out,
        &["native-check refused (exit 1) without a message"],
    );
}

#[test]
fn artifact_check_must_name_a_missing_license() {
    let dir = artifacts("license-missing");
    let file = wheel_file("manylinux_2_28_x86_64");
    let member = info("licenses/LICENSE");
    rebuild(&dir, &file, |s| {
        s.remove(&member).unwrap();
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[
            &file,
            &format!("ships no {member}, the copy of bindings/python/LICENSE"),
        ],
    );
}

#[test]
fn artifact_check_must_name_a_subdirectory_as_extra() {
    let dir = artifacts("subdirectory");
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    assert_refused(
        &dir,
        &check(&dir),
        &["the directory holds sub/, which expected.txt doesn't list"],
    );
}

/// A served directory whose registry document for `file` lacks its digest.
fn served_without_digest(name: &str, file: &str) -> (PathBuf, PathBuf, PathBuf) {
    let (base, artifacts) = setup(name);
    let served = write_served(&base, &served(), &artifacts);
    let e = entry(file);
    match e.registry.as_str() {
        "pypi" => {
            let mut doc = read_json(&served.join("pypi.json"));
            for url in doc["urls"].as_array_mut().unwrap() {
                if url["filename"] == file {
                    url["digests"]
                        .as_object_mut()
                        .unwrap()
                        .remove("sha256")
                        .unwrap();
                }
            }
            write_json(&served.join("pypi.json"), &doc);
        }
        "rubygems" => {
            let mut doc = read_json(&served.join("rubygems.json"));
            for v in doc.as_array_mut().unwrap() {
                if v["number"] == VERSION && v["platform"] == e.key.as_deref().unwrap() {
                    v.as_object_mut().unwrap().remove("sha").unwrap();
                }
            }
            write_json(&served.join("rubygems.json"), &doc);
        }
        "npm" => {
            let path = served
                .join("npm")
                .join(format!("{}.json", file.trim_end_matches(".tgz")));
            let mut doc = read_json(&path);
            doc["dist"]
                .as_object_mut()
                .unwrap()
                .remove("integrity")
                .unwrap();
            write_json(&path, &doc);
        }
        "crates" => {
            let path = served.join("crates").join(format!("{}.json", e.name));
            let mut doc = read_json(&path);
            doc["version"]
                .as_object_mut()
                .unwrap()
                .remove("checksum")
                .unwrap();
            write_json(&path, &doc);
        }
        other => panic!("{other}"),
    }
    (base, artifacts, served)
}

#[test]
fn verify_served_must_name_a_gem_rubygems_lists_without_a_sha() {
    let file = gem_file("x86_64-linux");
    let (base, artifacts, served) = served_without_digest("served-no-sha", &file);
    let gem = served.join("files").join(&file);
    let mut bytes = std::fs::read(&gem).unwrap();
    bytes.extend_from_slice(b"appended");
    std::fs::write(&gem, bytes).unwrap();
    assert_named(
        &verify(&base, &artifacts, &served),
        &[&file, "RubyGems lists no sha"],
    );
}

#[test]
fn verify_served_must_name_a_wheel_pypi_lists_without_a_sha256() {
    let file = wheel_file("macosx_11_0_arm64");
    let (base, artifacts, served) = served_without_digest("served-no-sha256", &file);
    assert_named(
        &verify(&base, &artifacts, &served),
        &[&file, "PyPI lists no digests.sha256"],
    );
}

#[test]
fn verify_served_must_name_a_package_npm_lists_without_an_integrity() {
    let file = npm_file("darwin-arm64");
    let (base, artifacts, served) = served_without_digest("served-no-integrity", &file);
    assert_named(
        &verify(&base, &artifacts, &served),
        &[&file, "npm lists no dist.integrity"],
    );
}

#[test]
fn verify_served_must_name_a_crate_crates_io_lists_without_a_checksum() {
    let file = crate_file("nmax-fetch");
    let (base, artifacts, served) = served_without_digest("served-no-checksum", &file);
    assert_named(
        &verify(&base, &artifacts, &served),
        &[&file, "crates.io lists no version.checksum"],
    );
}

#[test]
fn verify_served_must_name_a_manifest_commit_that_is_no_commit_hash() {
    let (base, artifacts) = setup("served-bad-commit");
    let mut manifest = good_manifest().clone();
    manifest["commit"] = json!("abc");
    std::fs::write(base.join("manifest.json"), manifest.to_string()).unwrap();
    let served = write_served(&base, &served(), &artifacts);
    assert_named(
        &verify(&base, &artifacts, &served),
        &["the manifest's commit abc isn't a full commit hash"],
    );
}

#[test]
fn artifact_check_must_name_optional_dependencies_that_are_no_object() {
    let dir = artifacts("pins-not-object");
    let file = npm_main_file();
    rebuild(&dir, &file, |s| {
        s.insert("package.json".into(), main_package_json(json!(VERSION)));
    });
    assert_refused(
        &dir,
        &check(&dir),
        &[&file, "package.json's optionalDependencies is no object"],
    );
}

#[test]
fn artifact_check_must_name_a_mach_o_leak_once() {
    let dir = artifacts("macho-leak-once");
    let file = npm_file("darwin-arm64");
    let leak = "/Users/x/leak.rs";
    rebuild(&dir, &file, |s| {
        let mut bytes = macho("11.0", COMMIT);
        bytes.extend_from_slice(format!("\0{leak}\0").as_bytes());
        s.insert("nmax.darwin-arm64.node".into(), bytes);
    });
    let out = check(&dir);
    assert_refused(
        &dir,
        &out,
        &[&format!("{file}/nmax.darwin-arm64.node"), leak],
    );
    let naming: Vec<String> = stderr(&out)
        .lines()
        .filter(|l| l.contains(leak))
        .map(str::to_string)
        .collect();
    assert_eq!(naming.len(), 1, "{naming:#?}");
}
