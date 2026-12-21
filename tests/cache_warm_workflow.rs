//! `.github/workflows/cache-warm.yml` (AGENTS.md, "CI and the gate's
//! suites"): with no CI run on master, a cache a PR saves is seen only by
//! that PR, so this job saves the check jobs' two caches on master, where
//! every PR can restore them: the mise cache (the tools in mise.toml and the
//! other Rubies, which macOS and Linux build from source) and the cargo
//! cache (`target/` and `bindings/ruby/target/`, filled by `just
//! cache-warm`, which builds what the gate compiles into them and runs none
//! of it).
//! It runs on a push to master that changes either cache's key or the
//! workflow, weekly, and by hand; runs no gate and blocks nothing (no PR
//! trigger).
//! A run that fails or is cancelled up to its other Rubies saves no mise
//! tools cache (the mise binary's own cache, pinned by sha256, may still be
//! saved); one that fails or is cancelled anywhere saves no cargo cache.
//!
//! Source claims, from jdx/mise-action at the commit both workflows pin,
//! 924e7c586e33d7d4bae9c14e26c5d22e2beb6e78 (v5.3.0):
//! - src/config-hash.ts: "The cache key hashes these in the working
//!   directory and its parents, as mise finds them"; "these" are the
//!   patterns in `MISE_KEY_FILES` below, copied from its
//!   `MISE_CONFIG_FILE_PATTERNS`. The working directory is the checkout's
//!   root, so only root-level files count.
//! - action.yml, `cache_max_age_days`: "Adds a period number to the default
//!   cache key. Set 0 to disable." With 0, the key changes only with its
//!   inputs, never with the date.
//!
//! The guard (`GUARD` below) rests on these, from the same commit:
//! - action.yml: "post-if: always()": the post step runs whatever the
//!   job's result.
//! - src/index.ts, `post()`: "if (!cacheKey) return", then a save, whose
//!   failure becomes "Failed to save mise cache: ${errorMessage(err)}", a
//!   warning: it saves whenever a save key was recorded.
//! - src/index.ts, `saveCache()`: "Cache folder path does not exist on
//!   disk: ${cachePath}" is thrown when the directory is gone.
//! - src/index.ts, `miseDir()`: "if (MISE_DATA_DIR) return MISE_DATA_DIR",
//!   then "if (XDG_DATA_HOME) return path.join(XDG_DATA_HOME, 'mise')",
//!   then "return path.join(os.homedir(), '.local', 'share', 'mise')": the
//!   directory the guard removes (neither job sets `mise_dir`).
//!
//! Source claims, from Swatinem/rust-cache at the commit both workflows pin,
//! d1527c8f67ef9af357290475d4af4b0fab8f12e0 (v2.9.3):
//! - src/config.ts: "if (sharedKey) { key += `-${sharedKey}`; } else {",
//!   and only in that else branch "const job = process.env.GITHUB_JOB":
//!   with a `shared-key`, the job's id (`check`, `warm`) isn't in the key.
//! - src/config.ts: the rest of the key is "`-${runnerOS}-${runnerArch}`",
//!   a hash of the rustc and cargo versions and of the variables whose
//!   names start with one of `RUST_ENV_PREFIXES` below, then (after
//!   "self.restoreKey = key") a hash of `rust-toolchain`,
//!   `rust-toolchain.toml` and `.cargo/config.toml` in the working
//!   directory and under each workspace, the workspace members'
//!   `Cargo.toml` and each workspace's `Cargo.lock`: the files in
//!   `RUST_KEY_FILES` below.
//! - src/restore.ts: on a full match it doesn't call `config.saveState()`;
//!   src/save.ts: "if (isCacheUpToDate()) { core.info(`Cache up-to-date.`);
//!   return; }", and `isCacheUpToDate()` is "core.getState(STATE_CONFIG)
//!   === """: an exact hit never saves.
//! - action.yml: "post-if: "success() || env.CACHE_ON_FAILURE == 'true'""
//!   (neither job sets `cache-on-failure`): a failed or cancelled run saves
//!   no cargo cache.
//!
//! Assumptions, not run: GitHub runs an `if: cancelled()` step and the post
//! steps after a cancel, from memory of GitHub's docs on status check
//! functions (not re-read, 2026-12-12); a `timeout-minutes` stop counting
//! as cancelled isn't checked. A path filter `**/<name>` matches `<name>`
//! at the root as well, from memory of GitHub's filter pattern cheat sheet
//! (not re-read, 2026-12-18); the root's files are listed on their own
//! too, so the warm doesn't rest on it.

mod workflow;

use std::path::Path;

use workflow::{block, children, field, include, lines, steps};

const MISE_KEY_FILES: [&str; 35] = [
    ".config/mise/conf.d/*.toml",
    ".config/mise/conf.d/*/mise*.toml",
    ".config/mise/config.toml",
    ".config/mise/config.lock",
    ".config/mise/config.*.toml",
    ".config/mise/config.*.lock",
    ".config/mise/mise.toml",
    ".config/mise/mise.*.toml",
    ".config/mise/mise.lock",
    ".config/mise/mise.*.lock",
    ".config/mise.toml",
    ".config/mise.lock",
    ".config/mise.*.toml",
    ".config/mise.*.lock",
    ".mise/conf.d/*.toml",
    ".mise/conf.d/*/mise*.toml",
    ".mise/config.toml",
    ".mise/config.lock",
    ".mise/config.*.toml",
    ".mise/config.*.lock",
    "mise/conf.d/*.toml",
    "mise/conf.d/*/mise*.toml",
    "mise/config.toml",
    "mise/config.lock",
    "mise/config.*.toml",
    "mise/config.*.lock",
    ".mise.toml",
    ".mise.lock",
    ".mise.*.toml",
    ".mise.*.lock",
    "mise.toml",
    "mise.lock",
    "mise.*.toml",
    "mise.*.lock",
    ".tool-versions",
];

/// What rust-cache hashes into its key (the source claims above), at the
/// root and anywhere below it.
const RUST_KEY_FILES: [&str; 10] = [
    "Cargo.toml",
    "**/Cargo.toml",
    "Cargo.lock",
    "**/Cargo.lock",
    "rust-toolchain",
    "**/rust-toolchain",
    "rust-toolchain.toml",
    "**/rust-toolchain.toml",
    ".cargo/config.toml",
    "**/.cargo/config.toml",
];

/// The names rust-cache hashes the variables of (src/config.ts,
/// `envPrefixes`).
const RUST_ENV_PREFIXES: [&str; 6] = ["CARGO", "CC", "CFLAGS", "CXX", "CMAKE", "RUST"];

/// uv's Python for the python binding (`just py-venv`), which pyo3 builds
/// against.
const PYTHON_VERSION: &str = "bindings/python/.python-version";

const SELF: &str = ".github/workflows/cache-warm.yml";

fn warm() -> String {
    workflow::read("cache-warm.yml")
}

/// The quoted items of the `paths:` list under `on.push`.
fn trigger_paths(text: &str) -> Vec<String> {
    let ls = lines(text);
    let on = block(&ls, "on", 0);
    let push = block(&on, "push", 2);
    block(&push, "paths", 4)[1..]
        .iter()
        .map(|l| {
            l.trim()
                .strip_prefix("- ")
                .unwrap_or_else(|| panic!("not a list item: {l}"))
                .trim_matches('\'')
                .to_owned()
        })
        .collect()
}

/// The check job's rust-cache step.
fn cargo_cache<'a>(job: &[&'a str]) -> Vec<&'a str> {
    steps(job)
        .into_iter()
        .find(|s| field(s, "uses").is_some_and(|u| u.starts_with("Swatinem/rust-cache@")))
        .expect("a rust-cache step")
}

/// The files the `hashFiles(...)` calls in `value` name.
fn hashed_files(value: &str) -> Vec<String> {
    let mut out = Vec::new();
    for call in value.split("hashFiles(").skip(1) {
        let args = call.split(')').next().unwrap();
        out.extend(
            args.split(',')
                .map(|a| a.trim().trim_matches('\'').to_owned())
                .filter(|a| !a.is_empty()),
        );
    }
    out
}

#[test]
fn it_runs_on_a_push_to_master_that_changes_a_cache_key_weekly_or_by_hand() {
    let text = warm();
    let ls = lines(&text);
    // A push; weekly, on master, so an exact hit counts as an access and an
    // evicted cache is saved again; or by hand (workflow_dispatch) to
    // re-warm after an image change or a cache_key_prefix bump.
    assert_eq!(
        children(&ls, "on", 0),
        ["push", "schedule", "workflow_dispatch"]
    );
    let on = block(&ls, "on", 0);
    assert_eq!(
        block(&on, "schedule", 2),
        ["  schedule:", "    - cron: '17 4 * * 1'"]
    );
    let push = block(&on, "push", 2);
    assert!(push.contains(&"    branches: [master]"), "{push:?}");
    let mut paths = trigger_paths(&text);
    paths.sort();
    let mut want: Vec<String> = MISE_KEY_FILES.map(str::to_owned).to_vec();
    want.extend(RUST_KEY_FILES.map(str::to_owned));
    // The one file the cargo key's own hash adds (the next test).
    want.push(PYTHON_VERSION.to_owned());
    want.push(SELF.to_owned());
    want.sort();
    assert_eq!(paths, want);
    // The repo's own mise config, its lock and the Rust key files it has are
    // among them.
    for file in [
        "mise.toml",
        "mise.lock",
        "Cargo.toml",
        "Cargo.lock",
        "rust-toolchain.toml",
        "bindings/ruby/Cargo.lock",
    ] {
        assert!(
            Path::new(env!("CARGO_MANIFEST_DIR")).join(file).is_file(),
            "no {file}"
        );
    }
}

/// The check job's own condition (its share of the scope isn't empty), which
/// the warm job has no `scope` job for.
const SCOPED: &str = "needs.scope.outputs[matrix.share] != ''";

/// A step's lines without the scope condition, for comparing a check job's
/// step with the warm job's: an `if:` that is only that condition goes, one
/// that ends in `&& ` and it keeps the rest, any other stays as it is.
fn bare(step: &[&str]) -> Vec<String> {
    step.iter()
        .filter_map(|l| {
            let Some((indent, cond)) = l.split_once("if: ") else {
                return Some((*l).to_owned());
            };
            if !indent.trim().is_empty() {
                return Some((*l).to_owned());
            }
            if cond == SCOPED {
                return None;
            }
            match cond.strip_suffix(&format!(" && {SCOPED}")) {
                Some(rest) => Some(format!("{indent}if: {rest}")),
                None => Some((*l).to_owned()),
            }
        })
        .collect()
}

/// The check job's rust-cache `save-if`: a pull request's run saves, a
/// merge group's doesn't (ADR 0006). The warm, a push run, has none, or it
/// would never save.
const PR_ONLY_SAVE: &str = "          save-if: ${{ github.event_name == 'pull_request' }}";

/// The job's steps up to and including its rust-cache step (all of them
/// without one), without the scope condition (`bare`), without the check
/// job's `Scope` step, and without its PR-only `save-if` line.
fn steps_to_cargo_cache(job: &[&str]) -> Vec<Vec<String>> {
    let all: Vec<Vec<&str>> = steps(job)
        .into_iter()
        .filter(|s| field(s, "name") != Some("Scope"))
        .collect();
    let end = all
        .iter()
        .position(|s| field(s, "uses").is_some_and(|u| u.starts_with("Swatinem/rust-cache@")))
        .map_or(all.len(), |at| at + 1);
    all[..end]
        .iter()
        .map(|s| bare(s).into_iter().filter(|l| l != PR_ONLY_SAVE).collect())
        .collect()
}

/// Everything up to the cargo cache, as the check job runs it: the same
/// rustc, the same variables set, the same mise tools, so both caches' keys
/// match line for line.
#[test]
fn its_steps_up_to_the_cargo_cache_are_the_check_jobs() {
    let ci = workflow::read("ci.yml");
    let ci_ls = lines(&ci);
    let check = block(&ci_ls, "check", 2);
    assert_eq!(field(&steps(&check)[0], "name"), Some("Scope"));
    let text = warm();
    let ls = lines(&text);
    assert_eq!(children(&ls, "jobs", 0), ["warm"]);
    let job = block(&ls, "warm", 2);
    let want = steps_to_cargo_cache(&check);
    assert!(want.len() >= 7, "{want:?}");
    assert_eq!(steps_to_cargo_cache(&job), want);
    let mise = steps(&check)
        .into_iter()
        .find(|s| field(s, "uses").is_some_and(|u| u.starts_with("jdx/mise-action@")))
        .expect("a mise-action step");
    assert!(
        mise.contains(&"          cache_max_age_days: 0"),
        "{mise:?}"
    );
    // The warm's own conditions: the macOS rustup on macOS, and the guard.
    for s in steps(&job) {
        let cond = field(&s, "if");
        match field(&s, "name") {
            Some("rustup (macOS)") => assert_eq!(cond, Some("runner.os == 'macOS'"), "{s:?}"),
            Some("Drop a failed run's mise data") => {
                assert_eq!(cond, Some("failure() || cancelled()"), "{s:?}")
            }
            _ => assert_eq!(cond, None, "{s:?}"),
        }
    }
    // The same runners, each with the same pinned binary checksum, and one
    // warm per runner: the macOS halves share a runner, and so one cache.
    let warm_strategy = block(&job, "strategy", 4);
    assert!(
        warm_strategy.contains(&"      fail-fast: false"),
        "{warm_strategy:?}"
    );
    let warm_runners: Vec<&str> = warm_strategy
        .iter()
        .find_map(|l| l.strip_prefix("        os: ["))
        .and_then(|l| l.strip_suffix(']'))
        .expect("an os list")
        .split(", ")
        .collect();
    let mut check_runners: Vec<(&str, &str)> = Vec::new();
    for item in include(&check) {
        assert!(item.len() >= 2, "{item:?}");
        let pair = (item[0], item[1]);
        assert_eq!((pair.0.0, pair.1.0), ("os", "mise_sha256"), "{item:?}");
        if !check_runners.contains(&(pair.0.1, pair.1.1)) {
            check_runners.push((pair.0.1, pair.1.1));
        }
    }
    let warm_sums: Vec<(&str, &str)> = include(&job)
        .iter()
        .map(|item| {
            let keys: Vec<&str> = item.iter().map(|(k, _)| *k).collect();
            assert_eq!(keys, ["os", "mise_sha256"], "{item:?}");
            (item[0].1, item[1].1)
        })
        .collect();
    assert_eq!(warm_sums, check_runners);
    let runners: Vec<&str> = check_runners.iter().map(|(r, _)| *r).collect();
    assert_eq!(warm_runners, runners);
}

/// The check job's mise steps and the other Rubies, line for line: the
/// mise key is the files' hash only (no date).
#[test]
fn its_mise_steps_are_the_check_jobs_and_keyed_by_files_only() {
    let ci = workflow::read("ci.yml");
    let ci_ls = lines(&ci);
    let check = block(&ci_ls, "check", 2);
    let text = warm();
    let ls = lines(&text);
    let job = block(&ls, "warm", 2);
    let mise = |job: &[&str]| -> Vec<Vec<String>> {
        steps(job)
            .into_iter()
            .filter(|s| {
                field(s, "name") == Some("Other Rubies")
                    || field(s, "uses").is_some_and(|u| u.starts_with("jdx/mise-action@"))
            })
            .map(|s| bare(&s))
            .collect()
    };
    let want = mise(&check);
    assert_eq!(want.len(), 2, "{want:?}");
    assert_eq!(mise(&job), want);
}

/// One cargo key for every scope and for the warm: a `shared-key` (no job
/// id, no scope) holding the hash of the tool versions the extension
/// crates build against (mise's Ruby, uv's Python), which rust-cache's own
/// hash doesn't see. A PR whose files match master's restores master's
/// cache, an exact hit, and saves nothing.
#[test]
fn the_cargo_cache_has_one_key_for_every_scope_and_the_warm() {
    let ci = workflow::read("ci.yml");
    let ci_ls = lines(&ci);
    let cargo = cargo_cache(&block(&ci_ls, "check", 2));
    assert_eq!(field(&cargo, "key"), None, "{cargo:?}");
    assert_eq!(
        field(&cargo, "shared-key"),
        Some("gate-${{ hashFiles('mise.toml', 'mise.lock', 'bindings/python/.python-version') }}"),
        "{cargo:?}"
    );
    // Nothing in it but its condition differs between check jobs on one
    // runner: the two macOS halves restore the same cache.
    assert!(
        bare(&cargo).iter().all(|l| !l.contains("matrix.")),
        "{cargo:?}"
    );
    // Each hashed file exists, and a push to master that changes it
    // re-warms the cache under the new key.
    let paths = trigger_paths(&warm());
    for file in hashed_files(field(&cargo, "shared-key").unwrap()) {
        assert!(
            Path::new(env!("CARGO_MANIFEST_DIR")).join(&file).is_file(),
            "no {file}"
        );
        assert!(paths.contains(&file), "{file} doesn't trigger the warm");
    }
    // Saved by a pull request's run only, when the job succeeds, and never
    // by an exact hit: the defaults (the source claims above) but `save-if`.
    assert_eq!(
        field(&cargo, "save-if"),
        PR_ONLY_SAVE.trim().strip_prefix("save-if: "),
        "{cargo:?}"
    );
    let warm_text = warm();
    let warm_cargo = cargo_cache(&block(&lines(&warm_text), "warm", 2));
    assert_eq!(field(&warm_cargo, "save-if"), None, "{warm_cargo:?}");
    for input in [
        "cache-on-failure",
        "add-job-id-key",
        "add-rust-environment-hash-key",
        "prefix-key",
        "env-vars",
    ] {
        assert_eq!(field(&cargo, input), None, "{input}: {cargo:?}");
    }
}

/// Checkout, the toolchain, mise and the other Rubies, the cargo cache,
/// then the build: nothing else is built or run.
#[test]
fn it_builds_what_the_gate_compiles_and_runs_no_gate() {
    let text = warm();
    let ls = lines(&text);
    let job = block(&ls, "warm", 2);
    let all = steps(&job);
    let kinds: Vec<String> = all
        .iter()
        .map(|s| {
            field(s, "uses")
                .map(|u| u.split('@').next().unwrap().to_owned())
                .or_else(|| field(s, "name").map(str::to_owned))
                .unwrap_or_default()
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "actions/checkout",
            "rustup (macOS)",
            "Rust",
            "extractions/setup-just",
            "jdx/mise-action",
            "Other Rubies",
            "Drop a failed run's mise data",
            "Swatinem/rust-cache",
            "Build",
        ]
    );
    assert_eq!(
        all.last().unwrap(),
        &["      - name: Build", "        run: just cache-warm"]
    );
    let code = ls.join("\n");
    for word in ["just gate", "just check", "cargo "] {
        assert!(!code.contains(word), "it runs {word:?}");
    }
}

/// One run per ref: a newer push cancels the run it supersedes, which then
/// saves no cargo cache.
#[test]
fn one_run_per_ref_cancels_the_one_it_supersedes() {
    let text = warm();
    let ls = lines(&text);
    assert_eq!(
        block(&ls, "concurrency", 0),
        [
            "concurrency:",
            "  group: cache-warm-${{ github.ref }}",
            "  cancel-in-progress: true",
        ]
    );
}

/// Each runner's warm job is named for it, as the check jobs are.
#[test]
fn each_warm_job_is_named_for_its_runner() {
    let text = warm();
    let ls = lines(&text);
    let job = block(&ls, "warm", 2);
    assert!(
        job.contains(&"    name: warm (${{ matrix.os }})"),
        "{job:?}"
    );
}

#[test]
fn it_reads_the_repo_and_nothing_more() {
    let text = warm();
    let ls = lines(&text);
    assert_eq!(children(&ls, "permissions", 0), ["contents"]);
    assert!(ls.contains(&"  contents: read"), "{ls:?}");
    for word in [
        "secrets.",
        "write",
        "self-hosted",
        "CHECKS_RUNNER",
        "pull_request",
    ] {
        assert!(!text.contains(word), "the workflow names {word}");
    }
    workflow::assert_pinned(&text);
}

/// The guard that keeps a failed or cancelled run's mise data out of the
/// cache: mise-action's post step saves whatever the job's result (the
/// source claims above), so a Ruby built without socket, or half an
/// install, would be saved under the key every PR restores, and an exact
/// hit never saves again. The step right after Other Rubies removes mise's data directory
/// when anything up to there failed or the run was cancelled; the post
/// step then finds no directory and saves nothing (it only warns).
const GUARD: [&str; 3] = [
    "      - name: Drop a failed run's mise data",
    "        if: failure() || cancelled()",
    "        run: rm -rf \"${MISE_DATA_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/mise}\"",
];

#[test]
fn a_run_failed_up_to_its_other_rubies_saves_no_mise_tools_cache() {
    for (name, job_key) in [("ci.yml", "check"), ("cache-warm.yml", "warm")] {
        let text = workflow::read(name);
        let ls = lines(&text);
        let all = steps(&block(&ls, job_key, 2));
        let rubies = all
            .iter()
            .position(|s| field(s, "name") == Some("Other Rubies"))
            .unwrap_or_else(|| panic!("{name}: no Other Rubies"));
        assert_eq!(
            all.get(rubies + 1).map(|s| s.as_slice()),
            Some(&GUARD[..]),
            "{name}"
        );
    }
}

/// Neither workflow nor either job sets anything that enters a cache key
/// or the mise install (MISE_ENV, MISE_DATA_DIR, RUSTFLAGS, ...): the check
/// job's only setting is NMAX_GATE_FORCE, which no key reads, and the warm
/// job has none.
#[test]
fn nothing_outside_the_steps_changes_a_cache_key() {
    let ci = workflow::read("ci.yml");
    let ci_ls = lines(&ci);
    let text = warm();
    let ls = lines(&text);
    for (name, file) in [("ci.yml", &ci_ls), ("cache-warm.yml", &ls)] {
        assert!(!file.contains(&"env:"), "{name} has a workflow-level env");
    }
    assert_eq!(
        children(&block(&ci_ls, "check", 2), "env", 4),
        ["NMAX_GATE_FORCE"]
    );
    assert!(
        RUST_ENV_PREFIXES
            .iter()
            .all(|p| !"NMAX_GATE_FORCE".starts_with(p))
    );
    let job = block(&ls, "warm", 2);
    assert!(!job.contains(&"    env:"), "{job:?}");
}

/// The body of the justfile's recipe `name`, each line trimmed, without
/// comments or blank lines; empty without the recipe.
fn recipe(name: &str) -> Vec<String> {
    let text =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("justfile")).unwrap();
    let mut body: Option<Vec<String>> = None;
    for l in text.lines() {
        if let Some(out) = body.as_mut() {
            if l.starts_with(' ') || l.trim().is_empty() {
                let t = l.trim();
                if !t.is_empty() && !t.starts_with('#') {
                    out.push(t.to_owned());
                }
                continue;
            }
            break;
        }
        let head = l.split([' ', ':']).next().unwrap();
        if head == name && l.contains(':') && !l.contains(":=") {
            body = Some(Vec::new());
        }
    }
    body.unwrap_or_default()
}

/// A gate line without the `gate_step <name> ` that times it
/// (scripts/gate-steps.sh), after any leading `VAR=value` assignments: the
/// command it runs, with those assignments.
fn untimed(line: &str) -> String {
    let mut words: Vec<&str> = line.split(' ').collect();
    let vars = words
        .iter()
        .take_while(|w| w.split_once('=').is_some_and(|(k, _)| !k.is_empty()))
        .count();
    if words.get(vars) == Some(&"gate_step") && words.len() > vars + 2 {
        words.drain(vars..vars + 2);
    }
    words.join(" ")
}

/// Lines joined where one ends in `\`, as bash runs them.
fn logical(ls: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut open = false;
    for l in ls {
        let (text, more) = match l.strip_suffix('\\') {
            Some(t) => (t.trim_end(), true),
            None => (l.as_str(), false),
        };
        match out.last_mut() {
            Some(last) if open => {
                last.push(' ');
                last.push_str(text);
            }
            _ => out.push(text.to_owned()),
        }
        open = more;
    }
    out
}

/// The recipes `just gate` runs that compile Rust.
const GATE_RECIPES: [&str; 7] = [
    "gate-rust",
    "gate-repo-tests",
    "gate-node-rust",
    "gate-python-rust",
    "ts-check",
    "py-check",
    "rb-check",
];

/// The gate's lines naming `cargo ` that compile nothing into a target dir.
const COMPILES_NOTHING: [&str; 3] = [
    "cargo fetch --locked",
    "bash -c 'cd bindings/ruby && cargo fetch --locked'",
    "mise exec -- cargo fmt --all -- --check",
];

/// A gate line naming `cargo ` and the cache-warm line that builds what it
/// builds: a `cargo test` with `--no-run`, the ratchet's `cargo run` as a
/// `cargo build` of its binary, anything else as it is.
fn warm_line(gate: &str) -> String {
    if gate.starts_with("cargo run -q --bin nmax -- ") {
        "cargo build --bin nmax".to_owned()
    } else if gate.contains("cargo test ") {
        format!("{gate} --no-run")
    } else {
        gate.to_owned()
    }
}

/// `just cache-warm` compiles what the gate compiles into the target dirs
/// the cargo cache holds, so a PR's gate finds its dependencies built: every
/// gate line naming `cargo ` (each `cargo clippy` as it runs, each `cargo
/// test` with `--no-run`, the ratchet's binary) unless it compiles nothing,
/// the Linux targets' check, the node addon (build-addon.mjs, and
/// ts-fresh-check's napi build into the root target/), the python extension
/// in release, and the ruby extension (compile.rb's `rake compile`, into
/// bindings/ruby/target/remapped). It runs no test.
#[test]
fn the_cache_warm_recipe_builds_what_the_gate_compiles_and_runs_none_of_it() {
    let warm = logical(&recipe("cache-warm"));
    let mut want: Vec<String> = Vec::new();
    let mut gate_lines: Vec<String> = Vec::new();
    for r in GATE_RECIPES {
        let body: Vec<String> = recipe(r).iter().map(|l| untimed(l)).collect();
        assert!(!body.is_empty(), "no recipe {r}");
        let cargo: Vec<&String> = body.iter().filter(|l| l.contains("cargo ")).collect();
        if r.starts_with("gate-") {
            assert!(!cargo.is_empty(), "{r} runs no cargo: {body:?}");
        }
        for l in cargo {
            if !COMPILES_NOTHING.contains(&l.as_str()) {
                want.push(warm_line(l));
            }
        }
        gate_lines.extend(body);
    }
    for line in COMPILES_NOTHING {
        assert!(
            gate_lines.iter().any(|l| l == line),
            "no gate line {line:?}"
        );
    }
    for (r, line) in [
        (
            "ts-check",
            "mise exec -- bun install --frozen-lockfile --ignore-scripts",
        ),
        (
            "ts-check",
            "mise exec -- node ../../scripts/build-addon.mjs",
        ),
        (
            "py-check",
            "mise exec -- uv run --no-sync maturin develop --release --locked --features local-network",
        ),
        (
            "rb-check",
            "BUNDLE_FROZEN=true mise exec -- bundle install --quiet",
        ),
        ("rb-check", "mise exec -- ruby scripts/compile.rb"),
    ] {
        assert!(
            recipe(r).iter().any(|l| untimed(l) == line),
            "{r} has no {line:?}"
        );
        want.push(line.to_owned());
    }
    // ts-check runs ts-fresh-check under `mise exec`; its napi build, with no
    // --target-dir, builds into the root target/.
    assert!(
        recipe("ts-check")
            .iter()
            .any(|l| untimed(l) == "mise exec -- ../../scripts/ts-fresh-check"),
        "ts-check runs no ts-fresh-check"
    );
    let script = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/ts-fresh-check"),
    )
    .unwrap();
    let script: Vec<String> = script.lines().map(|l| l.trim().to_owned()).collect();
    let napi: Vec<String> = logical(&script)
        .into_iter()
        .filter(|l| l.starts_with("node_modules/.bin/napi build "))
        .collect();
    assert_eq!(napi.len(), 1, "{napi:?}");
    assert!(!napi[0].contains("--target-dir"), "{}", napi[0]);
    want.push(format!("mise exec -- {}", napi[0]));
    for line in &want {
        assert!(warm.contains(line), "cache-warm has no {line:?}: {warm:?}");
    }
    // And nothing the gate doesn't compile (the slow tier's builds, ADR
    // 0008, fast local gate): each of its lines that runs cargo or a recipe
    // is one of those, or a line the gate runs itself (`just py-venv`).
    for line in &warm {
        if line.contains("cargo ") || line.starts_with("just ") {
            assert!(
                want.contains(line) || gate_lines.contains(line),
                "cache-warm builds what the gate doesn't: {line}"
            );
        }
    }
    for line in &warm {
        if line.starts_with("cargo test ") {
            assert!(line.ends_with(" --no-run"), "{line}");
        }
        for word in [
            "cargo run",
            "just gate",
            "just check",
            "rspec",
            "pytest",
            "vitest",
        ] {
            assert!(!line.contains(word), "cache-warm runs {word:?}: {line}");
        }
    }
}
