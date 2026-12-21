//! What the workflows rely on about mise's lockfile (ADR 0002): every
//! jdx/mise-action runs `mise install --locked` against the committed
//! mise.lock, which refuses a download whose sha256 differs from the lock's,
//! a tool the lock has no entry for, and a missing lock. The fast tier runs
//! on stand-ins in `just check`; the real tier runs mise 2026.11.14, the
//! workflows' pin, through scripts/mise-pinned in `just real`, in a temp
//! project holding the repo's mise.toml and mise.lock, with mise's dirs in
//! the temp dir. Each run that installs downloads the five tools afresh
//! (about 120 MB), several hundred MB in all.
//! What mise and mise-action say about the rest is quoted as source claims
//! at the pinned commits; what was only seen is an assumption.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use nmax::{asserting, claim, clause, stand_in};

mod tempgit;

use tempgit::Temp;

/// One run of mise in a fresh project.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// `mise install --locked` of TOOLS, the lock as committed.
    Locked,
    /// The same, every sha256 in the lock changed.
    Tampered,
    /// `mise install --locked` of actionlint, its platform tables removed
    /// from the lock.
    MissingEntry,
    /// `mise install --locked` of actionlint with no mise.lock.
    NoLockfile,
    /// `mise --version`.
    Version,
}

/// One tool per backend the lock covers (aqua, github, core node, core
/// bun, core ruby), each with the binary `mise which` finds once it is
/// installed.
const TOOLS: [(&str, &str); 5] = [
    ("aqua:rhysd/actionlint", "actionlint"),
    ("github:EmbarkStudios/cargo-about", "cargo-about"),
    ("node", "node"),
    ("bun", "bun"),
    ("ruby", "ruby"),
];

/// A sha256 of the lock: the tool and platform whose entry holds it, the
/// committed value and the changed one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sum {
    tool: String,
    platform: String,
    good: String,
    bad: String,
}

/// What a run did: its exit code, its output (stdout then stderr), the
/// binaries `mise which` finds afterwards, and, for a tampered lock, every
/// sha256 it changed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Run {
    code: Option<i32>,
    output: String,
    installed: Vec<String>,
    sums: Vec<Sum>,
}

pub struct Mise {
    ask: fn(Ask) -> Result<Run, String>,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The lock's key for this machine's platform.
fn host_platform() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => "macos-arm64",
        ("linux", "x86_64") => "linux-x64",
        ("linux", "aarch64") => "linux-arm64",
        _ => "unsupported",
    }
}

/// A hex digit other than `c`, so a changed sum matches no download.
fn other_hex(c: char) -> char {
    if c == '0' { '1' } else { '0' }
}

/// `[tools."X"."platforms.P"]` as (X, P).
fn platform_table(line: &str) -> Option<(String, String)> {
    let inner = line.strip_prefix("[tools.")?.strip_suffix("\"]")?;
    let (tool, platform) = inner.split_once(".\"platforms.")?;
    Some((tool.trim_matches('"').to_owned(), platform.to_owned()))
}

/// The lock with every `checksum = "sha256:…"` line's value changed, and
/// each value changed.
fn tampered(lock: &str) -> (String, Vec<Sum>) {
    let mut sums = Vec::new();
    let mut table = None;
    let mut text = String::new();
    for line in lock.lines() {
        if line.starts_with('[') {
            table = platform_table(line);
        }
        match (line.strip_prefix("checksum = \"sha256:"), &table) {
            (Some(rest), Some((tool, platform))) => {
                let good = rest.trim_end_matches('"').to_owned();
                let bad: String = good.chars().map(other_hex).collect();
                text.push_str(&format!("checksum = \"sha256:{bad}\"\n"));
                sums.push(Sum {
                    tool: tool.clone(),
                    platform: platform.clone(),
                    good,
                    bad,
                });
            }
            _ => {
                text.push_str(line);
                text.push('\n');
            }
        }
    }
    (text, sums)
}

/// The lock without actionlint's platform tables.
fn without_actionlint_platforms(lock: &str) -> String {
    let mut text = String::new();
    let mut skipping = false;
    for line in lock.lines() {
        if line.starts_with('[') {
            skipping = platform_table(line).is_some_and(|(tool, _)| tool == TOOLS[0].0);
        }
        if !skipping {
            text.push_str(line);
            text.push('\n');
        }
    }
    text
}

/// `cmd`'s exit code and output, killed past `limit`.
fn run_within(
    cmd: &mut Command,
    dir: &Path,
    limit: Duration,
) -> Result<(Option<i32>, String), String> {
    let (out, err) = (dir.join("stdout"), dir.join("stderr"));
    let file = |p: &Path| std::fs::File::create(p).map_err(|e| format!("{}: {e}", p.display()));
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(file(&out)?)
        .stderr(file(&err)?)
        .spawn()
        .map_err(|e| format!("can't run scripts/mise-pinned: {e}"))?;
    let started = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
            break s;
        }
        if started.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("mise ran past {limit:?} and was killed"));
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let read = |p: &Path| std::fs::read_to_string(p).unwrap_or_default();
    Ok((status.code(), read(&out) + &read(&err)))
}

/// The real mise: scripts/mise-pinned in a fresh project holding the repo's
/// mise.toml and, edited as the ask says, its mise.lock. MISE_YES=1 and
/// MISE_TRUSTED_CONFIG_PATHS are set as mise-action sets them
/// (mise_action_says_yes_and_trusts_the_workspace); NO_COLOR=1 keeps the
/// output plain (mise colours it itself on a CI runner); no other MISE_* or
/// CI variable passes, FORCE_COLOR and CLICOLOR_FORCE are dropped, and
/// mise's config, data, cache and state dirs are in the temp dir.
fn real_ask(ask: Ask) -> Result<Run, String> {
    let t = Temp::new();
    let project = t.path().join("project");
    std::fs::create_dir(&project).map_err(|e| e.to_string())?;
    let read =
        |name: &str| std::fs::read_to_string(root().join(name)).map_err(|e| format!("{name}: {e}"));
    let lock = read("mise.lock")?;
    std::fs::write(project.join("mise.toml"), read("mise.toml")?).map_err(|e| e.to_string())?;
    let (lock, sums) = match ask {
        Ask::Locked | Ask::Version => (Some(lock), Vec::new()),
        Ask::Tampered => {
            let (text, sums) = tampered(&lock);
            (Some(text), sums)
        }
        Ask::MissingEntry => (Some(without_actionlint_platforms(&lock)), Vec::new()),
        Ask::NoLockfile => (None, Vec::new()),
    };
    if let Some(text) = lock {
        std::fs::write(project.join("mise.lock"), text).map_err(|e| e.to_string())?;
    }
    let mise = |args: &[&str]| {
        let mut cmd = Command::new(root().join("scripts/mise-pinned"));
        cmd.args(args).current_dir(&project);
        for (k, _) in std::env::vars() {
            if k.starts_with("MISE_")
                || matches!(k.as_str(), "CI" | "FORCE_COLOR" | "CLICOLOR_FORCE")
            {
                cmd.env_remove(k);
            }
        }
        for (k, dir) in [
            ("MISE_CONFIG_DIR", "config"),
            ("MISE_DATA_DIR", "data"),
            ("MISE_CACHE_DIR", "cache"),
            ("MISE_STATE_DIR", "state"),
        ] {
            cmd.env(k, t.path().join(dir));
        }
        cmd.env(
            "MISE_GLOBAL_CONFIG_FILE",
            t.path().join("config/config.toml"),
        )
        .env("NO_COLOR", "1")
        .env("MISE_YES", "1")
        .env("MISE_TRUSTED_CONFIG_PATHS", &project);
        run_within(&mut cmd, t.path(), Duration::from_secs(900))
    };
    let tools: Vec<&str> = match ask {
        Ask::Version => {
            let (code, output) = mise(&["--version"])?;
            return Ok(Run {
                code,
                output,
                ..Run::default()
            });
        }
        Ask::Locked | Ask::Tampered => TOOLS.iter().map(|(tool, _)| *tool).collect(),
        Ask::MissingEntry | Ask::NoLockfile => vec![TOOLS[0].0],
    };
    let (code, output) = mise(&[&["install", "--locked"], tools.as_slice()].concat())?;
    let mut installed = Vec::new();
    for (_, bin) in TOOLS {
        if mise(&["which", bin])?.0 == Some(0) {
            installed.push(bin.to_owned());
        }
    }
    Ok(Run {
        code,
        output,
        installed,
        sums,
    })
}

fn not_started(_: Ask) -> Result<Run, String> {
    Err("can't run scripts/mise-pinned: not started".to_owned())
}

/// `mise --version`'s first field ("2026.11.14 macos-arm64 (2026-11-24)").
fn mise_version(m: &Mise) -> Result<String, Box<dyn std::error::Error>> {
    let run = (m.ask)(Ask::Version)?;
    match run.output.split_whitespace().next() {
        Some(v) if run.code == Some(0) => Ok(v.to_owned()),
        _ => Err(format!("mise --version printed {:?}", run.output).into()),
    }
}

nmax::interface! {
    MISE: Mise,
    about = "mise:cli",
    real = || Ok(Mise { ask: real_ask }),
    unreachable = || Mise { ask: not_started },
    version_probe = mise_version,
}

fn all_installed() -> Vec<String> {
    TOOLS.iter().map(|(_, bin)| (*bin).to_owned()).collect()
}

/// A changed sum for each tool on this platform, as a tampered lock gives:
/// all ten values distinct (good digit i, bad digit i+5), so a swapped
/// report fails on the Expected line alone.
fn host_sums() -> Vec<Sum> {
    TOOLS
        .iter()
        .enumerate()
        .map(|(i, (tool, _))| Sum {
            tool: (*tool).to_owned(),
            platform: host_platform().to_owned(),
            good: i.to_string().repeat(64),
            bad: (i + 5).to_string().repeat(64),
        })
        .collect()
}

/// mise's refusal of one changed sum, as 2026.11.14 printed it.
fn mismatch(tool: &str, expected: &str, actual: &str) -> String {
    format!(
        "mise ERROR Failed to install {tool}: lockfile entry for {tool} on {} locks https://example.test/{tool}.tar.gz: Checksum mismatch for file ~/data/downloads/{tool}.tar.gz:\nExpected: sha256:{expected}\nActual:   sha256:{actual}\n",
        host_platform()
    )
}

/// mise 2026.11.14 as runs on macos-arm64 showed it, 2026-12-13.
fn as_observed(ask: Ask) -> Result<Run, String> {
    Ok(match ask {
        Ask::Locked => Run {
            code: Some(0),
            output: "mise ████████████████ 5/5 · installed 5 tools".to_owned(),
            installed: all_installed(),
            sums: Vec::new(),
        },
        Ask::Tampered => {
            let sums = host_sums();
            Run {
                code: Some(1),
                output: sums.iter().map(|s| mismatch(&s.tool, &s.bad, &s.good)).collect(),
                installed: Vec::new(),
                sums,
            }
        }
        Ask::MissingEntry => Run {
            code: Some(1),
            output: format!(
                "mise ERROR Failed to install aqua:rhysd/actionlint@1.7.12: No lockfile URL found for aqua:rhysd/actionlint@1.7.12 on platform {} (--locked mode)\nhint: Run `mise lock` to generate lockfile URLs, or disable locked mode\n",
                host_platform()
            ),
            ..Run::default()
        },
        Ask::NoLockfile => Run {
            code: Some(1),
            output: "mise ERROR Failed to install tools: aqua:rhysd/actionlint@1.7.12\n\naqua:rhysd/actionlint@1.7.12: aqua:rhysd/actionlint@1.7.12 is not in the lockfile\n".to_owned(),
            ..Run::default()
        },
        Ask::Version => Run {
            code: Some(0),
            output: "2026.11.14 macos-arm64 (2026-11-24)\n".to_owned(),
            ..Run::default()
        },
    })
}

#[stand_in(MISE)]
fn mise_as_observed() -> Mise {
    Mise { ask: as_observed }
}

/// The committed lock is refused, as a mise that can't read its format
/// refuses it.
#[stand_in(MISE)]
fn refuses_the_committed_lock() -> Mise {
    Mise {
        ask: |a| {
            match a {
            Ask::Locked => Ok(Run {
                code: Some(1),
                output: "mise ERROR unsupported lockfile version 4; this mise supports up to version 3\n".to_owned(),
                ..Run::default()
            }),
            a => as_observed(a),
        }
        },
    }
}

/// A mismatch is reported and the tool skipped, but the install exits 0,
/// so the job goes on.
#[stand_in(MISE)]
fn exits_zero_on_a_mismatch() -> Mise {
    Mise {
        ask: |a| match a {
            Ask::Tampered => as_observed(a).map(|r| Run { code: Some(0), ..r }),
            a => as_observed(a),
        },
    }
}

/// A mismatch is refused, but the lock's value is reported as the file's.
#[stand_in(MISE)]
fn names_the_sums_the_other_way() -> Mise {
    Mise {
        ask: |a| match a {
            Ask::Tampered => as_observed(a).map(|r| Run {
                output: r
                    .sums
                    .iter()
                    .map(|s| mismatch(&s.tool, &s.good, &s.bad))
                    .collect(),
                ..r
            }),
            a => as_observed(a),
        },
    }
}

/// The install stops at the first mismatch: only actionlint's is reported.
#[stand_in(MISE)]
fn reports_only_the_first_mismatch() -> Mise {
    Mise {
        ask: |a| match a {
            Ask::Tampered => as_observed(a).map(|r| Run {
                output: mismatch(&r.sums[0].tool, &r.sums[0].bad, &r.sums[0].good),
                ..r
            }),
            a => as_observed(a),
        },
    }
}

/// A mismatch is refused, but the tools whose downloads were done stay
/// installed.
#[stand_in(MISE)]
fn refuses_but_leaves_one_installed() -> Mise {
    Mise {
        ask: |a| match a {
            Ask::Tampered => as_observed(a).map(|r| Run {
                installed: vec!["bun".to_owned()],
                ..r
            }),
            a => as_observed(a),
        },
    }
}

/// mise dies by a signal instead of exiting with a code: the refusal's
/// output and nothing installed, but no exit code.
#[stand_in(MISE)]
fn killed_by_a_signal() -> Mise {
    Mise {
        ask: |a| match a {
            Ask::Tampered | Ask::MissingEntry | Ask::NoLockfile => {
                as_observed(a).map(|r| Run { code: None, ..r })
            }
            a => as_observed(a),
        },
    }
}

/// An install as without --locked: resolved and installed.
fn installs_actionlint() -> Result<Run, String> {
    Ok(Run {
        code: Some(0),
        output: "mise ✓ aqua:rhysd/actionlint@1.7.12\n".to_owned(),
        installed: vec!["actionlint".to_owned()],
        sums: Vec::new(),
    })
}

/// A tool with no entry for the platform is resolved and installed.
#[stand_in(MISE)]
fn resolves_a_missing_entry() -> Mise {
    Mise {
        ask: |a| match a {
            Ask::MissingEntry => installs_actionlint(),
            a => as_observed(a),
        },
    }
}

/// With no lockfile, --locked has nothing to hold to and installs.
#[stand_in(MISE)]
fn installs_without_a_lockfile() -> Mise {
    Mise {
        ask: |a| match a {
            Ask::NoLockfile => installs_actionlint(),
            a => as_observed(a),
        },
    }
}

#[claim(MISE,
    statement = "mise install --locked of actionlint (aqua), cargo-about (github), node, bun and ruby (core) with the committed mise.lock exits 0, and mise which then finds all five",
    scope = "mise 2026.11.14 through scripts/mise-pinned on the machine running `just real` (macos-arm64 and ubuntu-24.04 linux-x64 so far), in a temp project holding the repo's mise.toml and its mise.lock (edited as the claim says), with MISE_YES=1 and MISE_TRUSTED_CONFIG_PATHS as mise-action sets them, no CI variable, NO_COLOR=1 so its output is plain text, and mise's config, data, cache and state dirs in the temp dir, each run starting with nothing downloaded; real use is mise-action's `mise install --locked [tools]` on ubuntu-24.04, ubuntu-24.04-arm and macos-latest runners and in the manylinux_2_28 containers, whose locked installs the PR's CI and release dry run show succeeding, not refusing",
    version = "=2026.11.14",
    control = none,
    faithful = [mise_as_observed],
    fails_if = [refuses_the_committed_lock])]
fn the_committed_lock_installs(m: &Mise) {
    let run = (m.ask)(Ask::Locked).expect("mise ran");
    asserting(|| {
        assert_eq!(run.code, Some(0), "{}", run.output);
        assert_eq!(run.installed, all_installed(), "{}", run.output);
    });
}

#[claim(MISE,
    clauses = [
        REFUSED = "with every sha256 in mise.lock changed, mise install --locked of actionlint (aqua), cargo-about (github), node, bun and ruby (core) exits non-zero",
        SUMS = "its output has, for each of the five, a line \"Expected: sha256:\" with the changed value of the tool's entry for the platform and a line starting \"Actual:\" ending with the committed value",
        NOTHING = "mise which then finds none of the five",
    ],
    scope = "mise 2026.11.14 through scripts/mise-pinned on the machine running `just real` (macos-arm64 and ubuntu-24.04 linux-x64 so far), in a temp project holding the repo's mise.toml and its mise.lock (edited as the claim says), with MISE_YES=1 and MISE_TRUSTED_CONFIG_PATHS as mise-action sets them, no CI variable, NO_COLOR=1 so its output is plain text, and mise's config, data, cache and state dirs in the temp dir, each run starting with nothing downloaded; real use is mise-action's `mise install --locked [tools]` on ubuntu-24.04, ubuntu-24.04-arm and macos-latest runners and in the manylinux_2_28 containers, whose locked installs the PR's CI and release dry run show succeeding, not refusing",
    version = "=2026.11.14",
    control = the_committed_lock_installs,
    faithful = [mise_as_observed],
    fails_if = [
        REFUSED: [exits_zero_on_a_mismatch, killed_by_a_signal],
        SUMS: [names_the_sums_the_other_way, reports_only_the_first_mismatch],
        NOTHING: [refuses_but_leaves_one_installed],
    ])]
fn a_checksum_mismatch_is_refused(m: &Mise) {
    let run = (m.ask)(Ask::Tampered).expect("mise ran");
    clause(REFUSED, || {
        assert!(
            run.code.is_some_and(|c| c != 0),
            "exit {:?}: {}",
            run.code,
            run.output
        )
    });
    clause(SUMS, || {
        let lines: Vec<&str> = run.output.lines().map(str::trim).collect();
        let mut named = 0;
        for (tool, _) in TOOLS {
            let sum = run
                .sums
                .iter()
                .find(|s| s.tool == tool && s.platform == host_platform())
                .unwrap_or_else(|| panic!("no {tool} sum for {}", host_platform()));
            let expected = format!("Expected: sha256:{}", sum.bad);
            let actual = format!(" sha256:{}", sum.good);
            assert!(lines.contains(&expected.as_str()), "{tool}: {}", run.output);
            assert!(
                lines
                    .iter()
                    .any(|l| l.starts_with("Actual:") && l.ends_with(&actual)),
                "{tool}: {}",
                run.output
            );
            named += 1;
        }
        assert_eq!(named, TOOLS.len());
    });
    clause(NOTHING, || {
        assert_eq!(run.installed, Vec::<String>::new(), "{}", run.output)
    });
}

#[claim(MISE,
    statement = "with actionlint's platform tables removed from mise.lock, mise install --locked of actionlint exits non-zero, its output says \"No lockfile URL found for aqua:rhysd/actionlint@1.7.12 on platform\" and \"(--locked mode)\", and mise which then doesn't find it",
    scope = "mise 2026.11.14 through scripts/mise-pinned on the machine running `just real` (macos-arm64 and ubuntu-24.04 linux-x64 so far), in a temp project holding the repo's mise.toml and its mise.lock (edited as the claim says), with MISE_YES=1 and MISE_TRUSTED_CONFIG_PATHS as mise-action sets them, no CI variable, NO_COLOR=1 so its output is plain text, and mise's config, data, cache and state dirs in the temp dir, each run starting with nothing downloaded; real use is mise-action's `mise install --locked [tools]` on ubuntu-24.04, ubuntu-24.04-arm and macos-latest runners and in the manylinux_2_28 containers, whose locked installs the PR's CI and release dry run show succeeding, not refusing",
    version = "=2026.11.14",
    control = the_committed_lock_installs,
    faithful = [mise_as_observed],
    fails_if = [resolves_a_missing_entry, killed_by_a_signal])]
fn a_tool_without_an_entry_is_refused(m: &Mise) {
    let run = (m.ask)(Ask::MissingEntry).expect("mise ran");
    asserting(|| {
        assert!(
            run.code.is_some_and(|c| c != 0),
            "exit {:?}: {}",
            run.code,
            run.output
        );
        assert!(
            run.output
                .contains("No lockfile URL found for aqua:rhysd/actionlint@1.7.12 on platform"),
            "{}",
            run.output
        );
        assert!(run.output.contains("(--locked mode)"), "{}", run.output);
        assert!(
            !run.installed.iter().any(|b| b == "actionlint"),
            "{:?}",
            run.installed
        );
    });
}

#[claim(MISE,
    statement = "with no mise.lock, mise install --locked of actionlint exits non-zero, its output says \"aqua:rhysd/actionlint@1.7.12 is not in the lockfile\", and mise which then doesn't find it",
    scope = "mise 2026.11.14 through scripts/mise-pinned on the machine running `just real` (macos-arm64 and ubuntu-24.04 linux-x64 so far), in a temp project holding the repo's mise.toml and its mise.lock (edited as the claim says), with MISE_YES=1 and MISE_TRUSTED_CONFIG_PATHS as mise-action sets them, no CI variable, NO_COLOR=1 so its output is plain text, and mise's config, data, cache and state dirs in the temp dir, each run starting with nothing downloaded; real use is mise-action's `mise install --locked [tools]` on ubuntu-24.04, ubuntu-24.04-arm and macos-latest runners and in the manylinux_2_28 containers, whose locked installs the PR's CI and release dry run show succeeding, not refusing",
    version = "=2026.11.14",
    control = the_committed_lock_installs,
    faithful = [mise_as_observed],
    fails_if = [installs_without_a_lockfile, killed_by_a_signal])]
fn a_missing_lockfile_is_refused(m: &Mise) {
    let run = (m.ask)(Ask::NoLockfile).expect("mise ran");
    asserting(|| {
        assert!(
            run.code.is_some_and(|c| c != 0),
            "exit {:?}: {}",
            run.code,
            run.output
        );
        assert!(
            run.output
                .contains("aqua:rhysd/actionlint@1.7.12 is not in the lockfile"),
            "{}",
            run.output
        );
        assert!(
            !run.installed.iter().any(|b| b == "actionlint"),
            "{:?}",
            run.installed
        );
    });
}

nmax::source!(
    mise_action_passes_locked_before_install_args,
    about = "mise-action",
    statement = "mise-action runs dist/index.js, whose install arguments are --locked (when it uses the lock and install_args doesn't already hold it) followed by install_args, run as mise with those arguments",
    scope = "mise-action's code at one commit, the one the workflows pin; each quote is in the built dist/index.js the runner runs and in src/, where the dist file came from",
    version = exact("924e7c586e33d7d4bae9c14e26c5d22e2beb6e78"),
    sources = [
        (
            url = "https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/action.yml",
            quote = "main: dist/index.js"
        ),
        (
            url = "https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/dist/index.js",
            quote = "...(useLocked && !hasLocked ? ['--locked'] : []),"
        ),
        (
            url = "https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/dist/index.js",
            quote = "...(args ? [args] : [])"
        ),
        (
            url = "https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/dist/index.js",
            quote = "return exec(`mise ${args}`, [], {"
        ),
        (
            url = "https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/src/install-args.ts",
            quote = "...(useLocked && !hasLocked ? ['--locked'] : []),"
        ),
        (
            url = "https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/src/install-args.ts",
            quote = "...(args ? [args] : [])"
        ),
        (
            url = "https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/src/index.ts",
            quote = "return exec.exec(`mise ${args}`, [], {"
        ),
    ]
);

nmax::source!(
    mise_action_finds_the_lock_itself,
    about = "mise-action",
    statement = "mise-action adds --locked itself when the repo has a mise lock file, unless install_args already holds it",
    scope = "mise-action's docs and code at the pinned commit; why the workflows' own --locked is a guard, not the only source of the flag",
    version = exact("924e7c586e33d7d4bae9c14e26c5d22e2beb6e78"),
    sources = [
        (
            url = "https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/action.yml",
            quote = "When a repo mise lock file is present, the action automatically adds `--locked` unless you already provided it."
        ),
        (
            url = "https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/dist/index.js",
            quote = "return hasMiseLockFile(getCwd());"
        ),
        (
            url = "https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/src/index.ts",
            quote = "return hasMiseLockFile(getCwd())"
        ),
    ]
);

nmax::source!(
    mise_action_says_yes_and_trusts_the_workspace,
    about = "mise-action",
    statement = "mise-action sets MISE_TRUSTED_CONFIG_PATHS to its working directory and MISE_YES to 1, each unless already set",
    scope = "mise-action's code at the pinned commit, dist/index.js and src/; no workflow here sets either, and the real tier's runs set both the same way",
    version = exact("924e7c586e33d7d4bae9c14e26c5d22e2beb6e78"),
    sources = [
        (
            url = "https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/dist/index.js",
            quote = "/** Export a default only when the caller has not already set it. */"
        ),
        (
            url = "https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/dist/index.js",
            quote = "if (!process.env[k]) {"
        ),
        (
            url = "https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/src/index.ts",
            quote = "/** Export a default only when the caller has not already set it. */"
        ),
        (
            url = "https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/src/index.ts",
            quote = "if (!process.env[k]) {"
        ),
        (
            url = "https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/dist/index.js",
            quote = "set('MISE_TRUSTED_CONFIG_PATHS', process.cwd());"
        ),
        (
            url = "https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/dist/index.js",
            quote = "set('MISE_YES', '1');"
        ),
        (
            url = "https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/src/index.ts",
            quote = "set('MISE_TRUSTED_CONFIG_PATHS', process.cwd())"
        ),
        (
            url = "https://github.com/jdx/mise-action/blob/924e7c586e33d7d4bae9c14e26c5d22e2beb6e78/src/index.ts",
            quote = "set('MISE_YES', '1')"
        ),
    ]
);

nmax::source!(
    locked_installs_write_no_lock,
    about = "mise:cli",
    statement = "installs in locked mode do not update lockfiles",
    scope = "mise's settings docs at the 2026.11.14 commit; relied on by the release jobs' Clean tree steps after their locked installs",
    version = exact("383f858914918dc951bb052734f8f0b995756388"),
    sources = [(
        url = "https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/settings.toml",
        quote = "Installs in this mode do not update lockfiles."
    )]
);

nmax::source!(
    a_one_off_install_leaves_the_lock,
    about = "mise:cli",
    statement = "mise install of a tool at a version given on the command line (node@24.11.0 in the docs' table) does not update mise.lock",
    scope = "mise's lockfile docs at the 2026.11.14 commit, one table row; relied on by CI's other Rubies and gem-darwin's ABIs, installed by version without --locked, before the Clean tree steps, which bear it out on each dry run",
    version = exact("383f858914918dc951bb052734f8f0b995756388"),
    sources = [(
        url = "https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/docs/dev-tools/mise-lock.md",
        quote = "| `mise install node@24.11.0` | Yes      | No                                         | No (a one-off install outside the config) |"
    )]
);

nmax::source!(
    a_mise_versions_checksum_is_still_compared,
    about = "mise:cli",
    statement = "mise compares a checksum marked as from mise-versions with the file after a real download, as it does any checksum, but never uses it to reuse a kept download",
    scope = "mise's lockfile docs at the 2026.11.14 commit; cargo-about's entries carry the mark (checksum_source = \"mise-versions\")",
    version = exact("383f858914918dc951bb052734f8f0b995756388"),
    sources = [
        (
            url = "https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/docs/dev-tools/mise-lock.md",
            quote =
                "mise compares a marked checksum with the file after a real download, as it does"
        ),
        (
            url = "https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/docs/dev-tools/mise-lock.md",
            quote = "any checksum, but never uses it to reuse a kept download."
        ),
    ]
);

nmax::source!(
    a_restored_cache_is_trusted_as_is,
    about = "mise:cli",
    statement = "mise.lock verifies what mise downloads, not what is already on disk; a restored CI cache is trusted as is",
    scope = "mise's lockfile docs at the 2026.11.14 commit; the CI and cache-warm caches are keyed by mise.lock among other files, so a changed lock installs afresh",
    version = exact("383f858914918dc951bb052734f8f0b995756388"),
    sources = [
        (
            url = "https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/docs/dev-tools/mise-lock.md",
            quote = "verifies what mise downloads, not what is already on disk"
        ),
        (
            url = "https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/docs/dev-tools/mise-lock.md",
            quote = "restored CI cache or a shared extraction store is trusted as is."
        ),
    ]
);

nmax::source!(
    lockfile_format_4,
    about = "mise:cli",
    statement =
        "mise 2026.11.14 writes lockfile format 4 and refuses a lockfile of a later version",
    scope = "mise's code at the 2026.11.14 commit; tests/mise_lock.rs holds the committed lock at version 4",
    version = exact("383f858914918dc951bb052734f8f0b995756388"),
    sources = [
        (
            url = "https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/src/lockfile.rs",
            quote = "pub const CURRENT_LOCKFILE_VERSION: u32 = 4;"
        ),
        (
            url = "https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/src/lockfile.rs",
            quote = "\"unsupported lockfile version {lockfile_version}; this mise supports up to version {CURRENT_LOCKFILE_VERSION}\""
        ),
    ]
);

nmax::source!(
    a_compiled_ruby_is_outside_the_lock,
    about = "mise:cli",
    statement = "with no precompiled Ruby, mise compiles it from source with its install command, and for such a tool the lockfile doesn't vouch for the compiled output",
    scope = "mise's code and lockfile docs at the 2026.11.14 commit; Ruby 3.1.7, which CI and the release install by version, has no precompiled build (jdx/ruby's tags, 2026-12-13)",
    version = exact("383f858914918dc951bb052734f8f0b995756388"),
    sources = [
        (
            url = "https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/src/plugins/core/ruby.rs",
            quote = "// No precompiled available, fall through to compile from source"
        ),
        (
            url = "https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/src/plugins/core/ruby.rs",
            quote = "self.install_cmd(ctx, &tv).await?.execute()?;"
        ),
        (
            url = "https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/docs/dev-tools/mise-lock.md",
            quote = "such as Ruby, the lockfile doesn't vouch for the compiled output, and a tool"
        ),
    ]
);

nmax::source!(
    a_precompiled_ruby_is_held_to_the_lock_at_its_url,
    about = "mise:cli",
    statement = "for a precompiled Ruby, mise compares the lockfile's checksum only when the lock's URL is the one it downloads; a locked build revision it can't find gives way to the latest; the download is checked against the release's sha256 when it gives one; its GitHub artifact attestations are verified (or the check skipped) unless the lock's entry at that URL has a checksum and provenance, which are then reused",
    scope = "mise's code at the 2026.11.14 commit; mise.toml's Ruby 3.3.5 is locked at build revision 3.3.5-6",
    version = exact("383f858914918dc951bb052734f8f0b995756388"),
    sources = [
        (
            url = "https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/src/backend/static_helpers.rs",
            quote = "if info.url.as_deref().is_some_and(|locked| locked != url) {"
        ),
        (
            url = "https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/src/plugins/core/ruby.rs",
            quote = ".filter(|info| info.url.as_deref() == Some(url.as_str()));"
        ),
        (
            url = "https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/src/plugins/core/ruby_lock.rs",
            quote = "debug!(\"locked build revision {tag} not found, finding latest: {err}\");"
        ),
        (
            url = "https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/src/plugins/core/ruby.rs",
            quote = "hash::ensure_checksum(&tarball_path, hash_str, Some(ctx.pr.as_ref()), \"sha256\")?;"
        ),
        (
            url = "https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/src/plugins/core/ruby.rs",
            quote = "let reuse_provenance = locked_info.is_some_and(|info| info.has_checksum_and_provenance())"
        ),
        (
            url = "https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/src/plugins/core/ruby.rs",
            quote = "// Returns Ok(true) if verified, Ok(false) if skipped, Err if failed"
        ),
        (
            url = "https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/src/plugins/core/ruby.rs",
            quote = "let verified = if reuse_provenance {"
        ),
        (
            url = "https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/src/plugins/core/ruby.rs",
            quote = "self.verify_github_artifact_attestations(ctx.pr.as_ref(), &tarball_path, &tv.version)"
        ),
    ]
);

nmax::source!(
    a_ceiling_stops_the_config_search,
    about = "mise:cli",
    statement = "MISE_CEILING_PATHS names directories where mise stops searching parent directories for config files",
    scope = "mise's settings at the 2026.11.14 commit; scripts/mise-lock sets it to the repo root's parent",
    version = exact("383f858914918dc951bb052734f8f0b995756388"),
    sources = [
        (
            url = "https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/settings.toml",
            quote = "description = \"Directories where mise stops searching parent directories for config files.\""
        ),
        (
            url = "https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/settings.toml",
            quote = "env = \"MISE_CEILING_PATHS\""
        ),
    ]
);

nmax::source!(
    an_untrusted_lock_pins_only_versions_and_checksums,
    about = "mise:cli",
    statement = "until a project's config is trusted, its mise.lock only pins versions and checksums, and mise downloads from where the backend normally would instead of the lockfile's URLs",
    scope = "mise's security docs at the 2026.11.14 commit; a dev machine that never ran `mise trust` in the repo, not CI, where mise-action trusts the workspace (mise_action_says_yes_and_trusts_the_workspace)",
    version = exact("383f858914918dc951bb052734f8f0b995756388"),
    sources = [
        (
            url = "https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/docs/security.md",
            quote = "Until that config is trusted, the lockfile only pins versions and checksums:"
        ),
        (
            url = "https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/docs/security.md",
            quote = "where the backend normally would instead of the lockfile's URLs and"
        ),
    ]
);

nmax::source!(
    settings_in_mise_toml_need_trust,
    about = "mise:cli",
    statement = "a config file's tool option tables, [env], [hooks], [settings], [tool_alias] and include need trust",
    scope = "mise's security docs at the 2026.11.14 commit; why mise.toml stays to plain [tools] versions: a trust prompt is one agents here must not answer",
    version = exact("383f858914918dc951bb052734f8f0b995756388"),
    sources = [
        (
            url = "https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/docs/security.md",
            quote = "Anything else needs trust, including tool option tables, `[env]`, `[hooks]`,"
        ),
        (
            url = "https://github.com/jdx/mise/blob/383f858914918dc951bb052734f8f0b995756388/docs/security.md",
            quote =
                "`[settings]`, `[tool_alias]` and `include`. mise ignores the `[settings]` of a"
        ),
    ]
);

nmax::assumption!(
    a_version_outside_the_lock_is_refused_under_locked,
    about = "mise:cli",
    statement = "mise install --locked of a version named on the command line that mise.lock doesn't hold (ruby@3.1.7) fails with \"No lockfile URL found\", and of the version mise.toml pins (ruby@3.3.5) doesn't",
    context = "seen with `mise install --locked --dry-run`, mise 2026.11.14, macos-arm64, isolated dirs, 2026-12-13; why the other Rubies install without --locked and no job sets MISE_LOCKED"
);

nmax::assumption!(
    the_two_pass_lock_is_a_fixpoint,
    about = "mise:cli",
    statement = "after mise lock --platform linux-x64,linux-arm64,macos-arm64 then a plain mise lock, an unlocked mise install of every tool and another mise lock leave mise.lock byte-identical, while after the first pass alone the install adds musl and baseline entries",
    context = "seen with mise 2026.11.14, macos-arm64, isolated dirs, 2026-12-13; why scripts/mise-lock runs two passes"
);

nmax::assumption!(
    locked_installs_refuse_alike_on_the_runners,
    about = "mise:cli",
    statement = "mise 2026.11.14 refuses a changed sha256, a tool without an entry and a missing lock on linux-arm64, in the manylinux_2_28 containers, and with a bare `mise install --locked` (no tools named, the form ci.yml and cache-warm.yml run), as it does on macos-arm64 and linux-x64 with the tools named",
    context = "not run on linux-arm64, in the containers or bare: the real tier's refusals ran with tools named on macos-arm64 (2026-12-13) and on ubuntu-24.04 linux-x64 (weekly slow-tiers run, 2026-12-21); the PR's CI and release dry run show locked installs succeeding on those runners and in that form, not refusing"
);
