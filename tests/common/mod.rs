//! Shared by the integration tests: a child's output as text, and a child
//! run with a time limit, so a hang fails instead of blocking the suite.

#![allow(dead_code)]

use std::path::Path;
use std::process::{Command, Output};
use std::sync::{Mutex, MutexGuard};
use std::thread;

/// Held while `write_exec` has a file open for writing and while `spawn`
/// (and so `output_within`) spawns. A child forked while another thread of
/// the test binary holds a file open for writing keeps that descriptor until
/// its exec, and running the file meanwhile fails with ETXTBSY ("Text file
/// busy"); spawn returns only after the child's exec, so no spawn can
/// overlap a write. So a test binary that writes executables writes them
/// only with `write_exec` and spawns only through `spawn` or
/// `output_within` (`tests/write_spawn_lock.rs` checks both).
static EXEC_FILES: Mutex<()> = Mutex::new(());

fn exec_files() -> MutexGuard<'static, ()> {
    EXEC_FILES.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether some thread holds the write/spawn lock now.
pub fn exec_files_held() -> bool {
    matches!(
        EXEC_FILES.try_lock(),
        Err(std::sync::TryLockError::WouldBlock)
    )
}

/// Spawns `cmd` holding the write/spawn lock until its child has exec'd.
pub fn spawn(cmd: &mut Command) -> std::io::Result<std::process::Child> {
    let _held = exec_files();
    cmd.spawn()
}

/// Writes `text` to `path` (creating its directory) as an executable.
pub fn write_exec(path: &Path, text: &str) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let _held = exec_files();
    std::fs::write(path, text).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

pub fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

/// Waits for `child` (stdout and stderr piped) for at most `limit`, reading
/// its pipes meanwhile; past the limit it's killed and the test fails, and
/// so it does when a process it left behind still holds a pipe 10 s after
/// it ended. A hang fails with a message instead of blocking the suite.
pub fn bounded_output(mut child: std::process::Child, limit: std::time::Duration) -> Output {
    use std::io::Read;
    let (tx, rx) = std::sync::mpsc::channel();
    let readers: Vec<Box<dyn Read + Send>> = vec![
        Box::new(child.stdout.take().expect("stdout is piped")),
        Box::new(child.stderr.take().expect("stderr is piped")),
    ];
    for (i, mut pipe) in readers.into_iter().enumerate() {
        let tx = tx.clone();
        thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = pipe.read_to_end(&mut bytes);
            let _ = tx.send((i, bytes));
        });
    }
    let started = std::time::Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            panic!("the child ran past {limit:?} and was killed");
        }
        thread::sleep(std::time::Duration::from_millis(20));
    };
    let mut out = [Vec::new(), Vec::new()];
    for _ in 0..2 {
        let (i, bytes) = rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("a process the child left behind still holds its output pipe");
        out[i] = bytes;
    }
    let [stdout, stderr] = out;
    Output {
        status,
        stdout,
        stderr,
    }
}

/// `bounded_output` of `cmd`, its stdin closed, for at most 120 s.
pub fn output_within(cmd: &mut Command) -> Output {
    let child = spawn(
        cmd.stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped()),
    )
    .unwrap();
    bounded_output(child, std::time::Duration::from_secs(120))
}
