//! The addon's link setup, and the package version and source commit
//! `version()` returns, compiled in from `scripts/build-addon.mjs`'s
//! environment (empty when built without it, as `cargo test` does).

fn main() {
    napi_build::setup();
    for (from, to) in [
        ("NMAX_PACKAGE_VERSION", "NMAX_BUILD_VERSION"),
        ("NMAX_COMMIT", "NMAX_BUILD_COMMIT"),
    ] {
        println!("cargo:rerun-if-env-changed={from}");
        println!(
            "cargo:rustc-env={to}={}",
            std::env::var(from).unwrap_or_default()
        );
    }
}
