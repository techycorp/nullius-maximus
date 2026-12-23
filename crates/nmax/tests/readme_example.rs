//! README.md's Rust example: its ```rust block is this file's text between
//! the two `readme example` marker lines, exactly (the last test checks it),
//! so the claim it declares runs here: its `nmax_fast` test in every
//! `cargo test`, its `nmax_real` with `--features real`.

// readme example: start
use nmax::{asserting, claim, stand_in};

pub enum Geo {
    Faithful,
    AlwaysZero,
    Down,
}

impl Geo {
    fn geocode(&self, address: &str) -> &'static str {
        match self {
            Geo::Down => panic!("connection refused"),
            Geo::AlwaysZero => "ZERO_RESULTS",
            Geo::Faithful if address == "nowhere" => "ZERO_RESULTS",
            Geo::Faithful => "OK",
        }
    }
}

nmax::interface! {
    GEO: Geo,
    about = "toy:geocoder",
    real = || Ok(Geo::Faithful),
    unreachable = || Geo::Down,
}

#[stand_in(GEO)]
fn faithful_geo() -> Geo {
    Geo::Faithful
}

#[stand_in(GEO)]
fn always_zero_geo() -> Geo {
    Geo::AlwaysZero
}

#[claim(GEO,
    statement = "a known address returns OK",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [faithful_geo],
    fails_if = [always_zero_geo])]
fn known_address(g: &Geo) {
    let status = g.geocode("1600 Amphitheatre Parkway");
    asserting(|| assert_eq!(status, "OK"));
}
// readme example: end

/// The text of each ```rust block in `markdown`.
fn rust_blocks(markdown: &str) -> Vec<&str> {
    markdown
        .split("\n```rust\n")
        .skip(1)
        .filter_map(|rest| rest.split_once("```\n").map(|(block, _)| block))
        .collect()
}

/// The text between this file's `readme example` marker lines.
fn marked_region(source: &str) -> &str {
    let (_, rest) = source
        .split_once("// readme example: start\n")
        .expect("no start marker");
    let (region, _) = rest
        .split_once("// readme example: end\n")
        .expect("no end marker");
    region
}

#[test]
fn the_readme_must_show_this_files_example_verbatim() {
    let readme = std::fs::read_to_string(nmax_test_support::repo_root().join("README.md"))
        .expect("read the repository's README.md");
    let blocks = rust_blocks(&readme);
    assert_eq!(blocks.len(), 1, "README.md must have one ```rust block");
    assert_eq!(
        blocks[0],
        marked_region(include_str!("readme_example.rs")),
        "README.md's ```rust block isn't this file's marked example"
    );
}
