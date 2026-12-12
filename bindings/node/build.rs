//! The addon's link setup, and the package version and source commit
//! `version()` returns, compiled in from `scripts/build-addon.mjs`'s
//! environment (empty when built without it, as `cargo test` does).
//!
//! On macOS the linker names the dylib by its absolute output path
//! (LC_ID_DYLIB), a build-machine path the remap flags can't reach; the
//! install name is set to `@rpath/libnmax_node.dylib` instead. Node loads the
//! addon by path, so nothing reads it.

fn main() {
    napi_build::setup();
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-cdylib-link-arg=-Wl,-install_name,@rpath/libnmax_node.dylib");
    }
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
