//! The release's registry scripts (P2's plan, 2.8): `scripts/release/
//! registry-status`, `publish-if-missing` and `wait-until-published`, run
//! against a local stub registry through `NMAX_RELEASE_TEST_BASE`. Every
//! test that sets the override removes `GITHUB_ACTIONS` from the child's
//! environment, so it runs alike locally and in CI. Only two kinds of test
//! set `GITHUB_ACTIONS`: the refusal tests, with the override, and the
//! `--print-url` control, without it. What the real registries answer is
//! claimed in crates/nmax/tests/registries.rs (`just real`).

mod common;
mod workflow;

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::{bounded_output, output_within, text, write_exec};

const OVERRIDE: &str = "NMAX_RELEASE_TEST_BASE";
const USER_AGENT: &str = "nmax-release (+https://github.com/techycorp/nullius-maximus)";
const REFUSAL: &str =
    "NMAX_RELEASE_TEST_BASE is honoured only outside GitHub Actions, and GITHUB_ACTIONS is set";

/// One request the stub received: its target (path and query), its
/// User-Agent header, and when it arrived.
#[derive(Clone, Debug)]
struct Seen {
    target: String,
    user_agent: Option<String>,
    at: Instant,
}

/// A local registry: answers each request with `answer(target, n)`, n the
/// request's 0-based index, and records it. A 3xx answer carries
/// `Location: /elsewhere`.
struct Stub {
    base: String,
    seen: Arc<Mutex<Vec<Seen>>>,
}

impl Stub {
    fn new(answer: impl Fn(&str, usize) -> (u16, String) + Send + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let seen: Arc<Mutex<Vec<Seen>>> = Arc::default();
        let log = Arc::clone(&seen);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    continue;
                }
                let target = line.split(' ').nth(1).unwrap_or("").to_owned();
                let mut user_agent = None;
                loop {
                    let mut header = String::new();
                    if reader.read_line(&mut header).unwrap_or(0) == 0 || header == "\r\n" {
                        break;
                    }
                    if let Some((k, v)) = header.split_once(':')
                        && k.eq_ignore_ascii_case("user-agent")
                    {
                        user_agent = Some(v.trim().to_owned());
                    }
                }
                let n = {
                    let mut log = log.lock().unwrap();
                    log.push(Seen {
                        target: target.clone(),
                        user_agent,
                        at: Instant::now(),
                    });
                    log.len() - 1
                };
                let (status, body) = answer(&target, n);
                let location = if (300..400).contains(&status) {
                    "Location: /elsewhere\r\n"
                } else {
                    ""
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\n{location}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.flush();
            }
        });
        Self { base, seen }
    }

    /// A registry that accepts each connection and never answers.
    fn silent() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let mut held = Vec::new();
            for stream in listener.incoming().flatten() {
                held.push(stream);
            }
        });
        Self {
            base,
            seen: Arc::default(),
        }
    }

    /// A registry that answers 200 with its headers and the start of a
    /// 100-byte body, then sends nothing more and closes the connection 20 s
    /// later: a request timed only to its headers then fails on the closed
    /// body, not on the timeout.
    fn stalling() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                while reader.read_line(&mut line).unwrap_or(0) > 0 && line != "\r\n" {
                    line.clear();
                }
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 X\r\nContent-Type: application/json\r\nContent-Length: 100\r\n\r\n{{\"urls\":"
                );
                let _ = stream.flush();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(20));
                    drop(stream);
                });
            }
        });
        Self {
            base,
            seen: Arc::default(),
        }
    }

    fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }

    fn targets(&self) -> Vec<String> {
        self.seen().into_iter().map(|s| s.target).collect()
    }
}

fn script(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("scripts/release")
        .join(name)
}

/// `name args` with the override pointing at `stub` and no GITHUB_ACTIONS.
fn against(stub: &Stub, name: &str, args: &[&str]) -> Output {
    let mut cmd = Command::new(script(name));
    cmd.args(args)
        .env(OVERRIDE, &stub.base)
        .env_remove("GITHUB_ACTIONS");
    run(cmd)
}

fn run(mut cmd: Command) -> Output {
    let child = common::spawn(
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
    )
    .unwrap();
    bounded_output(child, Duration::from_secs(60))
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).trim().to_owned()
}

/// Every request the stub saw carried the release's User-Agent.
fn assert_user_agent(stub: &Stub) {
    let seen = stub.seen();
    assert!(!seen.is_empty(), "the stub saw no request");
    for s in seen {
        assert_eq!(s.user_agent.as_deref(), Some(USER_AGENT), "{}", s.target);
    }
}

fn answer_all(status: u16) -> Stub {
    Stub::new(move |_, _| (status, "{}".to_owned()))
}

#[test]
fn a_200_is_published_at_the_crate_version_path() {
    let stub = answer_all(200);
    let o = against(&stub, "registry-status", &["crates", "nmax-core", "0.6.0"]);
    assert!(o.status.success(), "{}", text(&o));
    assert_eq!(stdout(&o), "published");
    assert_eq!(stub.targets(), ["/api/v1/crates/nmax-core/0.6.0"]);
    assert_user_agent(&stub);
}

#[test]
fn a_404_is_missing() {
    let stub = answer_all(404);
    let o = against(&stub, "registry-status", &["crates", "nmax-core", "0.6.0"]);
    assert!(o.status.success(), "{}", text(&o));
    assert_eq!(stdout(&o), "missing");
    assert_user_agent(&stub);
}

#[test]
fn a_500_fails_naming_the_url_and_the_status() {
    let stub = answer_all(500);
    let o = against(&stub, "registry-status", &["crates", "nmax-core", "0.6.0"]);
    assert!(!o.status.success(), "{}", text(&o));
    let url = format!("{}/api/v1/crates/nmax-core/0.6.0", stub.base);
    assert!(
        text(&o).contains(&format!("registry-status: {url} answered 500")),
        "{}",
        text(&o)
    );
    assert_ne!(stdout(&o), "missing");
}

/// The redirect leads to a page that answers 200: followed, it would read as
/// published.
#[test]
fn a_redirect_is_not_followed_and_fails() {
    let stub = Stub::new(|target, _| {
        if target == "/elsewhere" {
            (200, "{}".to_owned())
        } else {
            (302, String::new())
        }
    });
    let o = against(&stub, "registry-status", &["crates", "nmax-core", "0.6.0"]);
    assert!(!o.status.success(), "{}", text(&o));
    assert!(
        text(&o).contains(&format!(
            "registry-status: {}/api/v1/crates/nmax-core/0.6.0 answered 302",
            stub.base
        )),
        "{}",
        text(&o)
    );
    assert_eq!(stub.targets(), ["/api/v1/crates/nmax-core/0.6.0"]);
}

#[test]
fn a_registry_that_never_answers_fails_after_the_timeout() {
    let stub = Stub::silent();
    let o = against(
        &stub,
        "registry-status",
        &["--timeout-ms", "300", "crates", "nmax-core", "0.6.0"],
    );
    assert!(!o.status.success(), "{}", text(&o));
    assert!(
        text(&o).contains(&format!(
            "registry-status: {}/api/v1/crates/nmax-core/0.6.0 gave no answer within 300 ms",
            stub.base
        )),
        "{}",
        text(&o)
    );
}

/// The timeout covers the body too: the headers come at once, the body
/// never ends.
#[test]
fn a_body_that_stalls_fails_after_the_timeout() {
    let stub = Stub::stalling();
    let o = against(
        &stub,
        "registry-status",
        &["--timeout-ms", "300", "pypi", "nmax", "0.6.0", WHEEL],
    );
    assert!(!o.status.success(), "{}", text(&o));
    assert!(
        text(&o).contains(&format!(
            "registry-status: {}/pypi/nmax/0.6.0/json gave no answer within 300 ms",
            stub.base
        )),
        "{}",
        text(&o)
    );
}

/// `.` and `..` would name a URL path's own segment or its parent.
#[test]
fn a_name_version_or_key_of_dots_only_is_refused() {
    for (args, what) in [
        (vec!["pypi", ".", "0.6.0", WHEEL], "name ."),
        (vec!["pypi", "nmax", ".", WHEEL], "version ."),
        (vec!["pypi", "nmax", "0.6.0", "."], "platform or file ."),
        (vec!["crates", "...", "0.6.0"], "name ..."),
        (
            vec!["npm", "@techycorp/.", "0.6.0"],
            "npm name @techycorp/.",
        ),
    ] {
        let mut cmd = Command::new(script("registry-status"));
        cmd.arg("--print-url").args(&args).env_remove(OVERRIDE);
        let o = run(cmd);
        assert!(!o.status.success(), "{args:?}: {}", text(&o));
        assert!(
            text(&o).contains(&format!("registry-status: the {what} is refused: ")),
            "{args:?}: {}",
            text(&o)
        );
    }
}

#[test]
fn a_name_version_or_key_outside_the_allowed_characters_is_refused() {
    let stub = answer_all(200);
    for (args, what) in [
        (vec!["crates", "nmax%2fcore", "0.6.0"], "name nmax%2fcore"),
        (vec!["crates", "nmax#core", "0.6.0"], "name nmax#core"),
        (vec!["crates", "..", "0.6.0"], "name .."),
        (
            vec!["npm", "@techycorp/../x", "0.6.0"],
            "npm name @techycorp/../x",
        ),
        (vec!["crates", "a/b", "0.6.0"], "name a/b"),
        (
            vec!["crates", "nmax-core", "0.6.0/../1"],
            "version 0.6.0/../1",
        ),
        (
            vec!["crates", "nmax-core", "0.6.0?x=1"],
            "version 0.6.0?x=1",
        ),
        (
            vec!["rubygems", "techycorp-nmax", "0.6.0", "ruby&platform=x"],
            "platform or file ruby&platform=x",
        ),
        (
            vec!["pypi", "nmax", "0.6.0", "a..whl"],
            "platform or file a..whl",
        ),
    ] {
        let o = against(&stub, "registry-status", &args);
        assert!(!o.status.success(), "{args:?}: {}", text(&o));
        assert!(
            text(&o).contains(&format!("registry-status: the {what} is refused: ")),
            "{args:?}: {}",
            text(&o)
        );
    }
    assert!(stub.seen().is_empty(), "{:?}", stub.targets());
}

#[test]
fn a_scoped_npm_name_is_requested_with_its_slash_encoded() {
    let stub = answer_all(200);
    let o = against(
        &stub,
        "registry-status",
        &["npm", "@techycorp/nmax-darwin-arm64", "0.6.0"],
    );
    assert!(o.status.success(), "{}", text(&o));
    assert_eq!(stdout(&o), "published");
    assert_eq!(stub.targets(), ["/@techycorp%2fnmax-darwin-arm64/0.6.0"]);
    assert_user_agent(&stub);
}

/// RubyGems matches `?platform=` exactly (crates/nmax/tests/registries.rs):
/// the stub answers 200 only for `x86_64-linux`.
fn rubygems() -> Stub {
    Stub::new(|target, _| {
        if target.ends_with("?platform=x86_64-linux") {
            (200, r#"{"platform":"x86_64-linux"}"#.to_owned())
        } else {
            (404, "This version could not be found.".to_owned())
        }
    })
}

#[test]
fn rubygems_is_asked_for_the_exact_platform() {
    let stub = rubygems();
    let o = against(
        &stub,
        "registry-status",
        &["rubygems", "techycorp-nmax", "0.6.0", "x86_64-linux"],
    );
    assert!(o.status.success(), "{}", text(&o));
    assert_eq!(stdout(&o), "published");
    assert_eq!(
        stub.targets(),
        ["/api/v2/rubygems/techycorp-nmax/versions/0.6.0.json?platform=x86_64-linux"]
    );
    let other = against(
        &stub,
        "registry-status",
        &["rubygems", "techycorp-nmax", "0.6.0", "x86_64-linux-gnu"],
    );
    assert!(other.status.success(), "{}", text(&other));
    assert_eq!(stdout(&other), "missing");
    assert_user_agent(&stub);
}

const WHEEL: &str = "nmax-0.6.0-cp310-abi3-macosx_11_0_arm64.whl";
const OTHER_WHEEL: &str = "nmax-0.6.0-cp310-abi3-manylinux_2_28_x86_64.whl";

/// PyPI's version JSON lists only the macOS wheel.
fn pypi() -> Stub {
    Stub::new(|target, _| {
        if target == "/pypi/nmax/0.6.0/json" {
            (200, format!(r#"{{"urls":[{{"filename":"{WHEEL}"}}]}}"#))
        } else {
            (404, r#"{"message":"Not Found"}"#.to_owned())
        }
    })
}

#[test]
fn pypi_is_asked_per_file_on_one_version() {
    let stub = pypi();
    let present = against(&stub, "registry-status", &["pypi", "nmax", "0.6.0", WHEEL]);
    assert!(present.status.success(), "{}", text(&present));
    assert_eq!(stdout(&present), "published");
    let absent = against(
        &stub,
        "registry-status",
        &["pypi", "nmax", "0.6.0", OTHER_WHEEL],
    );
    assert!(absent.status.success(), "{}", text(&absent));
    assert_eq!(stdout(&absent), "missing");
    assert_eq!(
        stub.targets(),
        ["/pypi/nmax/0.6.0/json", "/pypi/nmax/0.6.0/json"]
    );
    assert_user_agent(&stub);
}

#[test]
fn a_registry_needing_a_platform_or_file_refuses_without_one() {
    let stub = answer_all(200);
    for (registry, name, wants) in [
        ("rubygems", "techycorp-nmax", "a platform"),
        ("pypi", "nmax", "a file"),
    ] {
        let o = against(&stub, "registry-status", &[registry, name, "0.6.0"]);
        assert!(!o.status.success(), "{}", text(&o));
        assert!(
            text(&o).contains(&format!("registry-status: {registry} needs {wants}")),
            "{}",
            text(&o)
        );
    }
    let o = against(&stub, "registry-status", &["gems", "x", "0.6.0"]);
    assert!(!o.status.success(), "{}", text(&o));
    assert!(
        text(&o).contains("registry-status: unknown registry gems"),
        "{}",
        text(&o)
    );
    assert!(stub.seen().is_empty());
}

/// The override under GitHub Actions: `GITHUB_ACTIONS` set to `value`.
fn under_actions(stub: &Stub, name: &str, args: &[&str], value: &str) -> Output {
    let mut cmd = Command::new(script(name));
    cmd.args(args)
        .env(OVERRIDE, &stub.base)
        .env("GITHUB_ACTIONS", value);
    run(cmd)
}

#[test]
fn the_override_is_refused_under_github_actions_set_to_anything() {
    let stub = answer_all(200);
    for value in ["true", ""] {
        let o = under_actions(
            &stub,
            "registry-status",
            &["crates", "nmax-core", "0.6.0"],
            value,
        );
        assert!(
            !o.status.success(),
            "GITHUB_ACTIONS={value:?}: {}",
            text(&o)
        );
        assert!(
            text(&o).contains(&format!("registry-status: {REFUSAL}")),
            "GITHUB_ACTIONS={value:?}: {}",
            text(&o)
        );
    }
    assert!(stub.seen().is_empty(), "{:?}", stub.seen());
}

#[test]
fn an_empty_override_is_refused() {
    let mut cmd = Command::new(script("registry-status"));
    cmd.args(["crates", "nmax-core", "0.6.0"])
        .env(OVERRIDE, "")
        .env_remove("GITHUB_ACTIONS");
    let o = run(cmd);
    assert!(!o.status.success(), "{}", text(&o));
    assert!(
        text(&o).contains("registry-status: NMAX_RELEASE_TEST_BASE is set and empty"),
        "{}",
        text(&o)
    );
}

/// The control for the refusal: under GitHub Actions without the override,
/// the script uses its default registry, and outside it the override is the
/// base. So the refusal above is of the override, not of GitHub Actions.
#[test]
fn print_url_gives_the_default_under_github_actions_and_the_override_outside() {
    let mut cmd = Command::new(script("registry-status"));
    cmd.args(["--print-url", "crates", "nmax-core", "0.6.0"])
        .env_remove(OVERRIDE)
        .env("GITHUB_ACTIONS", "true");
    let o = run(cmd);
    assert!(o.status.success(), "{}", text(&o));
    assert_eq!(
        stdout(&o),
        "https://crates.io/api/v1/crates/nmax-core/0.6.0"
    );

    let stub = answer_all(200);
    let o = against(
        &stub,
        "registry-status",
        &["--print-url", "rubygems", "techycorp-nmax", "0.6.0", "ruby"],
    );
    assert!(o.status.success(), "{}", text(&o));
    assert_eq!(
        stdout(&o),
        format!(
            "{}/api/v2/rubygems/techycorp-nmax/versions/0.6.0.json?platform=ruby",
            stub.base
        )
    );
    assert!(stub.seen().is_empty());
}

#[test]
fn print_url_names_each_registrys_default() {
    for (args, url) in [
        (
            ["npm", "@techycorp/nmax", "0.6.0", ""],
            "https://registry.npmjs.org/@techycorp%2fnmax/0.6.0",
        ),
        (
            ["pypi", "nmax", "0.6.0", WHEEL],
            "https://pypi.org/pypi/nmax/0.6.0/json",
        ),
        (
            ["rubygems", "techycorp-nmax", "0.6.0", "arm64-darwin"],
            "https://rubygems.org/api/v2/rubygems/techycorp-nmax/versions/0.6.0.json?platform=arm64-darwin",
        ),
    ] {
        let mut cmd = Command::new(script("registry-status"));
        cmd.arg("--print-url")
            .args(args.iter().filter(|a| !a.is_empty()))
            .env_remove(OVERRIDE)
            .env_remove("GITHUB_ACTIONS");
        let o = run(cmd);
        assert!(o.status.success(), "{}", text(&o));
        assert_eq!(stdout(&o), url);
    }
}

/// A command that writes `marker` and exits `code`.
fn marking(marker: &Path, code: i32) -> Vec<String> {
    vec![
        "sh".into(),
        "-c".into(),
        format!("echo ran > '{}'; exit {code}", marker.display()),
    ]
}

fn marker(name: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("publish-if-missing-{name}"));
    let _ = std::fs::remove_file(&path);
    path
}

fn publish_args(cmd: &[String]) -> Vec<&str> {
    let mut args = vec!["crates", "nmax-core", "0.6.0", "--"];
    args.extend(cmd.iter().map(String::as_str));
    args
}

#[test]
fn publish_if_missing_skips_a_published_version_with_a_warning() {
    let stub = answer_all(200);
    let m = marker("published");
    let cmd = marking(&m, 0);
    let o = against(&stub, "publish-if-missing", &publish_args(&cmd));
    assert!(o.status.success(), "{}", text(&o));
    assert!(
        stdout(&o).contains("::warning::nmax-core 0.6.0 is already on crates"),
        "{}",
        text(&o)
    );
    assert!(!m.exists(), "the command ran");
    assert_user_agent(&stub);
}

/// The control for the skip: on 404 the same command runs, and its exit
/// code comes back.
#[test]
fn publish_if_missing_runs_the_command_on_404_and_returns_its_code() {
    let stub = answer_all(404);
    let m = marker("missing");
    let cmd = marking(&m, 3);
    let o = against(&stub, "publish-if-missing", &publish_args(&cmd));
    assert_eq!(o.status.code(), Some(3), "{}", text(&o));
    assert_eq!(std::fs::read_to_string(&m).unwrap().trim(), "ran");
    assert_user_agent(&stub);
    // Only the program is named: its arguments may hold what mustn't be logged.
    assert!(
        stdout(&o).ends_with("is not on crates; running sh"),
        "{}",
        text(&o)
    );
    assert!(!text(&o).contains(&cmd[2]), "{}", text(&o));
}

#[test]
fn publish_if_missing_fails_without_running_on_another_answer() {
    let stub = answer_all(500);
    let m = marker("error");
    let cmd = marking(&m, 0);
    let o = against(&stub, "publish-if-missing", &publish_args(&cmd));
    assert!(!o.status.success(), "{}", text(&o));
    assert!(
        text(&o).contains(&format!(
            "publish-if-missing: {}/api/v1/crates/nmax-core/0.6.0 answered 500",
            stub.base
        )),
        "{}",
        text(&o)
    );
    assert!(!m.exists(), "the command ran");
}

#[test]
fn publish_if_missing_refuses_the_override_under_github_actions_without_running() {
    let stub = answer_all(404);
    let m = marker("refused");
    let cmd = marking(&m, 0);
    let o = under_actions(&stub, "publish-if-missing", &publish_args(&cmd), "true");
    assert!(!o.status.success(), "{}", text(&o));
    assert!(
        text(&o).contains(&format!("publish-if-missing: {REFUSAL}")),
        "{}",
        text(&o)
    );
    assert!(!m.exists(), "the command ran");
    assert!(stub.seen().is_empty());
}

/// An expected list at `name`, from `lines`.
fn expected(name: &str, lines: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("expected-{name}.txt"));
    std::fs::write(&path, lines).unwrap();
    path
}

#[test]
fn wait_until_published_polls_until_published_with_exactly_one_request_per_attempt() {
    let stub = Stub::new(|_, n| (if n < 2 { 404 } else { 200 }, "{}".to_owned()));
    let list = expected("eventually", "# the crate\ncrates nmax-core {version}\n");
    let o = against(
        &stub,
        "wait-until-published",
        &[
            list.to_str().unwrap(),
            "0.6.0",
            "--attempts",
            "3",
            "--interval-ms",
            "0",
        ],
    );
    assert!(o.status.success(), "{}", text(&o));
    assert_eq!(stub.targets(), ["/api/v1/crates/nmax-core/0.6.0"; 3]);
    assert_user_agent(&stub);
}

#[test]
fn wait_until_published_fails_after_exactly_n_attempts_naming_each_missing_entry() {
    // The crate is never there; PyPI has the version but never this file.
    let stub = Stub::new(|target, _| {
        if target.starts_with("/pypi/") {
            (200, r#"{"urls":[{"filename":"other.whl"}]}"#.to_owned())
        } else {
            (404, "{}".to_owned())
        }
    });
    let list = expected(
        "never",
        "crates nmax-core {version}\npypi nmax {version} nmax-{version}-cp310-abi3-macosx_11_0_arm64.whl\n",
    );
    let o = against(
        &stub,
        "wait-until-published",
        &[
            list.to_str().unwrap(),
            "0.6.0",
            "--attempts",
            "4",
            "--interval-ms",
            "0",
        ],
    );
    assert!(!o.status.success(), "{}", text(&o));
    let out = text(&o);
    assert!(
        out.contains("wait-until-published: after 4 attempts, not published:"),
        "{out}"
    );
    assert!(out.contains("crates nmax-core 0.6.0"), "{out}");
    assert!(out.contains(&format!("pypi nmax 0.6.0 {WHEEL}")), "{out}");
    assert_eq!(stub.seen().len(), 8, "{:?}", stub.targets());
}

fn wait(stub: &Stub, list: &Path, attempts: &str, interval_ms: &str) -> Output {
    against(
        stub,
        "wait-until-published",
        &[
            list.to_str().unwrap(),
            "0.6.0",
            "--attempts",
            attempts,
            "--interval-ms",
            interval_ms,
        ],
    )
}

#[test]
fn wait_until_published_stops_asking_once_published() {
    let stub = Stub::new(|_, n| (if n < 2 { 404 } else { 200 }, "{}".to_owned()));
    let list = expected("early", "crates nmax-core {version}\n");
    let o = wait(&stub, &list, "5", "0");
    assert!(o.status.success(), "{}", text(&o));
    assert_eq!(stub.seen().len(), 3, "{:?}", stub.targets());
}

/// A lower bound only: the attempts are at least --interval-ms apart.
#[test]
fn wait_until_published_waits_the_interval_between_attempts() {
    let stub = answer_all(404);
    let list = expected("interval", "crates nmax-core {version}\n");
    let o = wait(&stub, &list, "3", "200");
    assert!(!o.status.success(), "{}", text(&o));
    let seen = stub.seen();
    assert_eq!(seen.len(), 3, "{:?}", stub.targets());
    let spread = seen[2].at.duration_since(seen[0].at);
    assert!(spread >= Duration::from_millis(400), "{spread:?}");
}

#[test]
fn wait_until_published_refuses_a_list_with_no_entry() {
    let stub = answer_all(200);
    let list = expected("empty", "# nothing here\n\n   \n");
    let o = wait(&stub, &list, "1", "0");
    assert!(!o.status.success(), "{}", text(&o));
    assert!(
        text(&o).contains(&format!(
            "wait-until-published: {} lists no artifact",
            list.display()
        )),
        "{}",
        text(&o)
    );
    assert!(stub.seen().is_empty());
}

#[test]
fn wait_until_published_refuses_the_override_under_github_actions() {
    let stub = answer_all(200);
    let list = expected("refused", "crates nmax-core {version}\n");
    let o = under_actions(
        &stub,
        "wait-until-published",
        &[
            list.to_str().unwrap(),
            "0.6.0",
            "--attempts",
            "1",
            "--interval-ms",
            "0",
        ],
        "",
    );
    assert!(!o.status.success(), "{}", text(&o));
    assert!(
        text(&o).contains(&format!("wait-until-published: {REFUSAL}")),
        "{}",
        text(&o)
    );
    assert!(stub.seen().is_empty());
}

/// release/expected.txt's entries: (registry, name, version, key).
fn expected_entries() -> Vec<(String, String, String, Option<String>)> {
    let text =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("release/expected.txt"))
            .unwrap();
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            (
                f[0].to_owned(),
                f[1].to_owned(),
                f[2].to_owned(),
                f.get(3).map(|s| (*s).to_owned()),
            )
        })
        .collect()
}

fn of(registry: &str) -> Vec<(String, Option<String>)> {
    expected_entries()
        .into_iter()
        .filter(|e| e.0 == registry)
        .map(|e| (e.1, e.3))
        .collect()
}

/// The workspace's packages that publish (no `publish = false`).
fn publishing_crates() -> Vec<String> {
    let out = output_within(
        Command::new(env!("CARGO"))
            .args(["metadata", "--no-deps", "--format-version", "1", "--locked"])
            .current_dir(env!("CARGO_MANIFEST_DIR")),
    );
    assert!(out.status.success(), "{}", text(&out));
    let meta: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let mut names: Vec<String> = meta["packages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["publish"].is_null())
        .map(|p| p["name"].as_str().unwrap().to_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn expected_lists_eighteen_artifacts_each_at_the_version() {
    let all = expected_entries();
    assert_eq!(all.len(), 18, "{all:?}");
    for (registry, name, version, _) in &all {
        assert_eq!(version, "{version}", "{registry} {name}");
    }
}

#[test]
fn expected_lists_every_publishing_crate_and_nothing_else() {
    let crates = publishing_crates();
    assert_eq!(crates.len(), 7, "{crates:?}");
    let mut listed: Vec<String> = of("crates").into_iter().map(|(n, _)| n).collect();
    listed.sort();
    assert_eq!(listed, crates);
    assert!(of("crates").iter().all(|(_, k)| k.is_none()));
}

#[test]
fn expected_lists_the_main_npm_package_and_each_platform_package() {
    let npm = Path::new(env!("CARGO_MANIFEST_DIR")).join("bindings/node/npm");
    let mut want: Vec<String> = std::fs::read_dir(&npm)
        .unwrap()
        .map(|d| {
            let json: serde_json::Value = serde_json::from_str(
                &std::fs::read_to_string(d.unwrap().path().join("package.json")).unwrap(),
            )
            .unwrap();
            json["name"].as_str().unwrap().to_owned()
        })
        .collect();
    assert_eq!(want.len(), 3, "{want:?}");
    let main: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("bindings/node/package.json"),
        )
        .unwrap(),
    )
    .unwrap();
    want.push(main["name"].as_str().unwrap().to_owned());
    want.sort();
    let mut listed: Vec<String> = of("npm").into_iter().map(|(n, _)| n).collect();
    listed.sort();
    assert_eq!(listed, want);
}

#[test]
fn expected_lists_the_three_abi3_wheels_by_exact_name() {
    let mut wheels: Vec<String> = of("pypi")
        .into_iter()
        .map(|(n, k)| {
            assert_eq!(n, "nmax");
            k.expect("a PyPI entry names its file")
        })
        .collect();
    wheels.sort();
    assert_eq!(
        wheels,
        [
            "nmax-{version}-cp310-abi3-macosx_11_0_arm64.whl",
            "nmax-{version}-cp310-abi3-manylinux_2_28_aarch64.whl",
            "nmax-{version}-cp310-abi3-manylinux_2_28_x86_64.whl",
        ]
    );
}

#[test]
fn expected_lists_the_gem_for_each_platform_and_the_fallback() {
    let mut platforms: Vec<String> = of("rubygems")
        .into_iter()
        .map(|(n, k)| {
            assert_eq!(n, "techycorp-nmax");
            k.expect("a RubyGems entry names its platform")
        })
        .collect();
    platforms.sort();
    let mut want = ruby_platform_keys();
    assert_eq!(want.len(), 3, "{want:?}");
    want.push("ruby".to_owned());
    want.sort();
    assert_eq!(platforms, want);
}

/// The gem's platform keys, `<cpu>-<os>`, from each row of
/// bindings/ruby/lib/nmax/platform.rb's ROWS.
fn ruby_platform_keys() -> Vec<String> {
    let source = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("bindings/ruby/lib/nmax/platform.rb"),
    )
    .unwrap();
    let start = source.find("ROWS = [").expect("platform.rb's ROWS") + "ROWS = [".len();
    let rows = &source[start..start + source[start..].find("].freeze").expect("ROWS' end")];
    rows.split("%w[")
        .skip(1)
        .map(|row| {
            let words: Vec<&str> = row.split(']').next().unwrap().split_whitespace().collect();
            format!("{}-{}", words[0], words[1])
        })
        .collect()
}

/// The committed list as wait-until-published reads it: all 18 entries
/// asked once, with `{version}` filled in.
#[test]
fn wait_until_published_reads_the_committed_list() {
    let stub = Stub::new(|target, _| {
        if target.starts_with("/pypi/") {
            let files = [
                "macosx_11_0_arm64",
                "manylinux_2_28_x86_64",
                "manylinux_2_28_aarch64",
            ]
            .map(|t| format!(r#"{{"filename":"nmax-0.6.0-cp310-abi3-{t}.whl"}}"#))
            .join(",");
            (200, format!(r#"{{"urls":[{files}]}}"#))
        } else {
            (200, "{}".to_owned())
        }
    });
    let list = Path::new(env!("CARGO_MANIFEST_DIR")).join("release/expected.txt");
    let o = against(
        &stub,
        "wait-until-published",
        &[
            list.to_str().unwrap(),
            "0.6.0",
            "--attempts",
            "1",
            "--interval-ms",
            "0",
        ],
    );
    assert!(o.status.success(), "{}", text(&o));
    assert_eq!(
        stdout(&o),
        "wait-until-published: all 18 entries are published"
    );
    let targets = stub.targets();
    assert_eq!(targets.len(), 18, "{targets:?}");
    assert!(targets.iter().all(|t| t.contains("0.6.0")), "{targets:?}");
    assert!(!targets.iter().any(|t| t.contains("{version}")));
}

// fetch-served: what verify-published hands verify-served.

const WHL: &str = "nmax-0.6.0-cp310-abi3-macosx_11_0_arm64.whl";

fn served_manifest(dir: &Path) -> PathBuf {
    let manifest = dir.join("manifest.json");
    let entry = |registry: &str, name: &str, key: Option<&str>, file: &str| {
        serde_json::json!({
            "registry": registry, "name": name, "version": "0.6.0", "key": key,
            "file": file, "sha256": "0", "integrity": "sha512-0"
        })
    };
    let doc = serde_json::json!({
        "version": "0.6.0",
        "commit": "c",
        "artifacts": [
            entry("crates", "nmax-core", None, "nmax-core-0.6.0.crate"),
            entry("npm", "@techycorp/nmax", None, "techycorp-nmax-0.6.0.tgz"),
            entry("pypi", "nmax", Some(WHL), WHL),
            entry("rubygems", "techycorp-nmax", Some("ruby"), "techycorp-nmax-0.6.0.gem"),
        ]
    });
    std::fs::write(&manifest, doc.to_string()).unwrap();
    manifest
}

/// A registry serving the manifest's four artifacts, each body naming its path.
fn serving(missing: &'static str) -> Stub {
    serving_with(missing, "")
}

/// `serving`, with `moved` answering 302 to /elsewhere, which serves its own
/// bytes.
fn serving_with(missing: &'static str, moved: &'static str) -> Stub {
    serving_listing(missing, moved, None)
}

/// `serving_with`, PyPI listing the wheel at `wheel_url(<stub base>)` when
/// given (by default the stub's own /files/<wheel>).
fn serving_listing(
    missing: &'static str,
    moved: &'static str,
    wheel_url: Option<fn(&str) -> String>,
) -> Stub {
    let base: Arc<Mutex<String>> = Arc::default();
    let at = Arc::clone(&base);
    let stub = Stub::new(move |target, _| {
        let base = at.lock().unwrap().clone();
        if target == missing {
            return (404, "{}".to_owned());
        }
        if target == moved {
            return (302, "{}".to_owned());
        }
        match target {
            "/elsewhere" => (200, "bytes of /elsewhere".to_owned()),
            "/api/v1/crates/nmax-core/0.6.0" => (
                200,
                r#"{"version":{"num":"0.6.0","checksum":"c1"}}"#.to_owned(),
            ),
            "/@techycorp%2fnmax/0.6.0" => (200, r#"{"dist":{"integrity":"sha512-n"}}"#.to_owned()),
            "/pypi/nmax/0.6.0/json" => (
                200,
                format!(
                    r#"{{"urls":[{{"filename":"{WHL}","url":"{}","digests":{{"sha256":"w"}}}}]}}"#,
                    wheel_url.map_or(format!("{base}/files/{WHL}"), |u| u(&base))
                ),
            ),
            "/api/v1/versions/techycorp-nmax.json" => (
                200,
                r#"[{"number":"0.6.0","platform":"ruby","sha":"g"}]"#.to_owned(),
            ),
            t if t == "/api/v1/crates/nmax-core/0.6.0/download"
                || t == "/@techycorp/nmax/-/nmax-0.6.0.tgz"
                || t == format!("/files/{WHL}")
                || t == "/downloads/techycorp-nmax-0.6.0.gem" =>
            {
                (200, format!("bytes of {t}"))
            }
            _ => (404, "{}".to_owned()),
        }
    });
    *base.lock().unwrap() = stub.base.clone();
    stub
}

// A wheel url not under the file host (the stub's origin, under the
// override; docs/releasing.md, Download URLs) is refused before it is asked.
#[test]
fn fetch_served_refuses_a_wheel_url_off_pypis_file_host() {
    let urls: [fn(&str) -> String; 6] = [
        |_| "file:///etc/passwd".to_owned(),
        |_| "https://evil.example/files/nmax.whl".to_owned(),
        // Under the override this is off-host too; the scheme is
        // the_wheel_file_host_is_pypis_over_https's.
        |_| "http://files.pythonhosted.org/packages/nmax.whl".to_owned(),
        // The host's own text, then not its `/`.
        |b| format!("{b}.evil.example/files/nmax.whl"),
        |b| format!("{b}@evil.example/nmax.whl"),
        |b| format!("{b}0/nmax.whl"),
    ];
    for wheel_url in urls {
        let stub = serving_listing("", "", Some(wheel_url));
        let url = wheel_url(&stub.base);
        let url = url.as_str();
        let dir = tempfile::tempdir().unwrap();
        let served = dir.path().join("served");
        let manifest = served_manifest(dir.path());
        let o = against(
            &stub,
            "fetch-served",
            &[manifest.to_str().unwrap(), served.to_str().unwrap()],
        );
        assert_eq!(o.status.code(), Some(1), "{url}: {}", text(&o));
        assert!(
            text(&o).contains(&format!("PyPI lists {WHL} at {url}, not under ")),
            "{url}: {}",
            text(&o)
        );
        assert!(
            !served.join(format!("files/{WHL}")).exists(),
            "{url}: the wheel was written"
        );
        assert!(
            served.join("files/nmax-core-0.6.0.crate").exists(),
            "{url}: the crate before it wasn't fetched"
        );
    }
}

/// `fileHost("pypi", <environment>)` from registry.ts, as JSON.
fn file_host(environment: &[(&str, &str)]) -> String {
    let mut cmd = Command::new("bun");
    cmd.arg("-e").arg(format!(
        "import {{ fileHost }} from {:?}; console.log(JSON.stringify(fileHost(\"pypi\", Object.fromEntries({}))))",
        script("registry.ts").to_str().unwrap(),
        serde_json::to_string(environment).unwrap()
    ));
    let o = run(cmd);
    assert!(o.status.success(), "{}", text(&o));
    stdout(&o)
}

#[test]
fn the_wheel_file_host_is_pypis_over_https() {
    assert_eq!(
        file_host(&[]),
        r#"{"ok":true,"value":"https://files.pythonhosted.org/"}"#
    );
    assert_eq!(
        file_host(&[(OVERRIDE, "http://127.0.0.1:9/")]),
        r#"{"ok":true,"value":"http://127.0.0.1:9/"}"#
    );
}

#[test]
fn fetch_served_writes_each_served_file_and_registry_document() {
    let stub = serving("");
    let dir = tempfile::tempdir().unwrap();
    let served = dir.path().join("served");
    let manifest = served_manifest(dir.path());
    let o = against(
        &stub,
        "fetch-served",
        &[manifest.to_str().unwrap(), served.to_str().unwrap()],
    );
    assert!(o.status.success(), "{}", text(&o));
    let read =
        |p: &str| std::fs::read_to_string(served.join(p)).unwrap_or_else(|e| panic!("{p}: {e}"));
    assert_eq!(
        read("files/nmax-core-0.6.0.crate"),
        "bytes of /api/v1/crates/nmax-core/0.6.0/download"
    );
    assert_eq!(
        read("files/techycorp-nmax-0.6.0.tgz"),
        "bytes of /@techycorp/nmax/-/nmax-0.6.0.tgz"
    );
    assert_eq!(
        read(&format!("files/{WHL}")),
        format!("bytes of /files/{WHL}")
    );
    assert_eq!(
        read("files/techycorp-nmax-0.6.0.gem"),
        "bytes of /downloads/techycorp-nmax-0.6.0.gem"
    );
    assert_eq!(
        read("crates/nmax-core.json"),
        r#"{"version":{"num":"0.6.0","checksum":"c1"}}"#
    );
    assert_eq!(
        read("npm/techycorp-nmax-0.6.0.json"),
        r#"{"dist":{"integrity":"sha512-n"}}"#
    );
    assert!(read("pypi.json").contains(WHL));
    assert_eq!(
        read("rubygems.json"),
        r#"[{"number":"0.6.0","platform":"ruby","sha":"g"}]"#
    );
    assert_user_agent(&stub);
}

#[test]
fn fetch_served_fails_naming_a_file_the_registry_doesnt_serve() {
    let stub = serving("/downloads/techycorp-nmax-0.6.0.gem");
    let dir = tempfile::tempdir().unwrap();
    let manifest = served_manifest(dir.path());
    let served = dir.path().join("served");
    let o = against(
        &stub,
        "fetch-served",
        &[manifest.to_str().unwrap(), served.to_str().unwrap()],
    );
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
    let wanted = format!(
        "{}/downloads/techycorp-nmax-0.6.0.gem answered 404",
        stub.base
    );
    assert!(text(&o).contains(&wanted), "{}", text(&o));
}

#[test]
fn fetch_served_fails_on_a_wheel_pypi_doesnt_list() {
    let stub = serving("");
    let dir = tempfile::tempdir().unwrap();
    let manifest = served_manifest(dir.path());
    let text_of = std::fs::read_to_string(&manifest)
        .unwrap()
        .replace(WHL, "nmax-0.6.0-cp310-abi3-other.whl");
    std::fs::write(&manifest, text_of).unwrap();
    let served = dir.path().join("served");
    let o = against(
        &stub,
        "fetch-served",
        &[manifest.to_str().unwrap(), served.to_str().unwrap()],
    );
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
    assert!(
        text(&o).contains("PyPI lists no nmax-0.6.0-cp310-abi3-other.whl for nmax 0.6.0"),
        "{}",
        text(&o)
    );
}

fn fetch(stub: &Stub, edit: impl Fn(String) -> String) -> (Output, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let manifest = served_manifest(dir.path());
    let edited = edit(std::fs::read_to_string(&manifest).unwrap());
    std::fs::write(&manifest, edited).unwrap();
    let served = dir.path().join("served");
    let o = against(
        stub,
        "fetch-served",
        &[manifest.to_str().unwrap(), served.to_str().unwrap()],
    );
    (o, dir)
}

#[test]
fn fetch_served_follows_a_files_redirect() {
    let stub = serving_with("", "/downloads/techycorp-nmax-0.6.0.gem");
    let (o, dir) = fetch(&stub, |m| m);
    assert!(o.status.success(), "{}", text(&o));
    let gem = dir.path().join("served/files/techycorp-nmax-0.6.0.gem");
    assert_eq!(std::fs::read_to_string(gem).unwrap(), "bytes of /elsewhere");
}

#[test]
fn fetch_served_fails_on_a_documents_redirect() {
    let stub = serving_with("", "/api/v1/versions/techycorp-nmax.json");
    let (o, _dir) = fetch(&stub, |m| m);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
    let wanted = format!(
        "{}/api/v1/versions/techycorp-nmax.json answered 302",
        stub.base
    );
    assert!(text(&o).contains(&wanted), "{}", text(&o));
    assert!(!stub.targets().contains(&"/elsewhere".to_owned()));
}

#[test]
fn fetch_served_fails_on_a_document_answering_404() {
    let stub = serving("/api/v1/crates/nmax-core/0.6.0");
    let (o, _dir) = fetch(&stub, |m| m);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
    let wanted = format!("{}/api/v1/crates/nmax-core/0.6.0 answered 404", stub.base);
    assert!(text(&o).contains(&wanted), "{}", text(&o));
}

#[test]
fn fetch_served_refuses_a_file_name_that_leaves_the_served_dir() {
    let stub = serving("");
    let (o, _dir) = fetch(&stub, |m| {
        m.replace(
            r#""file":"techycorp-nmax-0.6.0.gem""#,
            r#""file":"../../escaped.gem""#,
        )
    });
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
    assert!(
        text(&o).contains("the platform or file ../../escaped.gem is refused"),
        "{}",
        text(&o)
    );
    // Refused before any request.
    assert!(stub.targets().is_empty(), "{:?}", stub.targets());
}

#[test]
fn fetch_served_refuses_a_name_that_leaves_the_served_dir() {
    let stub = serving("");
    let (o, _dir) = fetch(&stub, |m| {
        m.replace(r#""name":"nmax-core""#, r#""name":"../nmax-core""#)
    });
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
    assert!(
        text(&o).contains("the name ../nmax-core is refused"),
        "{}",
        text(&o)
    );
    assert!(stub.targets().is_empty(), "{:?}", stub.targets());
}

// pre-state: each artifact's state before a publish job's first push.

#[test]
fn pre_state_prints_each_of_a_registrys_files_as_published_or_missing() {
    let stub = Stub::new(|target, _| {
        if target.starts_with("/api/v1/crates/nmax-core/") {
            (200, "{}".to_owned())
        } else {
            (404, "{}".to_owned())
        }
    });
    let o = against(&stub, "pre-state", &["crates", "0.6.0"]);
    assert!(o.status.success(), "{}", text(&o));
    let lines: Vec<String> = stdout(&o).lines().map(str::to_owned).collect();
    assert_eq!(lines.len(), 7, "{lines:?}");
    assert_eq!(lines[0], "nmax-core-0.6.0.crate published");
    assert_eq!(lines[6], "nullius-maximus-0.6.0.crate missing");
    assert!(
        lines[1..].iter().all(|l| l.ends_with(".crate missing")),
        "{lines:?}"
    );
}

#[test]
fn pre_state_asks_each_wheel_and_gem_by_its_key() {
    let stub = Stub::new(|target, _| {
        if target.contains("platform=ruby") {
            (200, "{}".to_owned())
        } else {
            (404, "{}".to_owned())
        }
    });
    let o = against(&stub, "pre-state", &["rubygems", "0.6.0"]);
    assert!(o.status.success(), "{}", text(&o));
    assert_eq!(
        stdout(&o),
        "techycorp-nmax-0.6.0-arm64-darwin.gem missing\n\
         techycorp-nmax-0.6.0-x86_64-linux.gem missing\n\
         techycorp-nmax-0.6.0-aarch64-linux.gem missing\n\
         techycorp-nmax-0.6.0.gem published"
    );
}

#[test]
fn pre_state_asks_each_wheel_by_its_file_name() {
    let listed = "nmax-0.6.0-cp310-abi3-manylinux_2_28_x86_64.whl";
    let stub = Stub::new(move |target, _| {
        if target == "/pypi/nmax/0.6.0/json" {
            (
                200,
                format!(
                    r#"{{"urls":[{{"filename":"{listed}","url":"x","digests":{{"sha256":"w"}}}}]}}"#
                ),
            )
        } else {
            (404, "{}".to_owned())
        }
    });
    let o = against(&stub, "pre-state", &["pypi", "0.6.0"]);
    assert!(o.status.success(), "{}", text(&o));
    assert_eq!(
        stdout(&o),
        "nmax-0.6.0-cp310-abi3-macosx_11_0_arm64.whl missing\n\
         nmax-0.6.0-cp310-abi3-manylinux_2_28_x86_64.whl published\n\
         nmax-0.6.0-cp310-abi3-manylinux_2_28_aarch64.whl missing"
    );
}

// The 500 comes last, after three answers pre-state could print, so a
// pre-state that printed line by line would leave them on stdout.
#[test]
fn pre_state_fails_on_an_answer_that_is_neither_published_nor_missing() {
    let stub = Stub::new(|target, _| {
        if target == "/@techycorp%2fnmax/0.6.0" {
            (500, "{}".to_owned())
        } else {
            (404, "{}".to_owned())
        }
    });
    let o = against(&stub, "pre-state", &["npm", "0.6.0"]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
    assert!(text(&o).contains("answered 500"), "{}", text(&o));
    let targets = stub.targets();
    assert_eq!(targets.len(), 4, "{targets:?}");
    assert_eq!(targets[3], "/@techycorp%2fnmax/0.6.0", "{targets:?}");
    assert_eq!(stdout(&o), "", "no partial pre-state");
}

// node-pack's "Publish, dry run" step, run as release.yml has it: bash -eo
// pipefail (GitHub's `shell: bash`) in a temp dir holding the four tarballs
// and the repo's scripts, a stand-in `npm` of our own first on PATH, the
// registry answers from the stub. What npm does with a published version,
// and that it exits non-zero on an error, is in docs/releasing.md
// (Assumptions, "npm's refusal of a published version").

const NPM_PACKAGES: [&str; 4] = [
    "@techycorp/nmax-darwin-arm64",
    "@techycorp/nmax-linux-x64-gnu",
    "@techycorp/nmax-linux-arm64-gnu",
    "@techycorp/nmax",
];

/// The run text of node-pack's "Publish, dry run" step.
fn node_pack_dry_run() -> String {
    let text = workflow::read("release.yml");
    let all: Vec<&str> = text.lines().collect();
    let job = all
        .iter()
        .position(|l| *l == "  node-pack:")
        .expect("a node-pack job");
    let step = job
        + all[job..]
            .iter()
            .position(|l| l.trim() == "- name: Publish, dry run")
            .expect("node-pack's Publish, dry run step");
    let run = step
        + all[step..]
            .iter()
            .position(|l| *l == "        run: |")
            .expect("its run: | block");
    all[run + 1..]
        .iter()
        .take_while(|l| l.is_empty() || workflow::indent(l) >= 10)
        .map(|l| l.get(10..).unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The step run against `stub`, with a stand-in npm that logs its arguments
/// and, on publish, prints `npm_says` to stderr and exits `npm_exit`; the
/// output and npm's log, one line per call.
fn dry_run(stub: &Stub, npm_says: &str, npm_exit: i32) -> (Output, Vec<String>) {
    let dir = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts"),
        dir.path().join("scripts"),
    )
    .unwrap();
    std::fs::create_dir(dir.path().join("dist")).unwrap();
    for name in NPM_PACKAGES {
        let stem = format!("{}-0.6.0", name.trim_start_matches('@').replace('/', "-"));
        std::fs::write(dir.path().join(format!("dist/{stem}.tgz")), "tarball").unwrap();
    }
    let log = dir.path().join("npm.log");
    write_exec(
        &dir.path().join("bin/npm"),
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\necho '{npm_says}' >&2\nexit {npm_exit}\n",
            log.display()
        ),
    );
    let path = format!(
        "{}:{}",
        dir.path().join("bin").display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let out = output_within(
        Command::new("bash")
            .args(["--noprofile", "--norc", "-eo", "pipefail", "-c"])
            .arg(node_pack_dry_run())
            .current_dir(dir.path())
            .env("PATH", path)
            .env("VERSION", "0.6.0")
            .env(OVERRIDE, &stub.base)
            .env_remove("GITHUB_ACTIONS"),
    );
    let calls = std::fs::read_to_string(&log)
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect();
    (out, calls)
}

/// npm refuses a dry run of a version already published:
/// the step doesn't run npm for it, logs that it's already on npm, and
/// passes.
#[test]
fn node_pack_skips_the_dry_run_of_a_version_already_on_npm() {
    let stub = answer_all(200);
    let (out, calls) = dry_run(
        &stub,
        "npm error You cannot publish over the previously published versions: 0.6.0.",
        1,
    );
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    for name in NPM_PACKAGES {
        assert!(
            stdout(&out).contains(&format!(
                "::warning::{name} 0.6.0 is already on npm; not publishing it again"
            )),
            "{name}: {}",
            text(&out)
        );
    }
    assert_eq!(calls, Vec::<String>::new(), "npm ran");
}

/// The control: a version not yet on npm is dry-run published, each
/// package's tarball once (in any order), with the dry-run flags.
#[test]
fn node_pack_dry_runs_each_package_not_yet_on_npm() {
    let stub = answer_all(404);
    let (out, calls) = dry_run(&stub, "", 0);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let mut expected: Vec<String> = NPM_PACKAGES
        .iter()
        .map(|name| {
            format!(
                "publish ./dist/{}-0.6.0.tgz --dry-run --access public --ignore-scripts --registry https://registry.npmjs.org/",
                name.trim_start_matches('@').replace('/', "-")
            )
        })
        .collect();
    let mut calls = calls;
    calls.sort();
    expected.sort();
    assert_eq!(calls, expected);
}

/// Any other npm error fails the step, at the first package.
#[test]
fn node_pack_fails_on_another_npm_error() {
    let stub = answer_all(404);
    let (out, calls) = dry_run(&stub, "npm error code E403", 1);
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr)
            .lines()
            .any(|l| l == "npm error code E403"),
        "{}",
        text(&out)
    );
}

/// A lookup that answers neither published nor missing fails the step
/// before npm runs, even with an npm that would succeed.
#[test]
fn node_pack_fails_without_running_npm_when_the_lookup_fails() {
    let stub = answer_all(500);
    let (out, calls) = dry_run(&stub, "", 0);
    assert_ne!(out.status.code(), Some(0), "{}", text(&out));
    assert!(text(&out).contains("answered 500"), "{}", text(&out));
    assert_eq!(calls, Vec::<String>::new(), "npm ran");
}

/// The packages each `for name in` loop of release.yml names, in order.
fn package_loops() -> Vec<Vec<String>> {
    workflow::read("release.yml")
        .lines()
        .filter_map(|l| {
            l.trim()
                .strip_prefix("for name in @techycorp/")
                .map(|_| l.trim())
        })
        .map(|l| {
            l.trim_start_matches("for name in ")
                .trim_end_matches("; do")
                .split(' ')
                .map(str::to_owned)
                .collect()
        })
        .collect()
}

/// node-pack's dry run and publish-npm's publish loop over the same
/// packages, the ones these tests pack.
#[test]
fn node_pack_and_publish_npm_name_the_same_packages() {
    let loops = package_loops();
    assert_eq!(loops.len(), 2, "{loops:?}");
    for l in &loops {
        assert_eq!(l, &NPM_PACKAGES.map(str::to_owned).to_vec());
    }
}
