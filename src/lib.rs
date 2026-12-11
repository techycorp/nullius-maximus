//! nullius-maximus: checks that every fake standing in for a third-party
//! system lists its claims, and that each claim names a vendor test that exists.

pub mod check;
pub mod manifest;
pub mod ratchet;
pub mod repo;
pub mod repr;
pub mod test_id;

use std::path::Path;

use check::Report;

/// File name of the claims manifest at a repo's root.
pub const MANIFEST: &str = "vendor-claims.toml";

/// Reads, parses and checks the manifest at `manifest_path` for the repo at `root`.
/// An error is a problem that stops the check before it can count anything.
pub fn check_repo(root: &Path, manifest_path: &Path) -> Result<Report, String> {
    let text = repo::read_manifest(manifest_path)?;
    let manifest =
        manifest::parse(&text).map_err(|e| format!("{}: {e}", manifest_path.display()))?;
    let facts = repo::gather(root, &manifest)?;
    Ok(check::check(&manifest, &facts))
}
