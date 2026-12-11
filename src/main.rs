use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use nmax_core::Vocabulary;
use nmax_core::ratchet as rules;
use nullius_maximus::ratchet;
use nullius_maximus::{MANIFEST, check_repo};

#[derive(Parser)]
#[command(
    name = "nmax",
    version,
    about = "nullius-maximus: checks the claims a repo makes about the systems it depends on, and the tests behind them"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Check a repo's vendor-claims.toml against its fakes and vendor tests
    Check {
        /// Repo root (default: the current directory)
        #[arg(long)]
        root: Option<PathBuf>,
        /// Manifest path (default: <root>/vendor-claims.toml)
        #[arg(long)]
        manifest: Option<PathBuf>,
    },
    /// The assumption ratchet: the assumptions `cargo test --workspace
    /// <args> -- --list` names (tests ending `::nmax_assumption`) must
    /// equal the number in the count file (missing: 0)
    Ratchet {
        /// Count file (default: nmax-assumptions at the workspace root)
        #[arg(long)]
        file: Option<PathBuf>,
        /// Passed on to `cargo test --workspace`, e.g. `--features x`
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        cargo_args: Vec<String>,
    },
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Check { root, manifest } => check(root, manifest),
        Command::Ratchet { file, cargo_args } => run_ratchet(file, &cargo_args),
    }
}

/// The ratchet's I/O: finds the count file, lists the tests, reads the
/// file; the core ([`rules`]) counts and judges.
fn run_ratchet(file: Option<PathBuf>, cargo_args: &[String]) -> ExitCode {
    match ratchet_verdict(file, cargo_args) {
        Ok(ok) => {
            println!("nmax ratchet: {ok}");
            ExitCode::SUCCESS
        }
        Err(problem) => {
            eprintln!("nmax ratchet: {problem}");
            ExitCode::FAILURE
        }
    }
}

fn ratchet_verdict(file: Option<PathBuf>, cargo_args: &[String]) -> Result<String, String> {
    let rust = Vocabulary::RUST;
    let file = match file {
        Some(f) => f,
        None => workspace_root()?.join(rules::COUNT_FILE),
    };
    let listing = std::process::Command::new("cargo")
        .args(["test", "--workspace"])
        .args(cargo_args)
        .args(["--", "--list", "--format", "terse"])
        .output()
        .map_err(|e| format!("cargo didn't start: {e}"))?;
    if !listing.status.success() {
        let errors = String::from_utf8_lossy(&listing.stderr);
        let lines: Vec<&str> = errors.lines().collect();
        for line in &lines[lines.len().saturating_sub(20)..] {
            eprintln!("{line}");
        }
        return Err(ratchet::CARGO_FAILED.to_owned());
    }
    let listing = String::from_utf8_lossy(&listing.stdout);
    let declared =
        rules::count(&ratchet::test_names(&listing), &rust).map_err(|p| p.message(&rust))?;
    let name = file.file_name().map_or_else(
        || file.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    let text = match std::fs::read_to_string(&file) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(e) => return Err(format!("{}: {e}", file.display())),
    };
    rules::judge(declared, &name, text.as_deref()).map_err(|p| p.message(&rust))
}

/// The directory of the workspace's root manifest, as cargo finds it from
/// the current directory.
fn workspace_root() -> Result<PathBuf, String> {
    let out = std::process::Command::new("cargo")
        .args(["locate-project", "--workspace", "--message-format", "plain"])
        .output()
        .map_err(|e| format!("cargo didn't start: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "cargo locate-project failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let manifest = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
    manifest
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| format!("no directory for {}", manifest.display()))
}

fn check(root: Option<PathBuf>, manifest: Option<PathBuf>) -> ExitCode {
    let root = resolve(&root.unwrap_or_else(|| PathBuf::from(".")));
    let manifest = manifest.unwrap_or_else(|| root.join(MANIFEST));
    let (problems, summary) = match check_repo(&root, &manifest) {
        Ok(report) => (report.problems, Some(report.summary)),
        Err(problem) => (vec![problem], None),
    };
    for problem in &problems {
        eprintln!("vendor-claims: {problem}");
    }
    if let Some(summary) = summary {
        println!("vendor-claims: {summary}");
    }
    if problems.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Absolute and with symlinks resolved where the path exists.
fn resolve(path: &Path) -> PathBuf {
    path.canonicalize()
        .or_else(|_| std::path::absolute(path))
        .unwrap_or_else(|_| path.to_path_buf())
}
