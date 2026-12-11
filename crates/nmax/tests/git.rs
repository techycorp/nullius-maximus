//! nmax's own claims about git (Decision 28): what the own-repo rule
//! (Decision 32) relies on when it asks `git remote get-url` for the
//! claim's own repo (`nmax::git::system_git`; the answer is read by
//! `nmax_core::quote::read_get_url`). The fast and real-tier tests (the
//! git CLI, in temp repositories, isolated from the user's and the
//! system's config) both run in `just check`. The interface's version
//! probe checks each claim's `>=2.56.1` against the git that runs
//! (Decision 43): not `=`, so a git update doesn't turn the gate red
//! before anyone reads git's changelog.

mod tempgit;

use nmax::{asserting, claim, stand_in};
use tempgit::{Temp, command, command_with_global, git};

/// A question asked of git in a fresh setup.
#[derive(Clone, Copy, Debug)]
pub enum Ask {
    /// `get-url --all origin` where origin is `gh:o/r` and the global
    /// config says `url."git@github.com:".insteadOf = gh:`.
    InsteadOf,
    /// `get-url --push --all origin` where origin has a `pushurl`.
    PushUrl,
    /// `get-url --all origin` in a linked worktree of a repo with an origin.
    Worktree,
    /// `get-url --all origin` in a directory in no repository.
    Outside,
    /// `get-url --all origin` in a repository with no remotes.
    NoOrigin,
    /// `git --version`, the version probe's question.
    Version,
}

/// git's answer: its stdout, trimmed, when it exits 0; otherwise its exit
/// code (`None`: no code, or git didn't start) and its first stderr line.
pub type Answer = Result<String, (Option<i32>, String)>;

pub struct Git {
    ask: fn(Ask) -> Answer,
}

const MAIN: &str = "https://github.com/o/r.git";
const PUSH: &str = "https://github.com/o/r-push.git";
const NOT_A_REPO: &str = "fatal: not a git repository (or any of the parent directories): .git";

fn answer(out: std::io::Result<std::process::Output>) -> Answer {
    match out {
        Ok(o) if o.status.success() => Ok(String::from_utf8_lossy(&o.stdout).trim().to_owned()),
        Ok(o) => Err((
            o.status.code(),
            String::from_utf8_lossy(&o.stderr)
                .lines()
                .next()
                .unwrap_or("")
                .to_owned(),
        )),
        Err(_) => Err((None, String::new())),
    }
}

fn get_url(dir: &std::path::Path, push: bool) -> Answer {
    let mut args = vec!["remote", "get-url", "--all"];
    if push {
        args.push("--push");
    }
    args.push("origin");
    answer(command(dir).args(&args).output())
}

/// The real git CLI, run as nmax runs it, each question in its own temp
/// directory.
fn real_ask(ask: Ask) -> Answer {
    let t = Temp::new();
    let d = t.path();
    match ask {
        Ask::InsteadOf => {
            let repo = d.join("repo");
            std::fs::create_dir(&repo).expect("repo dir");
            git(&repo, &["init", "-q"]);
            git(&repo, &["remote", "add", "origin", "gh:o/r"]);
            let global = d.join("gitconfig");
            std::fs::write(&global, "[url \"git@github.com:\"]\n\tinsteadOf = gh:\n")
                .expect("global config");
            answer(
                command_with_global(&repo, &global)
                    .args(["remote", "get-url", "--all", "origin"])
                    .output(),
            )
        }
        Ask::PushUrl => {
            git(d, &["init", "-q"]);
            git(d, &["remote", "add", "origin", MAIN]);
            git(d, &["config", "remote.origin.pushurl", PUSH]);
            get_url(d, true)
        }
        Ask::Worktree => {
            let main = d.join("main");
            std::fs::create_dir(&main).expect("main dir");
            git(&main, &["init", "-q"]);
            git(&main, &["remote", "add", "origin", MAIN]);
            git(&main, &["worktree", "add", "-q", "../wt"]);
            get_url(&d.join("wt"), false)
        }
        Ask::Outside => get_url(d, false),
        Ask::NoOrigin => {
            git(d, &["init", "-q"]);
            get_url(d, false)
        }
        Ask::Version => answer(command(d).arg("--version").output()),
    }
}

/// git missing: nothing starts.
fn not_found(_: Ask) -> Answer {
    Err((None, String::new()))
}

/// The version probe (Decision 43): `git --version`'s third field, asked
/// of the value as its claims ask it ("git version 2.56.1": the field's
/// choice is an observation, git 2.56.1, 2026-12-08).
fn git_version(g: &Git) -> Result<String, Box<dyn std::error::Error>> {
    let out = (g.ask)(Ask::Version)
        .map_err(|(code, line)| format!("git --version exited {code:?}: {line}"))?;
    match out.split_whitespace().nth(2) {
        Some(v) => Ok(v.to_owned()),
        None => Err(format!("git --version printed {out:?}").into()),
    }
}

nmax::interface! {
    GIT: Git,
    about = "git:cli",
    real = || Ok(Git { ask: real_ask }),
    unreachable = || Git { ask: not_found },
    version_probe = git_version,
}

/// git 2.56.1, observed 2026-12-05.
fn as_observed(ask: Ask) -> Answer {
    match ask {
        Ask::InsteadOf => Ok("git@github.com:o/r".into()),
        Ask::PushUrl => Ok(PUSH.into()),
        Ask::Worktree => Ok(MAIN.into()),
        Ask::Outside => Err((Some(128), NOT_A_REPO.into())),
        Ask::NoOrigin => Err((Some(2), "error: No such remote 'origin'".into())),
        Ask::Version => Ok("git version 2.56.1".into()),
    }
}

#[stand_in(GIT)]
fn git_as_observed() -> Git {
    Git { ask: as_observed }
}

/// `insteadOf` not applied: the URL as configured.
#[stand_in(GIT)]
fn ignores_instead_of() -> Git {
    Git {
        ask: |a| match a {
            Ask::InsteadOf => Ok("gh:o/r".into()),
            a => as_observed(a),
        },
    }
}

/// The fetch URL even when a pushurl is set.
#[stand_in(GIT)]
fn push_gives_the_url() -> Git {
    Git {
        ask: |a| match a {
            Ask::PushUrl => Ok(MAIN.into()),
            a => as_observed(a),
        },
    }
}

/// A linked worktree knows no remotes.
#[stand_in(GIT)]
fn worktree_has_no_remote() -> Git {
    Git {
        ask: |a| match a {
            Ask::Worktree => Err((Some(2), "error: No such remote 'origin'".into())),
            a => as_observed(a),
        },
    }
}

/// Outside a repository, exit 128 with another message: nmax would read
/// it as a failure, not as "no repository".
#[stand_in(GIT)]
fn outside_says_something_else() -> Git {
    Git {
        ask: |a| match a {
            Ask::Outside => Err((Some(128), "fatal: unable to read config".into())),
            a => as_observed(a),
        },
    }
}

/// No such remote exits 1: nmax would read it as a failure.
#[stand_in(GIT)]
fn no_origin_exits_1() -> Git {
    Git {
        ask: |a| match a {
            Ask::NoOrigin => Err((Some(1), "error: No such remote 'origin'".into())),
            a => as_observed(a),
        },
    }
}

#[claim(GIT,
    statement = "git remote get-url --all origin prints origin's URL with url.<base>.insteadOf from the global config applied",
    scope = "git run as nmax::git::system_git runs it (LC_ALL=C, hook variables removed), in temp repositories, with the user's and the system's config replaced (GIT_CONFIG_GLOBAL, GIT_CONFIG_NOSYSTEM, GIT_CEILING_DIRECTORIES); real use asks in the consumer's checkout under their own config",
    version = ">=2.56.1",
    control = none,
    faithful = [git_as_observed],
    fails_if = [ignores_instead_of])]
fn get_url_applies_instead_of(g: &Git) {
    let a = (g.ask)(Ask::InsteadOf);
    asserting(|| assert_eq!(a, Ok("git@github.com:o/r".to_owned())));
}

#[claim(GIT,
    statement = "git remote get-url --push --all origin prints the remote's pushurl when one is set",
    scope = "git run as nmax::git::system_git runs it (LC_ALL=C, hook variables removed), in temp repositories, with the user's and the system's config replaced (GIT_CONFIG_GLOBAL, GIT_CONFIG_NOSYSTEM, GIT_CEILING_DIRECTORIES); real use asks in the consumer's checkout under their own config",
    version = ">=2.56.1",
    control = none,
    faithful = [git_as_observed],
    fails_if = [push_gives_the_url])]
fn push_get_url_prints_the_pushurl(g: &Git) {
    let a = (g.ask)(Ask::PushUrl);
    asserting(|| assert_eq!(a, Ok(PUSH.to_owned())));
}

#[claim(GIT,
    statement = "in a linked worktree, git remote get-url answers with the main checkout's origin",
    scope = "git run as nmax::git::system_git runs it (LC_ALL=C, hook variables removed), in temp repositories, with the user's and the system's config replaced (GIT_CONFIG_GLOBAL, GIT_CONFIG_NOSYSTEM, GIT_CEILING_DIRECTORIES); real use asks in the consumer's checkout under their own config",
    version = ">=2.56.1",
    control = none,
    faithful = [git_as_observed],
    fails_if = [worktree_has_no_remote])]
fn worktree_shares_the_origin(g: &Git) {
    let a = (g.ask)(Ask::Worktree);
    asserting(|| assert_eq!(a, Ok(MAIN.to_owned())));
}

/// A refusal: the control (git answers inside a repository) shows the
/// setup works, so the exit is git's own refusal, not a broken run.
#[claim(GIT,
    statement = "outside a repository, git remote get-url exits with code 128 and, under LC_ALL=C, says \"not a git repository\" on stderr",
    scope = "git run as nmax::git::system_git runs it (LC_ALL=C, hook variables removed), in temp repositories, with the user's and the system's config replaced (GIT_CONFIG_GLOBAL, GIT_CONFIG_NOSYSTEM, GIT_CEILING_DIRECTORIES); real use asks in the consumer's checkout under their own config",
    version = ">=2.56.1",
    control = get_url_applies_instead_of,
    faithful = [git_as_observed],
    fails_if = [outside_says_something_else])]
fn outside_a_repository_get_url_fails(g: &Git) {
    let a = (g.ask)(Ask::Outside);
    asserting(|| {
        let (code, line) = a.as_ref().expect_err("git refuses");
        assert_eq!(*code, Some(128));
        assert!(line.contains("not a git repository"), "{line}");
    });
}

/// A refusal, as above.
#[claim(GIT,
    statement = "in a repository with no origin remote, git remote get-url --all origin exits with code 2",
    scope = "git run as nmax::git::system_git runs it (LC_ALL=C, hook variables removed), in temp repositories, with the user's and the system's config replaced (GIT_CONFIG_GLOBAL, GIT_CONFIG_NOSYSTEM, GIT_CEILING_DIRECTORIES); real use asks in the consumer's checkout under their own config",
    version = ">=2.56.1",
    control = get_url_applies_instead_of,
    faithful = [git_as_observed],
    fails_if = [no_origin_exits_1])]
fn no_origin_exits_2(g: &Git) {
    let a = (g.ask)(Ask::NoOrigin);
    asserting(|| assert_eq!(a.map_err(|(code, _)| code), Err(Some(2))));
}
