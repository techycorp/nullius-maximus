//! `scripts/path-check` and `scripts/remap-rustflags` (P2's plan, 2.6).
//!
//! path-check names every printable run of a file's bytes that holds a
//! build-machine path: the repo root (as given and resolved), cargo home, the
//! rustc sysroot, a cargo registry or rustup toolchain anywhere, or a home,
//! temp or container directory. Each refusal's fixture holds a path only its
//! own pattern catches, and the clean fixture (only remapped paths) is the
//! positive control. With `--expect-remapped` a file must also hold a
//! remapped path, so an empty or path-free file can't pass as remapped.
//!
//! remap-rustflags prints the `--remap-path-prefix` flags the native builds
//! pass to rustc: the repo root from the script's own location, cargo home
//! and the sysroot, ascending by prefix length (rustc applies the last
//! matching remap), refusing a path holding whitespace.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn tmp(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("path-check-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A file in `dir` holding each of `strings` between NUL and binary bytes, as
/// a library holds its strings; returns its path and each string's offset.
fn fixture(dir: &Path, strings: &[&str]) -> (PathBuf, Vec<usize>) {
    let mut bytes = vec![0x7f, b'E', b'L', b'F', 0, 1, 2, 0xff];
    let mut offsets = Vec::new();
    for s in strings {
        bytes.extend_from_slice(&[0, 0xfe, 0]);
        offsets.push(bytes.len());
        bytes.extend_from_slice(s.as_bytes());
        bytes.extend_from_slice(&[0, 0x80, 0x01]);
    }
    let path = dir.join("lib.so");
    std::fs::write(&path, bytes).unwrap();
    (path, offsets)
}

/// PATH with a directory first holding a `rustc` that prints `sysroot` for
/// `--print sysroot`, or fails when `sysroot` is None.
fn fake_rustc(name: &str, sysroot: Option<&str>) -> String {
    let dir = tmp(name);
    let body = match sysroot {
        Some(s) => format!("#!/bin/sh\necho {s}\n"),
        None => "#!/bin/sh\necho 'error: no toolchain' >&2\nexit 1\n".to_string(),
    };
    let rustc = dir.join("rustc");
    std::fs::write(&rustc, body).unwrap();
    std::fs::set_permissions(&rustc, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    format!("{}:{}", dir.display(), std::env::var("PATH").unwrap())
}

/// path-check with `args`, and PATH replaced by `path` when given.
fn path_check_with(args: &[&str], path: Option<&str>) -> Output {
    let mut cmd = Command::new(root().join("scripts/path-check"));
    cmd.args(args);
    if let Some(p) = path {
        cmd.env("PATH", p);
    }
    cmd.output().unwrap()
}

/// path-check with `args` and the given sysroot, so no rustc runs.
fn path_check_args(args: &[&str]) -> Output {
    let mut all = vec!["--root", "/opt/build", "--sysroot", "/opt/s"];
    all.extend_from_slice(args);
    path_check_with(&all, None)
}

fn no_remapped_path(file: &Path) -> String {
    format!(
        "path-check: {}: holds no remapped path (/nmax/ or /cargo/registry/), so it can't show the remap ran\n",
        file.display()
    )
}

fn path_check(root: &Path, files: &[&Path], cargo_home: Option<&str>) -> Output {
    let mut cmd = Command::new(self::root().join("scripts/path-check"));
    cmd.arg("--root").arg(root).args(files);
    if let Some(home) = cargo_home {
        cmd.env("CARGO_HOME", home);
    }
    cmd.output().unwrap()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

/// Asserts path-check refused `file` for `leak` at `offset`, and nothing else.
fn assert_named(out: &Output, file: &Path, offset: usize, leak: &str) {
    assert_eq!(
        stderr(out),
        format!(
            "path-check: {}: {offset}: {leak}\npath-check: 1 build-machine path in 1 file\n",
            file.display()
        )
    );
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn path_check_must_name_a_root_it_is_given_outside_any_home_dir() {
    let dir = tmp("opt-root");
    let leak = "/opt/build/crates/nmax/src/lib.rs";
    let (file, at) = fixture(&dir, &["/nmax/crates/x.rs", leak]);
    assert_named(
        &path_check(Path::new("/opt/build"), &[&file], None),
        &file,
        at[1],
        leak,
    );
}

#[test]
fn path_check_must_name_a_cargo_registry_path_anywhere() {
    let dir = tmp("cargo");
    let leak = "/opt/someone/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/serde-1.0.230/src/de/mod.rs";
    let (file, at) = fixture(&dir, &[leak]);
    assert_named(
        &path_check(Path::new("/opt/build"), &[&file], None),
        &file,
        at[0],
        leak,
    );
}

#[test]
fn path_check_must_name_a_path_under_cargo_home_outside_any_home_dir() {
    let dir = tmp("cargo-home");
    let leak = "/opt/cargohome/git/checkouts/ring-1/src/lib.rs";
    let (file, at) = fixture(&dir, &[leak]);
    assert_named(
        &path_check(Path::new("/opt/build"), &[&file], Some("/opt/cargohome")),
        &file,
        at[0],
        leak,
    );
}

#[test]
fn path_check_must_name_a_rustup_sysroot_path_anywhere() {
    let dir = tmp("sysroot");
    let leak = "/opt/rust/.rustup/toolchains/1.99.1-x86_64-unknown-linux-gnu/lib/rustlib/src/rust/library/core/src/fmt/mod.rs";
    let (file, at) = fixture(&dir, &[leak]);
    assert_named(
        &path_check(Path::new("/opt/build"), &[&file], None),
        &file,
        at[0],
        leak,
    );
}

#[test]
fn path_check_must_name_a_container_cargo_home_or_rustup_and_a_temp_dir() {
    for leak in [
        "/Users/someone/work/nmax/crates/nmax/src/lib.rs",
        "/usr/local/rustup/toolchains/1.99.1-x86_64-unknown-linux-gnu/lib/rustlib/src/rust/library/std/src/lib.rs",
        "/root/.rustup-x/toolchains/lib.rs",
        "/usr/local/cargo/git/checkouts/a-1/src/lib.rs",
        "/root/.cargo/git/checkouts/a-1/src/lib.rs",
        "/github/workspace/crates/nmax/src/lib.rs",
        "/tmp/build/crates/nmax/src/lib.rs",
        "/private/var/folders/x/T/build/src/lib.rs",
        "/var/folders/x/T/build/src/lib.rs",
        // Named by the /tmp/ pattern, which every /var/tmp/ path holds.
        "/var/tmp/build/src/lib.rs",
    ] {
        let dir = tmp("container");
        let (file, at) = fixture(&dir, &[leak]);
        assert_named(
            &path_check(Path::new("/opt/build"), &[&file], None),
            &file,
            at[0],
            leak,
        );
    }
}

#[test]
fn path_check_must_name_a_path_under_the_sysroot_it_is_given() {
    let dir = tmp("given-sysroot");
    let leak = "/opt/given-sysroot/lib/rustlib/src/rust/library/core/src/fmt/mod.rs";
    let (file, at) = fixture(&dir, &[leak]);
    let out = path_check_with(
        &[
            "--root",
            "/opt/build",
            "--sysroot",
            "/opt/given-sysroot",
            file.to_str().unwrap(),
        ],
        None,
    );
    assert_named(&out, &file, at[0], leak);
}

#[test]
fn path_check_must_name_a_path_under_the_sysroot_rustc_prints() {
    let dir = tmp("rustc-sysroot");
    let leak = "/opt/fake-sysroot/lib/rustlib/src/rust/library/core/src/fmt/mod.rs";
    let (file, at) = fixture(&dir, &[leak]);
    let path = fake_rustc("rustc-sysroot-bin", Some("/opt/fake-sysroot"));
    let out = path_check_with(
        &["--root", "/opt/build", file.to_str().unwrap()],
        Some(&path),
    );
    assert_named(&out, &file, at[0], leak);
}

#[test]
fn path_check_must_refuse_when_rustc_prints_no_sysroot() {
    let dir = tmp("no-sysroot");
    let (file, _) = fixture(&dir, &["/nmax/crates/x.rs"]);
    let path = fake_rustc("no-sysroot-bin", None);
    let out = path_check_with(
        &["--root", "/opt/build", file.to_str().unwrap()],
        Some(&path),
    );
    assert_eq!(
        stderr(&out),
        "path-check: rustc --print sysroot failed; pass --sysroot <dir>\n"
    );
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn path_check_must_take_both_forms_of_a_symlinked_root() {
    let dir = tmp("symlink-root");
    let real = dir.join("real");
    std::fs::create_dir_all(&real).unwrap();
    let link = dir.join("link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let out = path_check_with(
        &[
            "--root",
            link.to_str().unwrap(),
            "--sysroot",
            "/opt/s",
            "--print-patterns",
        ],
        None,
    );
    assert!(out.status.success(), "{}", stderr(&out));
    let patterns: Vec<String> = stdout(&out).lines().map(str::to_string).collect();
    let resolved = real.canonicalize().unwrap().display().to_string();
    assert_ne!(resolved, link.display().to_string());
    assert!(
        patterns.contains(&link.display().to_string()),
        "{patterns:?}"
    );
    assert!(patterns.contains(&resolved), "{patterns:?}");
    assert!(patterns.contains(&"/opt/s".to_string()), "{patterns:?}");
}

#[test]
fn path_check_expect_remapped_must_refuse_an_empty_file() {
    let dir = tmp("empty");
    let file = dir.join("lib.so");
    std::fs::write(&file, b"").unwrap();
    let out = path_check_args(&["--expect-remapped", file.to_str().unwrap()]);
    assert_eq!(stderr(&out), no_remapped_path(&file));
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn path_check_expect_remapped_must_refuse_a_file_without_a_remapped_path() {
    let dir = tmp("pathless");
    let (file, _) = fixture(
        &dir,
        &[
            "called `Option::unwrap()` on a `None` value",
            "/rustup/lib/x.rs",
        ],
    );
    let out = path_check_args(&["--expect-remapped", file.to_str().unwrap()]);
    assert_eq!(stderr(&out), no_remapped_path(&file));
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn path_check_expect_remapped_must_pass_a_file_holding_a_remapped_path() {
    for remapped in [
        "/cargo/registry/src/index.crates.io-x/a-1.0.0/src/lib.rs",
        "/nmax/crates/nmax-core/src/lib.rs",
    ] {
        let dir = tmp("remapped");
        let (file, _) = fixture(&dir, &[remapped]);
        let out = path_check_args(&["--expect-remapped", file.to_str().unwrap()]);
        assert!(out.status.success(), "{remapped}: {}", stderr(&out));
        assert_eq!(stdout(&out), "path-check: ok (1 file)\n");
    }
}

#[test]
fn path_check_must_pass_a_file_holding_only_remapped_paths() {
    let dir = tmp("clean");
    let (file, _) = fixture(
        &dir,
        &[
            "/nmax/crates/nmax-core/src/lib.rs",
            "/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/serde-1.0.230/src/de/mod.rs",
            "/rustup/lib/rustlib/src/rust/library/core/src/fmt/mod.rs",
            "called `Option::unwrap()` on a `None` value",
        ],
    );
    let out = path_check(&root(), &[&file], None);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "path-check: ok (1 file)\n");
}

// --root-only: text files, such as a crate's sources, hold home, cargo and
// temp paths in their test fixtures (crates/nmax-core/src/quote/own.rs,
// crates/nmax/src/quiet.rs), so scripts/release/artifact-check scans them
// for the build root only.

#[test]
fn path_check_root_only_must_name_a_path_under_the_root() {
    let dir = tmp("root-only-root");
    let leak = "/opt/build/crates/nmax/src/lib.rs";
    let (file, at) = fixture(&dir, &[leak]);
    let out = path_check_args(&["--root-only", file.to_str().unwrap()]);
    assert_named(&out, &file, at[0], leak);
}

#[test]
fn path_check_root_only_must_name_a_path_under_a_symlinked_roots_resolved_form() {
    let dir = tmp("root-only-symlink");
    let real = dir.join("real");
    std::fs::create_dir_all(&real).unwrap();
    let link = dir.join("link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let leak = format!("{}/src/lib.rs", real.canonicalize().unwrap().display());
    let (file, at) = fixture(&dir, &[&leak]);
    let out = path_check_with(
        &[
            "--root",
            link.to_str().unwrap(),
            "--root-only",
            file.to_str().unwrap(),
        ],
        None,
    );
    assert_named(&out, &file, at[0], &leak);
}

#[test]
fn path_check_root_only_must_pass_home_cargo_temp_and_sysroot_paths_outside_the_root() {
    let dir = tmp("root-only-control");
    let (file, _) = fixture(
        &dir,
        &[
            "file:///home/me/.cargo/registry/src/x-1.0.0/src/lib.rs",
            "/Users/me/.rustup/toolchains/stable/lib/x.rs",
            "/tmp/x",
            "/var/folders/xy/T/x",
            "/opt/s/lib/rustlib/src/rust/library/core/src/lib.rs",
        ],
    );
    let out = path_check_args(&["--root-only", file.to_str().unwrap()]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "path-check: ok (1 file)\n");
}

#[test]
fn path_check_root_only_must_run_no_rustc() {
    let dir = tmp("root-only-no-rustc");
    let (file, _) = fixture(&dir, &["called `Option::unwrap()` on a `None` value"]);
    let path = fake_rustc("root-only-no-rustc-bin", None);
    let out = path_check_with(
        &[
            "--root",
            "/opt/build",
            "--root-only",
            file.to_str().unwrap(),
        ],
        Some(&path),
    );
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(stdout(&out), "path-check: ok (1 file)\n");
}

// Several roots: the release scans artifacts built on several machines,
// each with its own checkout (scripts/release/artifact-check --build-root).

#[test]
fn path_check_must_name_a_path_under_each_root_it_is_given() {
    let dir = tmp("two-roots");
    let leak = "/opt/second/crates/nmax/src/lib.rs";
    let (file, at) = fixture(&dir, &[leak]);
    let out = path_check_with(
        &[
            "--root",
            "/opt/first",
            "--root",
            "/opt/second",
            "--sysroot",
            "/opt/s",
            file.to_str().unwrap(),
        ],
        None,
    );
    assert_named(&out, &file, at[0], leak);
}

#[test]
fn path_check_root_only_must_name_a_path_under_each_root_it_is_given() {
    let dir = tmp("two-roots-root-only");
    let leak = "/opt/second/crates/nmax/src/lib.rs";
    let (file, at) = fixture(&dir, &[leak]);
    let out = path_check_with(
        &[
            "--root",
            "/opt/first",
            "--root",
            "/opt/second",
            "--root-only",
            file.to_str().unwrap(),
        ],
        None,
    );
    assert_named(&out, &file, at[0], leak);
}

#[test]
fn path_check_must_name_at_most_five_paths_per_file_and_count_them_all() {
    let dir = tmp("many");
    let leaks: Vec<String> = (0..7)
        .map(|i| format!("/home/runner/work/f{i}.rs"))
        .collect();
    let refs: Vec<&str> = leaks.iter().map(String::as_str).collect();
    let (file, at) = fixture(&dir, &refs);
    let out = path_check(Path::new("/opt/build"), &[&file], None);
    let mut want: String = (0..5)
        .map(|i| format!("path-check: {}: {}: {}\n", file.display(), at[i], leaks[i]))
        .collect();
    want.push_str(&format!("path-check: {}: and 2 more\n", file.display()));
    want.push_str("path-check: 7 build-machine paths in 1 file\n");
    assert_eq!(stderr(&out), want);
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn path_check_must_refuse_running_without_a_root_or_a_file() {
    for args in [vec![], vec!["--root", "/opt/build"]] {
        let out = Command::new(root().join("scripts/path-check"))
            .args(&args)
            .output()
            .unwrap();
        assert_eq!(
            stderr(&out),
            "path-check: usage: path-check --root <dir> [--root <dir>]... [--sysroot <dir>] [--expect-remapped | --root-only] FILE... | --print-patterns\n"
        );
        assert_eq!(out.status.code(), Some(2));
    }
}

fn remap(script: &Path, cargo_home: &str, extra: &[(&str, &str)]) -> Output {
    let mut cmd = Command::new(script);
    cmd.env("CARGO_HOME", cargo_home);
    for (k, v) in extra {
        cmd.env(k, v);
    }
    cmd.output().unwrap()
}

/// The sysroot rustc reports in `dir`, as the script asks for it.
fn sysroot(dir: &Path) -> String {
    let out = Command::new("rustc")
        .args(["--print", "sysroot"])
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", stderr(&out));
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

/// The flags remap-rustflags must print for `roots` and `cargo_home`,
/// ascending by prefix length.
fn expected(roots: &[String], cargo_home: &str, sysroot: &str) -> Vec<String> {
    let mut pairs: Vec<(String, &str)> = roots.iter().map(|r| (r.clone(), "/nmax")).collect();
    for home in [cargo_home, "/root/.cargo", "/usr/local/cargo"] {
        pairs.push((home.to_string(), "/cargo"));
    }
    pairs.push((sysroot.to_string(), "/rustup"));
    pairs.sort_by(|a, b| a.0.len().cmp(&b.0.len()).then(a.0.cmp(&b.0)));
    pairs.dedup_by(|a, b| a.0 == b.0);
    pairs
        .into_iter()
        .map(|(from, to)| format!("--remap-path-prefix={from}={to}"))
        .collect()
}

fn repo_roots() -> Vec<String> {
    let logical = root().display().to_string();
    let physical = root().canonicalize().unwrap().display().to_string();
    if logical == physical {
        vec![physical]
    } else {
        vec![physical, logical]
    }
}

#[test]
fn remap_rustflags_must_print_root_cargo_home_and_sysroot_ascending_by_length() {
    let out = remap(&root().join("scripts/remap-rustflags"), "/x/cargo", &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    let lines: Vec<String> = stdout(&out).lines().map(str::to_string).collect();
    assert_eq!(
        lines,
        expected(&repo_roots(), "/x/cargo", &sysroot(&root()))
    );
}

#[test]
fn remap_rustflags_must_join_the_flags_with_spaces_for_rustflags() {
    let script = root().join("scripts/remap-rustflags");
    let out = Command::new(&script)
        .arg("--rustflags")
        .env("CARGO_HOME", "/x/cargo")
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", stderr(&out));
    let want = expected(&repo_roots(), "/x/cargo", &sysroot(&root())).join(" ");
    assert_eq!(stdout(&out), format!("{want}\n"));
}

#[test]
fn remap_rustflags_must_take_the_root_from_its_own_location_not_github_workspace() {
    let script = root().join("scripts/remap-rustflags");
    let plain = remap(&script, "/x/cargo", &[]);
    let elsewhere = remap(&script, "/x/cargo", &[("GITHUB_WORKSPACE", "/elsewhere")]);
    assert!(elsewhere.status.success(), "{}", stderr(&elsewhere));
    assert!(!stdout(&elsewhere).contains("/elsewhere"));
    assert_eq!(stdout(&elsewhere), stdout(&plain));
    assert!(stdout(&plain).contains(&format!("--remap-path-prefix={}=/nmax", repo_roots()[0])));
}

/// A copy of remap-rustflags at `<dir>/<name>/scripts/remap-rustflags`.
fn copy_script(dir: &Path, name: &str) -> PathBuf {
    let scripts = dir.join(name).join("scripts");
    std::fs::create_dir_all(&scripts).unwrap();
    let script = scripts.join("remap-rustflags");
    std::fs::copy(root().join("scripts/remap-rustflags"), &script).unwrap();
    script
}

#[test]
fn remap_rustflags_must_remap_both_paths_of_a_symlinked_root() {
    let dir = tmp("remap-symlink");
    copy_script(&dir, "real");
    std::os::unix::fs::symlink(dir.join("real"), dir.join("link")).unwrap();
    let out = remap(&dir.join("link/scripts/remap-rustflags"), "/x/cargo", &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    let physical = dir
        .join("real")
        .canonicalize()
        .unwrap()
        .display()
        .to_string();
    let logical = format!("{}/link", dir.canonicalize().unwrap().display());
    let roots = [physical, logical];
    assert_eq!(
        stdout(&out).lines().map(str::to_string).collect::<Vec<_>>(),
        expected(&roots, "/x/cargo", &sysroot(&dir.join("real")))
    );
}

#[test]
fn remap_rustflags_must_refuse_a_root_holding_whitespace() {
    let dir = tmp("remap-space");
    let script = copy_script(&dir, "with space");
    let out = remap(&script, "/x/cargo", &[]);
    let spaced = dir.join("with space").canonicalize().unwrap();
    assert_eq!(
        stderr(&out),
        format!(
            "remap-rustflags: {} holds whitespace, which RUSTFLAGS splits on; build from a path without it\n",
            spaced.display()
        )
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(stdout(&out), "");
}

#[test]
fn remap_rustflags_must_refuse_a_cargo_home_holding_whitespace() {
    let out = remap(&root().join("scripts/remap-rustflags"), "/x/my cargo", &[]);
    assert_eq!(
        stderr(&out),
        "remap-rustflags: /x/my cargo holds whitespace, which RUSTFLAGS splits on; build from a path without it\n"
    );
    assert_eq!(out.status.code(), Some(1));
}
