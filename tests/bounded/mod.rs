//! Shared by the Linux gate's tests: every child they spawn runs under a hard
//! limit that fails the test, so a
//! hang turns red instead of waiting.
#![allow(dead_code)]

use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const LIMIT: Duration = Duration::from_secs(60);

pub struct Run {
    pub code: Option<i32>,
    pub out: String,
    pub err: String,
}

/// Runs `cmd` with its output in `d/<name>.stdout` and `d/<name>.stderr`,
/// killing its process group and failing the test if it outlives `limit`.
pub fn bounded(d: &Path, name: &str, mut cmd: Command, limit: Duration) -> Run {
    std::fs::create_dir_all(d).unwrap();
    let out = d.join(format!("{name}.stdout"));
    let err = d.join(format!("{name}.stderr"));
    cmd.stdin(Stdio::null())
        .stdout(std::fs::File::create(&out).unwrap())
        .stderr(std::fs::File::create(&err).unwrap())
        .process_group(0);
    let mut child = cmd.spawn().unwrap();
    let start = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().unwrap() {
            break s;
        }
        if start.elapsed() > limit {
            // The group's other processes; not waited on, so it can't hang.
            let _ = Command::new("kill")
                .args(["-9", &format!("-{}", child.id())])
                .spawn();
            let _ = child.kill();
            let _ = child.wait();
            panic!(
                "timed out after {limit:?}; stderr:\n{}",
                std::fs::read_to_string(&err).unwrap()
            );
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    Run {
        code: status.code(),
        out: std::fs::read_to_string(out).unwrap(),
        err: std::fs::read_to_string(err).unwrap(),
    }
}

/// `bounded` with `LIMIT`.
pub fn run(d: &Path, name: &str, cmd: Command) -> Run {
    bounded(d, name, cmd, LIMIT)
}

/// git in `dir`, with a fixed identity and none of the variables that would
/// point it at another repository; the caller's own config and hooks apply.
pub fn git_cmd(dir: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::new("git");
    cmd.args(args)
        .current_dir(dir)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.invalid")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.invalid")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_COMMON_DIR");
    cmd
}

/// Runs git in `dir`, bounded, asserting it succeeds; its stdout, trimmed.
pub fn git(dir: &Path, args: &[&str]) -> String {
    let logs = dir.parent().unwrap().join("logs");
    let o = run(&logs, "git", git_cmd(dir, args));
    assert_eq!(
        o.code,
        Some(0),
        "git {args:?} in {}: {}",
        dir.display(),
        o.err
    );
    o.out.trim_end().to_owned()
}
