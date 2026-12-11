//! `scripts/lock-agree`: the Ruby extension's `bindings/ruby/Cargo.lock` and the root
//! `Cargo.lock` hold the same version and checksum of every crate they share
//! within one semver-compatible line (the archive's ruby-wrapper plan,
//! "Gate", step 5), so the binding builds the core with the same code as the
//! Rust and TypeScript wrappers. Lines cargo treats as incompatible (0.8.x
//! and 0.9.x) are separate crates to cargo and aren't compared. Runs on the
//! committed locks and on edited copies of them.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn check(root_lock: &Path, rb_lock: &Path) -> Output {
    Command::new(root().join("scripts/lock-agree"))
        .arg(root_lock)
        .arg(rb_lock)
        .output()
        .unwrap()
}

fn text(o: &Output) -> (String, String) {
    (
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

/// A copy of bindings/ruby/Cargo.lock with `from` replaced by `to`, exactly once.
fn edited(name: &str, from: &str, to: &str) -> PathBuf {
    let lock = std::fs::read_to_string(root().join("bindings/ruby/Cargo.lock")).unwrap();
    assert_eq!(
        lock.matches(from).count(),
        1,
        "{from:?} isn't in bindings/ruby/Cargo.lock once"
    );
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("lock-agree-{name}.lock"));
    std::fs::write(&path, lock.replace(from, to)).unwrap();
    path
}

const UREQ: &str = "name = \"ureq\"\nversion = \"3.6.0\"\n";

#[test]
fn lock_agree_must_pass_on_the_committed_locks() {
    let out = check(
        &root().join("Cargo.lock"),
        &root().join("bindings/ruby/Cargo.lock"),
    );
    let (stdout, stderr) = text(&out);
    assert!(out.status.success(), "{stderr}");
    let n: usize = stdout
        .strip_prefix("lock-agree: ok (")
        .and_then(|s| s.strip_suffix(" crates in both locks agree)\n"))
        .unwrap_or_else(|| panic!("unexpected output: {stdout}"))
        .parse()
        .unwrap();
    assert!(n >= 20, "only {n} crates compared");
}

#[test]
fn lock_agree_must_refuse_ureq_bumped_in_rb_alone_naming_both_versions() {
    let rb = edited("ureq", UREQ, "name = \"ureq\"\nversion = \"3.6.1\"\n");
    let out = check(&root().join("Cargo.lock"), &rb);
    assert_eq!(out.status.code(), Some(1), "{:?}", text(&out));
    assert_eq!(
        text(&out).1,
        format!(
            "lock-agree: ureq is 3.6.1 in {}, but 3.6.0 in {}\n",
            rb.display(),
            root().join("Cargo.lock").display()
        )
    );
}

#[test]
fn lock_agree_must_refuse_a_checksum_that_differs() {
    let lock = std::fs::read_to_string(root().join("bindings/ruby/Cargo.lock")).unwrap();
    let at = lock
        .find(UREQ)
        .expect("ureq 3.6.0 in bindings/ruby/Cargo.lock");
    let line = lock[at..]
        .lines()
        .find(|l| l.starts_with("checksum = "))
        .unwrap()
        .to_owned();
    let altered = format!("checksum = \"{}\"", "0".repeat(64));
    let rb = edited("checksum", &line, &altered);
    let out = check(&root().join("Cargo.lock"), &rb);
    assert_eq!(out.status.code(), Some(1), "{:?}", text(&out));
    assert_eq!(
        text(&out).1,
        format!(
            "lock-agree: ureq 3.6.0 has another checksum in {} than in {}\n",
            rb.display(),
            root().join("Cargo.lock").display()
        )
    );
}

#[test]
fn lock_agree_must_not_compare_lines_cargo_treats_as_different_crates() {
    let rb = edited("line", UREQ, "name = \"ureq\"\nversion = \"4.0.0\"\n");
    let out = check(&root().join("Cargo.lock"), &rb);
    let (stdout, stderr) = text(&out);
    assert!(out.status.success(), "{stderr}");
    assert!(stdout.starts_with("lock-agree: ok ("), "{stdout}");
}

#[test]
fn lock_agree_must_fail_when_no_crate_is_in_both() {
    let empty = Path::new(env!("CARGO_TARGET_TMPDIR")).join("lock-agree-empty.lock");
    std::fs::write(&empty, "version = 4\n").unwrap();
    let out = check(&root().join("Cargo.lock"), &empty);
    assert_eq!(out.status.code(), Some(1), "{:?}", text(&out));
    assert_eq!(
        text(&out).1,
        format!(
            "lock-agree: no crate is in both {} and {}: can't compare\n",
            root().join("Cargo.lock").display(),
            empty.display()
        )
    );
}
