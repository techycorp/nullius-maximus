//! The gem version and source commit `Nmax::Native.version` returns, compiled
//! in from the build scripts' environment (empty when built without it).

fn main() {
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
