//! `scripts/pack-check`: the files `bun pm pack --dry-run` would publish must
//! equal a committed list exactly (the archive's ts-wrapper plan,
//! writer's call 15). Runs on a small fixture package, so the check is seen to
//! refuse a widened `files` and a file missing from it. That bun's dry-run
//! listing is what `bun publish` uploads is checked at T9's first publish.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const LIST: &str = "dist/a.js\npackage.json\n";

fn fixture(name: &str, files: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("pack-check-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("dist")).unwrap();
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("dist/a.js"), "export const a = 1;\n").unwrap();
    std::fs::write(dir.join("src/x.ts"), "export const x = 1;\n").unwrap();
    std::fs::write(
        dir.join("package.json"),
        format!(r#"{{"name":"fixture","version":"0.0.1","files":{files}}}"#),
    )
    .unwrap();
    std::fs::write(dir.join("package-files.txt"), LIST).unwrap();
    dir
}

fn check(dir: &Path) -> Output {
    Command::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/pack-check"))
        .arg(dir)
        .arg(dir.join("package-files.txt"))
        .output()
        .unwrap()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn pack_check_must_pass_when_the_listing_equals_the_list() {
    let out = check(&fixture("equal", r#"["dist/"]"#));
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "pack-check: ok (2 files, as package-files.txt lists)\n"
    );
}

#[test]
fn pack_check_must_refuse_a_file_the_list_lacks_naming_it() {
    let out = check(&fixture("widened", r#"["dist/","src/"]"#));
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert_eq!(
        stderr(&out),
        "pack-check: would publish src/x.ts, which package-files.txt doesn't list\n"
    );
}

#[test]
fn pack_check_must_refuse_a_listed_file_that_would_not_ship_naming_it() {
    let out = check(&fixture("narrowed", r#"["dist/nothing.js"]"#));
    assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
    assert_eq!(
        stderr(&out),
        "pack-check: package-files.txt lists dist/a.js, which wouldn't be published\n"
    );
}

/// The main package, @techycorp/nmax, with ts/native holding the type
/// declarations, a dev build.json and an addon; `list` is what `files` packs,
/// so only the main package's own rules can refuse it.
fn main_fixture(name: &str, files: &str, list: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("pack-check-main-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("ts/native")).unwrap();
    std::fs::write(dir.join("ts/native/binding.d.ts"), "export {};\n").unwrap();
    std::fs::write(dir.join("ts/native/build.json"), "{}\n").unwrap();
    std::fs::write(dir.join("ts/native/nmax.linux-x64-gnu.node"), "").unwrap();
    std::fs::write(
        dir.join("package.json"),
        format!(r#"{{"name":"@techycorp/nmax","version":"0.0.1","files":{files}}}"#),
    )
    .unwrap();
    std::fs::write(dir.join("package-files.txt"), list).unwrap();
    dir
}

#[test]
fn pack_check_must_pass_a_main_package_shipping_binding_d_ts_and_no_addon() {
    let out = check(&main_fixture(
        "good",
        r#"["ts/native/binding.d.ts"]"#,
        "package.json\nts/native/binding.d.ts\n",
    ));
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "pack-check: ok (2 files, as package-files.txt lists)\n"
    );
}

#[test]
fn pack_check_must_refuse_a_main_package_shipping_the_dev_build_json() {
    let out = check(&main_fixture(
        "build-json",
        r#"["ts/native/binding.d.ts","ts/native/build.json"]"#,
        "package.json\nts/native/binding.d.ts\nts/native/build.json\n",
    ));
    assert!(!out.status.success());
    assert_eq!(
        stderr(&out),
        "pack-check: @techycorp/nmax would publish ts/native/build.json; \
         its addon and build.json ship in @techycorp/nmax-<key>\n"
    );
}

#[test]
fn pack_check_must_refuse_a_main_package_shipping_an_addon() {
    let out = check(&main_fixture(
        "addon",
        r#"["ts/native/"]"#,
        "package.json\nts/native/binding.d.ts\nts/native/build.json\nts/native/nmax.linux-x64-gnu.node\n",
    ));
    assert!(!out.status.success());
    assert_eq!(
        stderr(&out),
        "pack-check: @techycorp/nmax would publish ts/native/build.json; \
         its addon and build.json ship in @techycorp/nmax-<key>\n\
         pack-check: @techycorp/nmax would publish ts/native/nmax.linux-x64-gnu.node; \
         its addon and build.json ship in @techycorp/nmax-<key>\n"
    );
}

#[test]
fn pack_check_must_refuse_a_main_package_without_binding_d_ts() {
    let out = check(&main_fixture(
        "no-types",
        r#"["README.md"]"#,
        "package.json\n",
    ));
    assert!(!out.status.success());
    assert_eq!(
        stderr(&out),
        "pack-check: @techycorp/nmax wouldn't publish ts/native/binding.d.ts, \
         which its shipped .d.ts files import\n"
    );
}
