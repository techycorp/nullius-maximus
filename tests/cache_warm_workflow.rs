//! `.github/workflows/cache-warm.yml` (AGENTS.md, "CI and the gate's
//! suites"): with no CI run on master, a cache a PR saves is seen only by
//! that PR, so this job saves the mise cache (the tools in mise.toml and the
//! other Rubies, which macOS and Linux build from source) on master, where
//! every PR can restore it. It runs on a push to master that changes the
//! hashed mise config or the workflow, and by hand; builds nothing else,
//! runs no gate, and blocks nothing (no PR trigger). A run that fails or is
//! cancelled up to its other Rubies saves no mise tools cache (the mise
//! binary's own cache, pinned by sha256, may still be saved). The cargo
//! cache isn't shared: each PR's runs save their own, keyed by job and
//! scope.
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
//! Assumptions, not run: GitHub runs an `if: cancelled()` step and the post
//! steps after a cancel, from memory of GitHub's docs on status check
//! functions (not re-read, 2026-12-12); a `timeout-minutes` stop counting
//! as cancelled isn't checked.

mod workflow;

use workflow::{block, children, field, lines, steps};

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

#[test]
fn it_runs_on_a_push_to_master_that_changes_the_mise_key_or_by_hand() {
    let text = warm();
    let ls = lines(&text);
    // A push, or by hand (workflow_dispatch) to re-warm after an image
    // change, an eviction or a cache_key_prefix bump.
    assert_eq!(children(&ls, "on", 0), ["push", "workflow_dispatch"]);
    let on = block(&ls, "on", 0);
    let push = block(&on, "push", 2);
    assert!(push.contains(&"    branches: [master]"), "{push:?}");
    let mut paths = trigger_paths(&text);
    paths.sort();
    let mut want: Vec<String> = MISE_KEY_FILES.map(str::to_owned).to_vec();
    want.push(SELF.to_owned());
    want.sort();
    assert_eq!(paths, want);
    // The repo's own mise config and its lock are among them.
    for file in ["mise.toml", "mise.lock"] {
        assert!(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(file)
                .is_file(),
            "no {file}"
        );
    }
}

/// A step's lines without its `if:`, for comparing a check job's step with
/// the warm job's.
fn bare<'a>(step: &[&'a str]) -> Vec<&'a str> {
    step.iter()
        .copied()
        .filter(|l| !l.trim_start().starts_with("if:"))
        .collect()
}

fn mise_steps<'a>(job: &[&'a str]) -> Vec<Vec<&'a str>> {
    steps(job)
        .into_iter()
        .filter(|s| {
            field(s, "name") == Some("Other Rubies")
                || field(s, "uses").is_some_and(|u| u.starts_with("jdx/mise-action@"))
        })
        .map(|s| bare(&s))
        .collect()
}

#[test]
fn its_mise_steps_are_the_check_jobs_and_keyed_by_files_only() {
    let ci = workflow::read("ci.yml");
    let ci_ls = lines(&ci);
    let check = block(&ci_ls, "check", 2);
    let text = warm();
    let ls = lines(&text);
    assert_eq!(children(&ls, "jobs", 0), ["warm"]);
    let job = block(&ls, "warm", 2);
    let want = mise_steps(&check);
    assert_eq!(want.len(), 2, "{want:?}");
    assert_eq!(mise_steps(&job), want);
    assert!(
        want[0].contains(&"          cache_max_age_days: 0"),
        "{:?}",
        want[0]
    );
    // The same runners, each with the same pinned binary checksum.
    assert_eq!(block(&job, "strategy", 4), block(&check, "strategy", 4));
}

/// Checkout, mise and the other Rubies: nothing else is built or run.
#[test]
fn it_warms_only_the_mise_cache_and_runs_no_gate() {
    let text = warm();
    let ls = lines(&text);
    let job = block(&ls, "warm", 2);
    let kinds: Vec<String> = steps(&job)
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
            "jdx/mise-action",
            "Other Rubies",
            "Drop a failed run's mise data",
        ]
    );
    let code = ls.join("\n");
    for word in ["just ", "cargo ", "rust-cache"] {
        assert!(!code.contains(word), "it runs {word:?}");
    }
}

/// The cargo cache isn't shared: it is keyed by the job and the scope
/// (pinned only here), saved by each PR's own runs, instead of one shared
/// key nothing on master fills.
#[test]
fn the_cargo_cache_is_keyed_by_job_and_scope() {
    let ci = workflow::read("ci.yml");
    assert!(
        !ci.contains("shared-key"),
        "ci.yml's rust-cache has a shared-key"
    );
    // Keyed by the scope as well: an exact hit never saves (rust-cache
    // v2.9.3), so without it a narrow scope's partial target/ would be
    // restored, and never replaced, by every wider run.
    let ls = lines(&ci);
    let cargo = steps(&block(&ls, "check", 2))
        .into_iter()
        .find(|s| field(s, "uses").is_some_and(|u| u.starts_with("Swatinem/rust-cache@")))
        .expect("a rust-cache step");
    assert_eq!(
        field(&cargo, "key"),
        Some("${{ needs.scope.outputs.suites }}"),
        "{cargo:?}"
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

/// Neither workflow nor either job sets anything that enters mise's key or
/// its install (MISE_ENV, MISE_DATA_DIR, ...): the check job's only setting
/// is NMAX_GATE_FORCE, and the warm job has none.
#[test]
fn nothing_outside_the_steps_changes_one_mise_key() {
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
    let job = block(&ls, "warm", 2);
    assert!(!job.contains(&"    env:"), "{job:?}");
}
