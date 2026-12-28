//! `.github/actions/setup-mise/action.yml`: the one mise setup ci.yml's
//! check job, cache-warm.yml's warm job and slow-tiers.yml's jobs share, so
//! mise's version, mise-action's pin and the per-runner sha256s live in one
//! place and every job restores the same mise cache. release.yml keeps its
//! own mise-action steps (scripts/release/workflow-check inspects them).
//! Read as text, line by line.
//!
//! Source claims, from actions/runner at b6d10b59c178914d331bcf03823133d5f9e366bb
//! (the newest commit touching src/Runner.Worker/Handlers/CompositeActionHandler.cs,
//! fetched 2026-12-21; the runner GitHub hosts is assumed to behave so):
//! - src/Runner.Worker/ActionManager.cs: an action inside a composite with a
//!   `post` gets it queued ("if (definition.Data.Execution.HasPost && depth > 0)"),
//!   its condition its own `post-if` ("clonedAction.Condition =
//!   definition.Data.Execution.CleanupCondition"); mise-action's is
//!   "post-if: always()" (its action.yml at 924e7c5).
//! - src/Runner.Worker/ActionManifestManager.cs: a composite's own
//!   "CleanupCondition = "always()"", and
//!   src/Runner.Worker/Handlers/CompositeActionHandler.cs runs, in its post
//!   stage, the post of each inner step that ran ("Only register post steps
//!   for steps that actually ran").
//! - src/Runner.Worker/FileCommandManager.cs: an inner step's saved state
//!   goes to "context.Root.EmbeddedIntraActionState[id]", which
//!   CompositeActionHandler.cs hands to its post
//!   ("EmbeddedIntraActionState.TryGetValue(step.Action.Id, ...)"), so
//!   mise-action's post finds the cache key its main step saved.
//! - src/Runner.Worker/ActionRunner.cs: a local action refuses only `pre`
//!   ("`pre` execution is not supported for local action").
//! - src/Runner.Worker/action_yaml.json: a composite step's `with` may read
//!   `runner` ("step-with": "context": [..., "runner", ...]), which the
//!   action's `sha256` picks the runner's sum by.
//!
//! So mise-action's post step, which saves the mise cache, still runs, as
//! before, whatever the job's result.

mod workflow;

use workflow::{SETUP_MISE, block, children, field, lines, mise_sums, read_action, steps};

/// The jobs that set up mise through the action: (workflow, job).
const JOBS: [(&str, &str); 5] = [
    ("ci.yml", "check"),
    ("cache-warm.yml", "warm"),
    ("slow-tiers.yml", "slow"),
    ("slow-tiers.yml", "macos"),
    ("slow-tiers.yml", "real"),
];

/// The runners those jobs may use, in the order of the sums the action's
/// `sha256` picks by `runner.os` and `runner.arch`: macos-arm64,
/// linux-arm64, linux-x64. Which platform's sum belongs to which runner
/// isn't checked here (that needs the release's checksums file); a swap
/// fails closed, with a mismatch on every run.
const RUNNERS: [&str; 3] = ["macos-latest", "ubuntu-24.04-arm", "ubuntu-24.04"];

fn action() -> String {
    read_action(SETUP_MISE)
}

/// The action's steps, each as its lines.
fn action_steps(text: &str) -> Vec<Vec<&str>> {
    let ls = lines(text);
    let runs = block(&ls, "runs", 0);
    let mut out: Vec<Vec<&str>> = Vec::new();
    for l in &block(&runs, "steps", 2)[1..] {
        if l.starts_with("    - ") {
            out.push(vec![l]);
        } else {
            out.last_mut().expect("a step").push(l);
        }
    }
    out
}

/// One composite step, mise-action pinned by SHA, installing a pinned mise
/// checked by sha256 per runner, with mise.lock's pins (`--locked`), and a
/// mise cache keyed by its files only (no date). No inputs: no caller can
/// change what it installs or its cache key.
#[test]
fn it_is_one_pinned_mise_action_step_with_a_checked_mise() {
    let text = action();
    let ls = lines(&text);
    assert_eq!(children(&ls, "runs", 0), ["using", "steps"], "{ls:?}");
    assert!(ls.contains(&"  using: composite"), "{ls:?}");
    assert!(
        !ls.iter().any(|l| l.starts_with("inputs:")),
        "the action takes inputs"
    );
    workflow::assert_pinned(&text);
    let all = action_steps(&text);
    assert_eq!(all.len(), 1, "{all:?}");
    let mise = &all[0];
    assert!(
        field(mise, "uses").is_some_and(|u| u.starts_with("jdx/mise-action@")),
        "{mise:?}"
    );
    assert_eq!(field(mise, "if"), None, "{mise:?}");
    // X.Y.Z, digits only.
    let version = field(mise, "version").expect("a version");
    let parts: Vec<&str> = version.split('.').collect();
    assert!(
        parts.len() == 3
            && parts
                .iter()
                .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())),
        "{version}"
    );
    let (macos, arm, x64) =
        mise_sums(field(mise, "sha256").expect("a sha256")).expect("a per-runner sha256");
    for sum in [macos, arm, x64] {
        assert!(
            // Lowercase: mise-action compares it with a lowercase hex digest.
            sum.len() == 64 && sum.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')),
            "{sum}"
        );
    }
    // mise.lock's versions and checksums, and an error where it has no entry
    // for the runner's platform (ADR 0002). Given here, not left to
    // mise-action's own detection of the lock, which can turn off unseen.
    assert_eq!(field(mise, "install_args"), Some("--locked"), "{mise:?}");
    // Saved after the other Rubies install; no date in the key.
    assert_eq!(field(mise, "cache_save_post"), Some("true"), "{mise:?}");
    assert_eq!(field(mise, "cache_max_age_days"), Some("0"), "{mise:?}");
    for word in ["sudo", "apt-get", "apt ", "self-hosted"] {
        assert!(!ls.join("\n").contains(word), "the action names {word}");
    }
}

/// Each job's runners, from its matrix (`- os: <runner>` items or an
/// `os: [<runner>, ...]` list) when its `runs-on` is the matrix's, else its
/// `runs-on` itself.
fn job_runners<'a>(job: &[&'a str]) -> Vec<&'a str> {
    let runs_on = job
        .iter()
        .find_map(|l| l.strip_prefix("    runs-on: "))
        .expect("runs-on");
    if runs_on != "${{ matrix.os }}" {
        return vec![runs_on];
    }
    let mut out = Vec::new();
    for l in block(job, "strategy", 4) {
        let t = l.trim();
        if let Some(os) = t.strip_prefix("- os: ") {
            out.push(os);
        } else if let Some(list) = t.strip_prefix("os: [").and_then(|r| r.strip_suffix(']')) {
            out.extend(list.split(", "));
        }
    }
    assert!(!out.is_empty(), "no runners: {job:?}");
    out
}

/// Every job that installs mise does it through the action, once, and no
/// workflow but release.yml names mise-action or a sum of its own: a mise
/// bump changes the action (and release.yml, and scripts/mise-pinned,
/// tests/mise_pinned.rs). Each job runs only on a runner the action's sums
/// cover, so a new runner fails here until its sum is considered.
#[test]
fn every_workflow_but_the_release_sets_up_mise_through_it() {
    for name in ["ci.yml", "cache-warm.yml", "slow-tiers.yml"] {
        let text = workflow::read(name);
        let code = lines(&text).join("\n");
        for word in ["jdx/mise-action", "mise_sha256", "sha256:"] {
            assert!(!code.contains(word), "{name} names {word}");
        }
    }
    for (name, job_key) in JOBS {
        let text = workflow::read(name);
        let ls = lines(&text);
        let job = block(&ls, job_key, 2);
        let uses: Vec<Vec<&str>> = steps(&job)
            .into_iter()
            .filter(|s| field(s, "uses") == Some(SETUP_MISE))
            .collect();
        assert_eq!(uses.len(), 1, "{name} {job_key}: {uses:?}");
        // No `with:`: the action takes no inputs.
        assert!(
            uses[0].iter().all(|l| !l.trim_start().starts_with("with:")),
            "{name} {job_key}: {uses:?}"
        );
        for runner in job_runners(&job) {
            assert!(
                RUNNERS.contains(&runner),
                "{name} {job_key}: {runner} has no sum in the action"
            );
        }
    }
}
