//! The MIT license (the archive's going-public plan, "LICENSE and
//! metadata"): the root `LICENSE` and its byte-equal copy for the gem, and the
//! license and authors of every package in both Cargo workspaces, the root
//! one and `bindings/ruby/`'s. Each spawn is bounded by `common::output_within`.

mod common;

use std::path::Path;
use std::process::Command;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// `(name, license, authors)` for each package of the workspace at `dir`.
fn packages(dir: &Path) -> Vec<(String, serde_json::Value, serde_json::Value)> {
    let out = common::output_within(
        Command::new("cargo")
            .args([
                "metadata",
                "--no-deps",
                "--format-version",
                "1",
                "--offline",
            ])
            .current_dir(dir),
    );
    assert!(
        out.status.success(),
        "cargo metadata in {}: {}",
        dir.display(),
        common::text(&out)
    );
    let meta: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let list = meta["packages"]
        .as_array()
        .expect("cargo metadata has packages");
    list.iter()
        .map(|p| {
            (
                p["name"].as_str().unwrap().to_owned(),
                p["license"].clone(),
                p["authors"].clone(),
            )
        })
        .collect()
}

#[test]
fn every_package_of_both_workspaces_is_mit_by_techycorp() {
    for (dir, count) in [
        (root().to_path_buf(), 10),
        (root().join("bindings/ruby"), 2),
    ] {
        let found = packages(&dir);
        assert_eq!(
            found.len(),
            count,
            "packages in {}: {found:?}",
            dir.display()
        );
        for (name, license, authors) in found {
            assert_eq!(license, serde_json::json!("MIT"), "{name}'s license");
            assert_eq!(
                authors,
                serde_json::json!(["TechyCorp"]),
                "{name}'s authors"
            );
        }
    }
}

/// The MIT License's text, with TechyCorp as the holder.
const MIT: &str = "MIT License\n\
\n\
Copyright (c) 2026 TechyCorp\n\
\n\
Permission is hereby granted, free of charge, to any person obtaining a copy\n\
of this software and associated documentation files (the \"Software\"), to deal\n\
in the Software without restriction, including without limitation the rights\n\
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell\n\
copies of the Software, and to permit persons to whom the Software is\n\
furnished to do so, subject to the following conditions:\n\
\n\
The above copyright notice and this permission notice shall be included in all\n\
copies or substantial portions of the Software.\n\
\n\
THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR\n\
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,\n\
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE\n\
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER\n\
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,\n\
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE\n\
SOFTWARE.\n\
";

#[test]
fn the_license_is_mit_held_by_techycorp_and_each_packages_copy_is_the_same_bytes() {
    let license = root().join("LICENSE");
    assert!(license.is_file(), "no LICENSE at the root");
    let text = std::fs::read(&license).unwrap();
    assert_eq!(
        String::from_utf8_lossy(&text),
        MIT,
        "LICENSE isn't the MIT text held by TechyCorp"
    );
    // The gem's, the npm package's and each published crate's copies: each
    // package ships the LICENSE at its own root.
    for copy in [
        "bindings/ruby/LICENSE",
        "bindings/node/LICENSE",
        "bindings/python/LICENSE",
        "bindings/node/npm/darwin-arm64/LICENSE",
        "bindings/node/npm/linux-arm64-gnu/LICENSE",
        "bindings/node/npm/linux-x64-gnu/LICENSE",
        "crates/nmax-core/LICENSE",
        "crates/nmax-html/LICENSE",
        "crates/nmax-fetch/LICENSE",
        "crates/nmax-source/LICENSE",
        "crates/nmax-macros/LICENSE",
        "crates/nmax/LICENSE",
    ] {
        let at = root().join(copy);
        assert!(at.is_file(), "no {copy}");
        assert_eq!(
            std::fs::read(&at).unwrap(),
            text,
            "{copy} differs from LICENSE"
        );
    }
}
