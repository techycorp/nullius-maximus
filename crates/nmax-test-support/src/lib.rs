//! What the crates' tests share: a local HTTP server (`server`) and the
//! repository's root (`repo_root`). A dev-dependency by path alone, with no
//! version, so cargo leaves it out of the manifests it publishes
//! (`scripts/version-check` holds that).

pub mod server;

use std::path::{Path, PathBuf};

/// The repository's root, two directories above this crate's.
pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("crates/nmax-test-support is two directories deep")
        .to_path_buf()
}
