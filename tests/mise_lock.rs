//! `mise.lock` against `mise.toml` (AGENTS.md, "Commands"): every tool
//! mise.toml pins is locked exactly once, at its pin, with a sha256-checked
//! URL for each runner platform, nothing else is locked, and the file is in
//! the format mise 2026.11.14 reads. `just mise-lock` writes it; this test
//! is the drift check, since `mise lock --check` passes a lock that still
//! holds a removed tool (docs/releasing.md, Assumptions). Whether every
//! entry satisfies mise's own rules on each platform is shown by CI's
//! `mise install --locked` on all three runners and the release dry run.
//!
//! Source claim, mise at 383f858914918dc951bb052734f8f0b995756388
//! (v2026.11.14), src/lockfile.rs: "pub const CURRENT_LOCKFILE_VERSION: u32
//! = 4;", and a newer file is refused with "unsupported lockfile version
//! {lockfile_version}; this mise supports up to version
//! {CURRENT_LOCKFILE_VERSION}".

use std::collections::BTreeMap;
use std::path::Path;

/// The platforms CI and the release install on: the three runners (and the
/// manylinux_2_28 containers, glibc Linux) and the dev Mac.
const PLATFORMS: [&str; 3] = ["linux-x64", "linux-arm64", "macos-arm64"];

fn read(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(name);
    assert!(
        path.is_file(),
        "no {name} (`just mise-lock` writes mise.lock)"
    );
    std::fs::read_to_string(path).unwrap()
}

/// mise.toml's `[tools]`: each tool and the version it pins.
fn pins() -> BTreeMap<String, String> {
    let config: toml::Table = toml::from_str(&read("mise.toml")).unwrap();
    let tools = config["tools"].as_table().expect("a [tools] table");
    let pins: BTreeMap<String, String> = tools
        .iter()
        .map(|(tool, v)| {
            let v = v
                .as_str()
                .unwrap_or_else(|| panic!("{tool}: not a version string"));
            (tool.clone(), v.to_owned())
        })
        .collect();
    assert!(!pins.is_empty(), "mise.toml pins no tool");
    pins
}

fn lock() -> toml::Table {
    toml::from_str(&read("mise.lock")).unwrap()
}

/// mise.lock's `[[tools.<name>]]` entries, by tool.
fn entries(lock: &toml::Table) -> BTreeMap<String, Vec<toml::Table>> {
    let tools = lock
        .get("tools")
        .and_then(toml::Value::as_table)
        .expect("a tools table");
    tools
        .iter()
        .map(|(tool, list)| {
            let list = list
                .as_array()
                .unwrap_or_else(|| panic!("{tool}: not a list of entries"));
            let tables = list
                .iter()
                .map(|e| {
                    e.as_table()
                        .unwrap_or_else(|| panic!("{tool}: an entry that isn't a table"))
                        .clone()
                })
                .collect();
            (tool.clone(), tables)
        })
        .collect()
}

#[test]
fn every_mise_toml_tool_is_locked_once_at_its_pin() {
    let lock = lock();
    let entries = entries(&lock);
    for (tool, version) in pins() {
        let found = entries
            .get(&tool)
            .unwrap_or_else(|| panic!("{tool} isn't locked"));
        assert_eq!(found.len(), 1, "{tool}: {} entries", found.len());
        assert_eq!(
            found[0].get("version").and_then(toml::Value::as_str),
            Some(version.as_str()),
            "{tool}"
        );
    }
}

#[test]
fn nothing_is_locked_that_mise_toml_does_not_pin() {
    let lock = lock();
    let locked: Vec<String> = entries(&lock).into_keys().collect();
    let pinned: Vec<String> = pins().into_keys().collect();
    assert_eq!(locked, pinned);
}

/// Every platform an entry locks, the runners' and the variants mise adds
/// (musl, baseline), has an https URL and a sha256; the runners' three are
/// all there.
#[test]
fn every_locked_platform_has_a_sha256_url_and_each_runner_is_there() {
    let lock = lock();
    let entries = entries(&lock);
    assert!(!entries.is_empty());
    for (tool, list) in &entries {
        for entry in list {
            let platforms: BTreeMap<&str, &toml::Table> = entry
                .iter()
                .filter_map(|(key, value)| {
                    let platform = key.strip_prefix("platforms.")?;
                    let table = value
                        .as_table()
                        .unwrap_or_else(|| panic!("{tool} {platform}: not a table"));
                    Some((platform, table))
                })
                .collect();
            for platform in PLATFORMS {
                assert!(
                    platforms.contains_key(platform),
                    "{tool}: no {platform} entry"
                );
            }
            for (platform, p) in platforms {
                let url = p.get("url").and_then(toml::Value::as_str);
                assert!(
                    url.is_some_and(|u| u.starts_with("https://")),
                    "{tool} {platform}: url {url:?}"
                );
                let sum = p
                    .get("checksum")
                    .and_then(toml::Value::as_str)
                    .unwrap_or_else(|| panic!("{tool} {platform}: no checksum"));
                let hex = sum.strip_prefix("sha256:").unwrap_or("");
                assert!(
                    hex.len() == 64 && hex.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')),
                    "{tool} {platform}: checksum {sum:?}"
                );
            }
        }
    }
}

#[test]
fn the_lock_is_in_the_format_the_pinned_mise_reads() {
    assert_eq!(
        lock()
            .get("lockfile_version")
            .and_then(toml::Value::as_integer),
        Some(4)
    );
}
