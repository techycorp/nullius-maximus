//! The write/spawn lock in `tests/common` (`write_exec`, `spawn`,
//! `output_within`): no child is forked while a test binary has an
//! executable it writes open for writing, so no child holds that descriptor
//! when the file runs (ETXTBSY, "Text file busy", on Linux).
//!
//! Each half of the contract is shown at the moment it matters, held there
//! by the kernel rather than by timing: a child paused between its fork and
//! its exec, and a write blocked on a FIFO no one reads yet. The two run one
//! at a time, so neither sees the other's hold.

mod common;

use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::thread;

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn one_at_a_time() -> std::sync::MutexGuard<'static, ()> {
    ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner())
}

#[test]
fn a_spawn_holds_the_lock_until_its_child_has_execd() {
    let _one = one_at_a_time();
    let (mut forked_r, forked_w) = std::io::pipe().unwrap();
    let (go_r, mut go_w) = std::io::pipe().unwrap();
    let mut cmd = Command::new("true");
    // SAFETY: the hook only writes and reads its own pipes, which
    // allocates nothing and takes no lock.
    unsafe {
        cmd.pre_exec(move || {
            (&forked_w).write_all(b"f")?;
            (&go_r).read_exact(&mut [0u8; 1])
        });
    }
    let spawner = thread::spawn(move || common::spawn(&mut cmd).unwrap().wait().unwrap());
    forked_r.read_exact(&mut [0u8; 1]).unwrap();
    let held = common::exec_files_held();
    go_w.write_all(b"g").unwrap();
    assert!(spawner.join().unwrap().success());
    assert!(
        held,
        "a child forked but not yet exec'd, and the lock was free"
    );
}

/// When the writer thread unwinds (write_exec panicked, perhaps before it
/// opened the FIFO), opens the FIFO for writing and closes it, so the
/// test's blocking open and read return (EOF) and the join reports the
/// panic, instead of the test waiting forever for a writer.
struct WakeReader(PathBuf);

impl Drop for WakeReader {
    fn drop(&mut self) {
        if thread::panicking() {
            let _ = std::fs::OpenOptions::new().write(true).open(&self.0);
        }
    }
}

#[test]
fn write_exec_holds_the_lock_while_its_file_is_open_for_writing() {
    let _one = one_at_a_time();
    let dir = tempfile::tempdir().unwrap();
    let fifo = dir.path().join("fifo");
    let made = common::output_within(Command::new("mkfifo").arg(&fifo));
    assert!(made.status.success(), "mkfifo: {}", common::text(&made));
    // More than any pipe buffer, so the write blocks until it's read.
    let text = "#".repeat(1 << 20);
    let writer = {
        let (fifo, text) = (fifo.clone(), text.clone());
        thread::spawn(move || {
            let _wake = WakeReader(fifo.clone());
            common::write_exec(&fifo, &text)
        })
    };
    let mut reader = std::fs::File::open(Path::new(&fifo)).unwrap();
    let held = common::exec_files_held();
    let mut read = String::new();
    reader.read_to_string(&mut read).unwrap();
    writer.join().unwrap();
    assert_eq!(read.len(), text.len());
    assert!(held, "write_exec had its file open, and the lock was free");
}
