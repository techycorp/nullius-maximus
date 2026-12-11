//! `scripts/run-timed`: how it ends a step's process group. Each run's output goes to files, so a process it leaves behind
//! can't hold a pipe the test reads; every wait has a limit.
mod common;

use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus};
use std::time::{Duration, Instant};

fn script() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/run-timed")
}

/// An empty directory for one test.
fn dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("run-timed-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Starts `cmd` with stdin closed and its output in `dir`'s out and err.
fn start(cmd: &mut Command, dir: &Path) -> Child {
    cmd.stdin(std::process::Stdio::null())
        .stdout(std::fs::File::create(dir.join("out")).unwrap())
        .stderr(std::fs::File::create(dir.join("err")).unwrap())
        .spawn()
        .unwrap()
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

/// Waits until `path` exists, for at most 60 s; fails if the run ends first
/// or the limit passes (then it's killed).
fn wait_for(child: &mut Child, path: &Path, dir: &Path) {
    let started = Instant::now();
    while !path.exists() {
        let ended = child.try_wait().unwrap().is_some();
        let late = started.elapsed() > Duration::from_secs(60);
        if ended || late {
            let _ = child.kill();
            let _ = child.wait();
            panic!(
                "run-timed {} before {} appeared; its stderr:\n{}",
                if ended { "ended" } else { "ran 60 s" },
                path.display(),
                read(&dir.join("err"))
            );
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The run's exit status within `limit`, or None (it's killed then).
fn exit_within(child: &mut Child, limit: Duration) -> Option<ExitStatus> {
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return Some(status);
        }
        if started.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Sends `signal` to `pid`; whether a process got it.
fn signal(signal: &str, pid: &str) -> bool {
    common::output_within(Command::new("kill").args([&format!("-{signal}"), pid.trim()]))
        .status
        .success()
}

/// Whether the process with the PID in `file` still exists.
fn alive(file: &Path) -> bool {
    let pid = read(file);
    assert!(!pid.trim().is_empty(), "no PID in {}", file.display());
    signal("0", &pid)
}

/// Ends the process with the PID in `file` if it's still there.
fn reap(file: &Path) {
    let pid = read(file);
    if !pid.trim().is_empty() {
        signal("KILL", &pid);
    }
}

/// A step that records its PID in `pid`, says it's ready, then sleeps 60 s.
fn sleeper(dir: &Path) -> String {
    format!(
        "echo $$ > '{pid}'; : > '{ready}'; exec sleep 60",
        pid = dir.join("pid").display(),
        ready = dir.join("ready").display()
    )
}

#[test]
fn a_second_stop_signal_right_after_the_first_still_ends_the_group_with_the_first_s_code() {
    let d = dir("twosignals");
    let mut run = start(
        Command::new(script()).args(["600", "1", "sh", "-c", &sleeper(&d)]),
        &d,
    );
    wait_for(&mut run, &d.join("ready"), &d);
    let me = run.id().to_string();
    assert!(signal("INT", &me), "no run-timed to interrupt");
    signal("TERM", &me);
    let status = exit_within(&mut run, Duration::from_secs(20));
    let pid_alive = alive(&d.join("pid"));
    reap(&d.join("pid"));
    let status = status.expect("run-timed ran 20 s after the signals");
    assert_eq!(
        status.code(),
        Some(130),
        "run-timed's exit ({status:?}); its stderr:\n{}",
        read(&d.join("err"))
    );
    assert!(!pid_alive, "the step outlived run-timed");
}

/// Perl restores the default action of every signal once `exit` begins, so
/// a stop arriving while run-timed exits would end it with that signal.
/// The second stop goes once the step is gone, when run-timed is ending.
#[test]
fn a_stop_signal_while_run_timed_exits_leaves_the_first_stop_s_code() {
    let d = dir("exiting");
    let mut run = start(
        Command::new(script()).args(["600", "1", "sh", "-c", &sleeper(&d)]),
        &d,
    );
    wait_for(&mut run, &d.join("ready"), &d);
    let me = run.id().to_string();
    assert!(signal("INT", &me), "no run-timed to interrupt");
    let started = Instant::now();
    while alive(&d.join("pid")) && started.elapsed() < Duration::from_secs(20) {
        std::thread::sleep(Duration::from_millis(5));
    }
    signal("TERM", &me);
    let status = exit_within(&mut run, Duration::from_secs(20));
    let status = status.expect("run-timed ran 20 s after the signals");
    assert_eq!(
        status.code(),
        Some(130),
        "run-timed's exit ({status:?}); its stderr:\n{}",
        read(&d.join("err"))
    );
}

/// Starts run-timed with `sig` ignored when `ignored`, as `nohup` does for
/// SIGHUP and a shell for a background job's SIGINT; the step records how it
/// finds `sig` (perl's view of it) before it's ready.
fn ignored_run(d: &Path, sig: &str, ignored: bool) -> Child {
    let step = format!(
        "perl -e 'print $SIG{{{sig}}} // q(DEFAULT)' > '{seen}'; {sleeper}",
        seen = d.join("seen").display(),
        sleeper = sleeper(d)
    );
    let ignore = if ignored {
        format!("$SIG{{{sig}}} = 'IGNORE'; ")
    } else {
        String::new()
    };
    let mut cmd = Command::new("perl");
    cmd.arg("-e")
        .arg(format!("{ignore}exec @ARGV or die"))
        .arg(script())
        .args(["600", "1", "sh", "-c", &step]);
    start(&mut cmd, d)
}

/// SIGHUP and SIGINT: run-timed gets the ignored signal, then a stop of a
/// higher number, which perl dispatches after it when both are pending, so
/// the exit code says which stopped the run. SIGTERM, the highest of the
/// stops, has no such follower: for it only the step's view is checked.
#[test]
fn an_ignored_stop_signal_stays_ignored_for_run_timed_and_the_step() {
    for (sig, then, own, then_code) in [
        ("HUP", Some("INT"), 129, 130),
        ("INT", Some("TERM"), 130, 143),
        ("TERM", None, 143, 0),
    ] {
        for ignored in [true, false] {
            let d = dir(&format!("ignored-{sig}-{ignored}"));
            let mut run = ignored_run(&d, sig, ignored);
            wait_for(&mut run, &d.join("ready"), &d);
            let me = run.id().to_string();
            let code = match then {
                Some(then) => {
                    assert!(signal(sig, &me), "{sig}: no run-timed to signal");
                    signal(then, &me);
                    if ignored { then_code } else { own }
                }
                None if ignored => {
                    signal("INT", &me);
                    130
                }
                None => {
                    signal(sig, &me);
                    own
                }
            };
            let status = exit_within(&mut run, Duration::from_secs(20));
            reap(&d.join("pid"));
            let status = status.expect("run-timed ran 20 s after the signals");
            let seen = if ignored { "IGNORE" } else { "DEFAULT" };
            assert_eq!(status.code(), Some(code), "SIG{sig} ignored: {ignored}");
            assert_eq!(read(&d.join("seen")), seen, "SIG{sig} ignored: {ignored}");
        }
    }
}

#[test]
fn a_step_that_exits_has_what_it_left_in_its_group_ended_before_run_timed_returns() {
    for ignore_term in [false, true] {
        let d = dir(&format!("leftover-{ignore_term}"));
        let trap = if ignore_term { "trap '' TERM; " } else { "" };
        let step = format!(
            "{trap}(sleep 60) & echo $! > '{left}'; exit 3",
            left = d.join("left").display()
        );
        let mut run = start(
            Command::new(script()).args(["600", "1", "sh", "-c", &step]),
            &d,
        );
        let status = exit_within(&mut run, Duration::from_secs(20));
        let left_alive = alive(&d.join("left"));
        reap(&d.join("left"));
        let status = status.expect("run-timed ran 20 s");
        assert_eq!(status.code(), Some(3), "ignore_term {ignore_term}");
        assert!(
            !left_alive,
            "ignore_term {ignore_term}: the step's leftover outlived run-timed"
        );
    }
}

/// A step that leaves a zombie in its group that no one in the group can
/// reap: a child forks a grandchild (which exits at once, staying in the
/// group as a zombie), then leaves the group (setsid) and sleeps without
/// reaping it. The child's PID goes to `outside`; then the step runs
/// `sleeper`. Perl's arguments for run-timed.
fn zombie_step(d: &Path) -> Vec<String> {
    let code = format!(
        r#"
        my $outside = fork // die "fork: $!";
        if ($outside == 0) {{
            my $zombie = fork // POSIX::_exit(1);
            POSIX::_exit(0) if $zombie == 0;
            POSIX::setsid() or POSIX::_exit(1);
            open my $f, ">", "{outside}.tmp" or POSIX::_exit(1);
            print $f $$;
            close $f;
            rename "{outside}.tmp", "{outside}" or POSIX::_exit(1);
            sleep 60;
            POSIX::_exit(0);
        }}
        select(undef, undef, undef, 0.02) until -e "{outside}";
        exec "sh", "-c", q{{{sleeper}}};
        "#,
        outside = d.join("outside").display(),
        sleeper = sleeper(d)
    );
    vec!["perl".into(), "-MPOSIX".into(), "-e".into(), code]
}

#[test]
fn a_group_member_that_outlives_the_sigkill_by_the_grace_fails_run_timed() {
    let d = dir("zombie");
    let mut run = start(
        Command::new(script())
            .args(["600", "1"])
            .args(zombie_step(&d)),
        &d,
    );
    wait_for(&mut run, &d.join("ready"), &d);
    assert!(
        signal("ALRM", &run.id().to_string()),
        "no run-timed to alarm"
    );
    let status = exit_within(&mut run, Duration::from_secs(20));
    reap(&d.join("outside"));
    let status = status.expect("run-timed ran 20 s after the alarm");
    assert_eq!(status.code(), Some(125));
    assert_eq!(
        read(&d.join("err")),
        "run-timed: a process of the group was still there 1 s after SIGKILL\n"
    );
}
