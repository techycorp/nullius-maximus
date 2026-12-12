// Claim:    with RUSTUP_TOOLCHAIN unset, `rustup show active-toolchain` run in the repo's root
//           (1) names the 1.99.1 toolchain and (2) gives the root's rust-toolchain.toml as the reason
//           it is active; (3) run in bindings/ruby/, a subdirectory the gate builds from, it says the same; and
//           (4) `rustc --version` through rustup's `rustc` proxy, run in the root, reports 1.99.1.
// Scope:    rustup 1.29.3 (edbc831ce 2026-11-02) on three setups. The dev Mac (darwin-arm64,
//           macOS 15), with 1.99.1, 1.92.0, stable and nightly installed and stable the default:
//           every red below seen there. CI linux-x64 and linux-arm64 (ubuntu-24.04, glibc 2.39):
//           the image's rustup, the image's stable the default and 1.99.1 installed by the
//           workflow, active from rust-toolchain.toml (logged "rustup toolchains here:
//           stable-x86_64-unknown-linux-gnu (default), 1.99.1-x86_64-unknown-linux-gnu (active)",
//           and the same for aarch64), plus 1.92.0 (minimal, rustfmt and clippy) installed for
//           the wrong worlds: every red below seen there too, in CI run 48912661476 (2026-12-12).
//           CI macos-latest: rustup's own installer with `--default-toolchain none`, then 1.99.1
//           installed: only the unperturbed green seen there. No directory override set; the
//           proxy is the `rustc` beside the first `rustup` on PATH, both one file named `rustup`
//           (asserted, and green on all three setups; whether a hard link or a symlink, and
//           which directory, isn't asserted). The test
//           removes RUSTUP_TOOLCHAIN from each child: a user-level mise config with a `rust`
//           entry sets it in the shell and `mise exec --` sets it too, and rustup sets it for
//           every process it runs (`cargo test` through a proxy hands it to this test), so it
//           would mask the file. On a machine with such a config it masks the file in real use,
//           in the gate's rb-check and py-check (which run cargo under `mise exec --`) as well; the
//           repo's mise.toml has no rust, so CI is unaffected, and the real use this stands for
//           is CI's.
// Relied on by: rust-toolchain.toml, which pins the gate's Rust for any machine without
//           RUSTUP_TOOLCHAIN set, from the root and from bindings/ruby/, bindings/python and
//           bindings/node, where the gate's Ruby, Python and napi builds run cargo
//           (the archive's linux-gate plan, F1 and "The Linux CI gate").
// Fails if: (1) rustup honours another channel than 1.99.1: seen red with `channel = "1.92.0"`,
//           the name assertion fails (1.92.0-aarch64-apple-darwin; on Linux
//           1.92.0-x86_64-unknown-linux-gnu and 1.92.0-aarch64-unknown-linux-gnu), the reason still
//           the file. (2) an override ranked above the file takes precedence: seen red with
//           RUSTUP_TOOLCHAIN left set to 1.99.1, the reason assertion fails ("overridden by
//           environment variable RUSTUP_TOOLCHAIN"), the name still 1.99.1. (3) rustup doesn't find
//           the file from below the root: seen red with that run moved to a directory outside the
//           repo, which gives stable-aarch64-apple-darwin (default) (on Linux
//           stable-<arch>-unknown-linux-gnu (default)), failing the walk-up assertion alone. (4) the
//           proxy runs another toolchain than the one rustup shows: seen red with
//           RUSTUP_TOOLCHAIN=1.92.0 given to the proxy alone, which reports rustc 1.92.0, failing the
//           version assertion alone. The Linux reds in CI run 48912661476.
// Control:  not a negative claim; each clause is checked on a line rustup or rustc printed, after
//           checking it printed one, and the proxy is checked to be rustup itself: the same file as
//           the `rustup` on PATH, resolved to a file named `rustup`. A mise shim dir also holds
//           both as links to one file; seen red with mise's shim dir first on PATH, on the name
//           assertion (the shim is mise), where the same-file check alone passed. On Linux (CI run
//           48912661476, no mise rust there), seen red with a temp dir first on PATH holding
//           `rustup` and `rustc` as symlinks to one script, `shim`, that runs the real rustup: the
//           name assertion fails ("… is …/shim, not rustup").
//
// Wrong worlds considered and not modelled: a `+toolchain` shorthand on the command line and a
// directory override (`rustup override set`), which rustup's overrides doc ranks above the file;
// the gate passes no shorthand, and no override is set here (the Scope says so). A legacy
// `rust-toolchain` file beside the `.toml`, which the same doc says wins: the repo has none.
//
// The file's `components`, and rustup installing a missing toolchain on first use, are a source
// claim and an assumption (the archive's rust-toolchain-file notes): both components and
// 1.99.1 are installed on the dev Mac, and CI's workflow installs them before anything runs
// cargo, so neither wrong world is reachable on any of the three setups.

mod bounded;

use std::ffi::OsStr;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn tmp() -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join("claim-rust-toolchain")
}

/// The line `rustup show active-toolchain` prints in `dir`, with
/// RUSTUP_TOOLCHAIN removed.
fn active(dir: &Path, name: &str) -> String {
    let mut cmd = Command::new("rustup");
    cmd.args(["show", "active-toolchain"])
        .current_dir(dir)
        .env_remove("RUSTUP_TOOLCHAIN");
    let o = bounded::run(&tmp(), name, cmd);
    assert_eq!(
        o.code,
        Some(0),
        "rustup show active-toolchain in {dir:?}: {}",
        o.err
    );
    let line = o.out.trim().to_owned();
    assert!(
        !line.is_empty(),
        "rustup printed nothing in {dir:?}: {}",
        o.err
    );
    line
}

/// The `rustc` proxy: the `rustc` beside the first `rustup` on PATH, checked
/// to be the same file as rustup (a symlink or a hard link to it), and that
/// file checked to be named `rustup`. A mise shim directory also holds
/// `rustup` and `rustc` as symlinks to one file, but that file is mise.
fn proxy() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is unset");
    let rustup = std::env::split_paths(&path)
        .map(|d| d.join("rustup"))
        .find(|p| p.is_file())
        .expect("no rustup on PATH");
    let rustc = rustup.with_file_name("rustc");
    let (a, b) = (
        std::fs::metadata(&rustup).unwrap(),
        std::fs::metadata(&rustc).unwrap_or_else(|e| panic!("{rustc:?}: {e}")),
    );
    assert_eq!(
        (a.dev(), a.ino()),
        (b.dev(), b.ino()),
        "{rustc:?} isn't rustup's proxy"
    );
    let real = std::fs::canonicalize(&rustup).unwrap_or_else(|e| panic!("{rustup:?}: {e}"));
    assert_eq!(
        real.file_name(),
        Some(OsStr::new("rustup")),
        "{rustup:?} is {real:?}, not rustup"
    );
    rustc
}

#[test]
fn rustup_picks_the_rust_toolchain_toml_channel_from_the_root_and_below_and_the_proxy_runs_it() {
    let line = active(root(), "active-root");
    let (name, reason) = line
        .split_once(' ')
        .unwrap_or_else(|| panic!("no name and reason in {line:?}"));

    assert!(
        name.starts_with("1.99.1-"),
        "the active toolchain is {name}, not 1.99.1: {line}"
    );
    let file = root().join("rust-toolchain.toml");
    assert_eq!(
        reason,
        format!("(overridden by '{}')", file.display()),
        "the reason isn't the root's rust-toolchain.toml: {line}"
    );

    let below = active(&root().join("bindings/ruby"), "active-rb");
    assert_eq!(
        below, line,
        "from bindings/ruby/, rustup doesn't find the root's file"
    );

    let mut cmd = Command::new(proxy());
    cmd.arg("--version")
        .current_dir(root())
        .env_remove("RUSTUP_TOOLCHAIN");
    let o = bounded::run(&tmp(), "rustc-version", cmd);
    assert_eq!(o.code, Some(0), "rustc --version: {}", o.err);
    let version = o.out.trim();
    assert!(!version.is_empty(), "rustc printed nothing: {}", o.err);
    assert!(
        version.starts_with("rustc 1.99.1 "),
        "the proxy ran {version}, not rustc 1.99.1"
    );
}
