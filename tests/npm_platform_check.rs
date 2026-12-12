//! `scripts/npm-platform-check`: each platform package, bindings/node/npm/<key>,
//! is named for its key, at the main package's version and license, with the
//! exact `repository` provenance requires, `os`, `cpu` and (on Linux only)
//! `libc` for its platform, and `files` naming its addon, build.json, LICENSE
//! and THIRD-PARTY-NOTICES (P2's plan, 2.3). Runs on fixture directories, so
//! each refusal is seen against a package that lacks or misstates one field.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const REPOSITORY: &str =
    r#"{"type":"git","url":"git+https://github.com/techycorp/nullius-maximus.git"}"#;

/// One platform package's package.json, as the check wants it.
fn good(key: &str) -> String {
    let (os, cpu) = match key {
        "darwin-arm64" => ("darwin", "arm64"),
        "linux-arm64-gnu" => ("linux", "arm64"),
        _ => ("linux", "x64"),
    };
    let libc = if os == "linux" {
        r#","libc":["glibc"]"#
    } else {
        ""
    };
    format!(
        r#"{{"name":"@techycorp/nmax-{key}","version":"0.0.1","description":"nmax's native addon for {key}, installed by @techycorp/nmax","license":"MIT","repository":{REPOSITORY},"os":["{os}"],"cpu":["{cpu}"]{libc},"files":["nmax.{key}.node","build.json","LICENSE","THIRD-PARTY-NOTICES"]}}"#
    )
}

const KEYS: [&str; 3] = ["darwin-arm64", "linux-arm64-gnu", "linux-x64-gnu"];

/// A main package.json and an npm directory holding the three good platform
/// packages, with `edit` applied to linux-x64-gnu's package.json.
fn fixture(name: &str, edit: impl Fn(String) -> String) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("npm-platform-check-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    for key in KEYS {
        std::fs::create_dir_all(dir.join("npm").join(key)).unwrap();
        let json = if key == "linux-x64-gnu" {
            edit(good(key))
        } else {
            good(key)
        };
        std::fs::write(dir.join("npm").join(key).join("package.json"), json).unwrap();
    }
    std::fs::write(
        dir.join("package.json"),
        format!(r#"{{"name":"@techycorp/nmax","version":"0.0.1","license":"MIT","repository":{REPOSITORY}}}"#),
    )
    .unwrap();
    dir
}

fn check(dir: &Path) -> Output {
    Command::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/npm-platform-check"))
        .arg(dir.join("npm"))
        .arg(dir.join("package.json"))
        .output()
        .unwrap()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// The check's refusal of linux-x64-gnu's package.json for `why`.
fn refused(why: &str) -> String {
    format!("npm-platform-check: npm/linux-x64-gnu/package.json {why}\n")
}

#[test]
fn npm_platform_check_must_pass_the_three_platform_packages() {
    let out = check(&fixture("good", |json| json));
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "npm-platform-check: ok (3 platform packages at 0.0.1)\n"
    );
}

#[test]
fn npm_platform_check_must_pass_the_repo_s_platform_packages() {
    let out =
        Command::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/npm-platform-check"))
            .output()
            .unwrap();
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        String::from_utf8_lossy(&out.stdout)
            .starts_with("npm-platform-check: ok (3 platform packages at ")
    );
}

#[test]
fn npm_platform_check_must_refuse_a_platform_package_without_repository() {
    let out = check(&fixture("no-repository", |json| {
        json.replace(&format!(r#""repository":{REPOSITORY},"#), "")
    }));
    assert!(!out.status.success());
    assert_eq!(
        stderr(&out),
        refused(&format!("lacks repository, which must be {REPOSITORY}"))
    );
}

#[test]
fn npm_platform_check_must_refuse_a_repository_url_differing_only_in_case() {
    let wrong = REPOSITORY.replace("techycorp", "TechyCorp");
    let out = check(&fixture("repository-case", |json| {
        json.replace(REPOSITORY, &wrong)
    }));
    assert!(!out.status.success());
    assert_eq!(
        stderr(&out),
        refused(&format!(
            "has repository {wrong}, which must be {REPOSITORY}"
        ))
    );
}

#[test]
fn npm_platform_check_must_refuse_a_platform_package_lacking_os_cpu_libc_or_files() {
    let fields = [
        ("os", r#""os":["linux"],"#, r#"["linux"]"#),
        ("cpu", r#""cpu":["x64"],"#, r#"["x64"]"#),
        ("libc", r#","libc":["glibc"]"#, r#"["glibc"]"#),
        (
            "files",
            r#","files":["nmax.linux-x64-gnu.node","build.json","LICENSE","THIRD-PARTY-NOTICES"]"#,
            r#"["nmax.linux-x64-gnu.node","build.json","LICENSE","THIRD-PARTY-NOTICES"]"#,
        ),
    ];
    for (field, text, value) in fields {
        let out = check(&fixture(&format!("no-{field}"), |json| {
            assert!(json.contains(text), "{field}: {json}");
            json.replace(text, "")
        }));
        assert!(!out.status.success(), "{field}");
        assert_eq!(
            stderr(&out),
            refused(&format!("lacks {field}, which must be {value}")),
            "{field}"
        );
    }
}

#[test]
fn npm_platform_check_must_refuse_libc_on_darwin() {
    let dir = fixture("darwin-libc", |json| json);
    let darwin = dir.join("npm/darwin-arm64/package.json");
    let json = std::fs::read_to_string(&darwin)
        .unwrap()
        .replace(r#"],"files""#, r#"],"libc":["glibc"],"files""#);
    std::fs::write(&darwin, json).unwrap();
    let out = check(&dir);
    assert!(!out.status.success());
    assert_eq!(
        stderr(&out),
        "npm-platform-check: npm/darwin-arm64/package.json has libc, which a darwin-arm64 package must not\n"
    );
}

#[test]
fn npm_platform_check_must_refuse_a_platform_package_at_another_version() {
    let out = check(&fixture("version", |json| {
        json.replace(r#""version":"0.0.1""#, r#""version":"0.0.2""#)
    }));
    assert!(!out.status.success());
    assert_eq!(
        stderr(&out),
        refused(r#"has version "0.0.2", which must be "0.0.1""#)
    );
}

#[test]
fn npm_platform_check_must_refuse_a_missing_platform_package_and_a_stray_one() {
    let dir = fixture("missing", |json| json);
    std::fs::remove_dir_all(dir.join("npm/linux-arm64-gnu")).unwrap();
    std::fs::create_dir_all(dir.join("npm/win32-x64")).unwrap();
    let out = check(&dir);
    assert!(!out.status.success());
    assert_eq!(
        stderr(&out),
        "npm-platform-check: no npm/linux-arm64-gnu/package.json, nmax's package for linux-arm64-gnu\n\
         npm-platform-check: npm/win32-x64 is for no platform nmax builds for\n"
    );
}
