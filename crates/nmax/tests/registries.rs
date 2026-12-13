//! The registries' answers the release scripts read (P2's plan, 2.8), as
//! nmax claims: `scripts/release/registry-status`, `publish-if-missing` and
//! `wait-until-published` take 200 as published and 404 as missing, ask
//! RubyGems for an exact platform and PyPI for one file of a version, and
//! always send a User-Agent. The fast tier runs on stand-ins in `just check`;
//! the real tier asks the live registries in `just real`, through
//! `tests/registries/ask.ts`, which makes the request with the scripts' own
//! URL and GET (scripts/release/registry.ts, Bun's fetch).
//!
//! nmax's own packages aren't published yet, so each claim asks about one
//! pinned, long-published package of the registry, and about version
//! 999.0.0 of it, which none has.

use std::path::Path;
use std::process::Command;

use nmax::{asserting, claim, clause, stand_in};

/// Which User-Agent a request carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agent {
    /// The release scripts' own.
    Release,
    /// An empty header.
    Empty,
}

/// One request, as the scripts' `registry-status` arguments.
#[derive(Clone, Copy, Debug)]
pub struct Ask {
    registry: &'static str,
    name: &'static str,
    version: &'static str,
    key: Option<&'static str>,
    agent: Agent,
}

/// A registry's answer: the status and, for a PyPI 200, the file names the
/// version JSON lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    status: u16,
    files: Vec<String>,
}

pub struct Registries {
    ask: fn(Ask) -> Result<Answer, String>,
}

const fn ask(
    registry: &'static str,
    name: &'static str,
    version: &'static str,
    key: Option<&'static str>,
) -> Ask {
    Ask {
        registry,
        name,
        version,
        key,
        agent: Agent::Release,
    }
}

const SERDE: Ask = ask("crates", "serde", "1.0.230", None);
const SERDE_NONE: Ask = ask("crates", "serde", "999.0.0", None);
const SERDE_EMPTY_AGENT: Ask = Ask {
    agent: Agent::Empty,
    ..SERDE
};
const NOKOGIRI_GNU: Ask = ask("rubygems", "nokogiri", "1.18.8", Some("x86_64-linux-gnu"));
const NOKOGIRI_BARE: Ask = ask("rubygems", "nokogiri", "1.18.8", Some("x86_64-linux"));
const NOKOGIRI_RUBY: Ask = ask("rubygems", "nokogiri", "1.18.8", Some("ruby"));
const NOKOGIRI_NONE: Ask = ask("rubygems", "nokogiri", "999.0.0", Some("ruby"));
// Pushed for aarch64-linux, java, universal-darwin and x86_64-linux only, with
// no platform-independent gem (RubyGems' versions list, 2026-12-12).
const SORBET_RUBY: Ask = ask("rubygems", "sorbet-static", "0.6.13757", Some("ruby"));
const NAPI_CLI: Ask = ask("npm", "@napi-rs/cli", "3.12.0", None);
const NAPI_CLI_NONE: Ask = ask("npm", "@napi-rs/cli", "999.0.0", None);
// The file is any name; PyPI answers per version and the scripts look for it
// in the list.
const MATURIN: Ask = ask("pypi", "maturin", "1.9.0", Some("-"));
const MATURIN_NONE: Ask = ask("pypi", "maturin", "999.0.0", Some("-"));

const MATURIN_WHEEL: &str = "maturin-1.9.0-py3-none-macosx_10_12_x86_64.whl";

/// maturin 1.9.0's files, as PyPI listed them on 2026-12-12.
const MATURIN_FILES: [&str; 13] = [
    "maturin-1.9.0-py3-none-linux_armv6l.whl",
    "maturin-1.9.0-py3-none-macosx_10_12_x86_64.macosx_11_0_arm64.macosx_10_12_universal2.whl",
    "maturin-1.9.0-py3-none-macosx_10_12_x86_64.whl",
    "maturin-1.9.0-py3-none-manylinux_2_12_i686.manylinux2010_i686.musllinux_1_1_i686.whl",
    "maturin-1.9.0-py3-none-manylinux_2_12_x86_64.manylinux2010_x86_64.musllinux_1_1_x86_64.whl",
    "maturin-1.9.0-py3-none-manylinux_2_17_aarch64.manylinux2014_aarch64.musllinux_1_1_aarch64.whl",
    "maturin-1.9.0-py3-none-manylinux_2_17_armv7l.manylinux2014_armv7l.musllinux_1_1_armv7l.whl",
    "maturin-1.9.0-py3-none-manylinux_2_17_ppc64le.manylinux2014_ppc64le.musllinux_1_1_ppc64le.whl",
    "maturin-1.9.0-py3-none-manylinux_2_17_s390x.manylinux2014_s390x.whl",
    "maturin-1.9.0-py3-none-win32.whl",
    "maturin-1.9.0-py3-none-win_amd64.whl",
    "maturin-1.9.0-py3-none-win_arm64.whl",
    "maturin-1.9.0.tar.gz",
];

/// The live registries, each request made by `ask.ts` under Bun.
fn real_ask(a: Ask) -> Result<Answer, String> {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/registries/ask.ts");
    let mut cmd = Command::new("bun");
    cmd.arg(script).args([a.registry, a.name, a.version]);
    if let Some(key) = a.key {
        cmd.arg(key);
    }
    if a.agent == Agent::Empty {
        cmd.arg("--empty-user-agent");
    }
    let out = cmd
        .output()
        .map_err(|e| format!("can't run bun (mise.toml pins it; run under `mise exec --`): {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_owned());
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut lines = stdout.lines();
    let status = lines
        .next()
        .and_then(|l| l.parse().ok())
        .ok_or_else(|| format!("ask.ts printed no status: {stdout:?}"))?;
    Ok(Answer {
        status,
        files: lines.map(str::to_owned).collect(),
    })
}

nmax::assumption!(
    bun_fetch_honours_the_proxy_variables,
    about = "bun",
    statement = "Bun's fetch sends its requests through the proxy HTTPS_PROXY or HTTP_PROXY names, when one is set",
    context = "the real tier reached the registries from a sandbox whose only way out is that proxy (Bun 1.4.4, macOS, 2026-12-12); not tested, and the release workflow's runner sets no proxy"
);

nmax::assumption!(
    rubygems_without_a_platform_answers_a_platform_gem,
    about = "registries",
    statement = "RubyGems' v2 version endpoint asked with no ?platform= answers 200 with one of the version's platform gems, not its platform-independent one",
    context = "seen once with nokogiri 1.18.8, which answered with its x86_64-linux-musl gem (2026-12-12); why scripts/release/registry.ts always sends ?platform="
);

// The digest fields scripts/release/verify-served compares with the built
// artifacts' (P2's plan, 2.8). None is tested yet: release.yml's
// verify-published fetches the registries' documents, and runs only after a
// real tag's publish jobs.

nmax::assumption!(
    rubygems_version_sha_is_the_gems_sha256,
    about = "registries",
    statement = "RubyGems' versions JSON (/api/v1/versions/<gem>.json) gives each version and platform a sha, the SHA-256 of that .gem file in lowercase hex",
    context = "documented by example only: guides.rubygems.org/rubygems-org-api shows \"sha\" with 64 hex digits on each version, and no prose names the algorithm or what it covers (fetched 2026-12-12); relied on by scripts/release/verify-served"
);

nmax::assumption!(
    crates_io_version_checksum_is_the_crates_sha256,
    about = "registries",
    statement = "crates.io's version JSON (/api/v1/crates/<name>/<version>) has version.checksum, the SHA-256 of the .crate file in lowercase hex",
    context = "the API is undocumented; Cargo's registry index documents its own field at doc.rust-lang.org/cargo/reference/registry-index.html: \"A SHA256 checksum of the `.crate` file.\" (fetched 2026-12-12), and that crates.io's version.checksum is the same value is not checked; relied on by scripts/release/verify-served"
);

nmax::assumption!(
    pypi_file_digest_is_the_files_sha256,
    about = "registries",
    statement = "PyPI's version JSON (/pypi/<project>/<version>/json) lists each file in urls[] with digests.sha256, the SHA-256 of that file in lowercase hex",
    context = "docs.pypi.org/api/json/ says releases include \"the release name, URL, and hash digests for MD5, SHA256, and BLAKE2b-256\", and its example shows urls[].digests.sha256 (fetched 2026-12-12); that the digest covers the file's bytes is not stated; relied on by scripts/release/verify-served"
);

nmax::assumption!(
    npm_dist_integrity_is_the_tarballs_sha512,
    about = "registries",
    statement = "npm's version document gives dist.integrity as sha512-<base64>, the SHA-512 of the tarball as published, byte for byte the file npm pack wrote",
    context = "P2's plan A17. github.com/npm/registry, docs/responses/package-metadata.md: \"`integrity`: since Apr 2017, string in the format `<hashAlgorithm>-<base64-hash>`\" (fetched 2026-12-12); neither sha512 nor that the registry keeps the uploaded bytes is documented there; relied on by scripts/release/verify-served"
);

fn refused(_: Ask) -> Result<Answer, String> {
    Err("connection refused".to_owned())
}

nmax::interface! {
    REGISTRIES: Registries,
    about = "registries",
    real = || Ok(Registries { ask: real_ask }),
    unreachable = || Registries { ask: refused },
}

fn status(status: u16) -> Result<Answer, String> {
    Ok(Answer {
        status,
        files: Vec::new(),
    })
}

fn listing(files: &[&str]) -> Result<Answer, String> {
    Ok(Answer {
        status: 200,
        files: files.iter().map(|f| (*f).to_owned()).collect(),
    })
}

fn is(a: Ask, b: Ask) -> bool {
    (a.registry, a.name, a.version, a.key, a.agent)
        == (b.registry, b.name, b.version, b.key, b.agent)
}

/// What each registry answered on 2026-12-12; anything not listed, 404.
fn observed(a: Ask) -> Result<Answer, String> {
    if is(a, SERDE) || is(a, NOKOGIRI_GNU) || is(a, NOKOGIRI_RUBY) || is(a, NAPI_CLI) {
        status(200)
    } else if is(a, SERDE_EMPTY_AGENT) {
        status(403)
    } else if is(a, MATURIN) {
        listing(&MATURIN_FILES)
    } else {
        status(404)
    }
}

fn crates_404_everywhere(a: Ask) -> Result<Answer, String> {
    if a.registry == "crates" && a.agent == Agent::Release {
        status(404)
    } else {
        observed(a)
    }
}

fn crates_200_for_any_version(a: Ask) -> Result<Answer, String> {
    if a.registry == "crates" && a.agent == Agent::Release {
        status(200)
    } else {
        observed(a)
    }
}

fn crates_take_an_empty_agent(a: Ask) -> Result<Answer, String> {
    if is(a, SERDE_EMPTY_AGENT) {
        status(200)
    } else {
        observed(a)
    }
}

fn rubygems_404_for_the_pushed_platform(a: Ask) -> Result<Answer, String> {
    if is(a, NOKOGIRI_GNU) {
        status(404)
    } else {
        observed(a)
    }
}

/// The world publish-if-missing must not meet: a version answers for any
/// platform, so a platform gem never pushed would read as published.
fn rubygems_ignore_the_platform(a: Ask) -> Result<Answer, String> {
    if is(a, NOKOGIRI_BARE) {
        status(200)
    } else {
        observed(a)
    }
}

fn rubygems_know_no_ruby_platform(a: Ask) -> Result<Answer, String> {
    if is(a, NOKOGIRI_RUBY) {
        status(404)
    } else {
        observed(a)
    }
}

/// ?platform=ruby falls back to some platform gem when the version has no
/// platform-independent one, so a fallback gem never pushed would read as
/// published.
fn rubygems_take_ruby_for_any_platform(a: Ask) -> Result<Answer, String> {
    if is(a, SORBET_RUBY) {
        status(200)
    } else {
        observed(a)
    }
}

fn rubygems_200_for_any_version(a: Ask) -> Result<Answer, String> {
    if is(a, NOKOGIRI_NONE) {
        status(200)
    } else {
        observed(a)
    }
}

/// The registry doesn't read `%2f` as a scoped name's slash.
fn npm_404_for_an_encoded_slash(a: Ask) -> Result<Answer, String> {
    if a.registry == "npm" {
        status(404)
    } else {
        observed(a)
    }
}

fn npm_200_for_any_version(a: Ask) -> Result<Answer, String> {
    if is(a, NAPI_CLI_NONE) {
        status(200)
    } else {
        observed(a)
    }
}

/// The version answers once its first file is up, listing only that one.
fn pypi_list_one_file(a: Ask) -> Result<Answer, String> {
    if is(a, MATURIN) {
        listing(&[MATURIN_WHEEL])
    } else {
        observed(a)
    }
}

fn pypi_200_for_any_version(a: Ask) -> Result<Answer, String> {
    if is(a, MATURIN_NONE) {
        listing(&[])
    } else {
        observed(a)
    }
}

macro_rules! world {
    ($($name:ident => $answer:ident),* $(,)?) => {
        $(
            #[stand_in(REGISTRIES)]
            fn $name() -> Registries {
                Registries { ask: $answer }
            }
        )*
    };
}

world! {
    registries_as_observed => observed,
    crates_answer_404_everywhere => crates_404_everywhere,
    crates_answer_200_for_any_version => crates_200_for_any_version,
    crates_accept_an_empty_user_agent => crates_take_an_empty_agent,
    rubygems_answer_404_for_the_pushed_platform => rubygems_404_for_the_pushed_platform,
    rubygems_answer_for_any_platform => rubygems_ignore_the_platform,
    rubygems_answer_404_for_ruby => rubygems_know_no_ruby_platform,
    rubygems_answer_ruby_with_a_platform_gem => rubygems_take_ruby_for_any_platform,
    rubygems_answer_200_for_any_version => rubygems_200_for_any_version,
    npm_answers_404_for_an_encoded_slash => npm_404_for_an_encoded_slash,
    npm_answers_200_for_any_version => npm_200_for_any_version,
    pypi_lists_one_file => pypi_list_one_file,
    pypi_answers_200_for_any_version => pypi_200_for_any_version,
}

fn answer(r: &Registries, a: Ask) -> Answer {
    (r.ask)(a).expect("an answer")
}

#[claim(REGISTRIES,
    clauses = [
        PUBLISHED = "crates.io's version endpoint answers 200 for a published crate version (serde 1.0.230)",
        UNPUBLISHED = "it answers 404 for a version never published (serde 999.0.0)",
    ],
    scope = "one long-published package per registry and version 999.0.0 of it, asked on the live registry with the release scripts' URL and GET (scripts/release/registry.ts under Bun 1.4.4, with its User-Agent); nmax's own packages, not yet published, are taken to answer alike",
    version = any,
    control = none,
    faithful = [registries_as_observed],
    fails_if = [PUBLISHED: [crates_answer_404_everywhere], UNPUBLISHED: [crates_answer_200_for_any_version]])]
fn crates_io_answers_by_version(r: &Registries) {
    let published = answer(r, SERDE);
    let unpublished = answer(r, SERDE_NONE);
    clause(PUBLISHED, || assert_eq!(published.status, 200));
    clause(UNPUBLISHED, || assert_eq!(unpublished.status, 404));
}

/// Why every request carries a User-Agent. The control shows the same
/// request with the scripts' User-Agent answered.
#[claim(REGISTRIES,
    statement = "crates.io answers 403 to a GET of a published crate version (serde 1.0.230) whose User-Agent header is empty",
    scope = "one long-published package per registry and version 999.0.0 of it, asked on the live registry with the release scripts' URL and GET (scripts/release/registry.ts under Bun 1.4.4, with its User-Agent); nmax's own packages, not yet published, are taken to answer alike",
    version = any,
    control = crates_io_answers_by_version,
    faithful = [registries_as_observed],
    fails_if = [crates_accept_an_empty_user_agent])]
fn crates_io_refuses_an_empty_user_agent(r: &Registries) {
    let refused = answer(r, SERDE_EMPTY_AGENT);
    asserting(|| assert_eq!(refused.status, 403));
}

#[claim(REGISTRIES,
    clauses = [
        PUSHED = "RubyGems' v2 version endpoint answers 200 for ?platform= naming a platform the version was pushed for (nokogiri 1.18.8, x86_64-linux-gnu)",
        EXACT = "it answers 404 for a platform the version wasn't pushed for, even one a pushed platform's name extends (x86_64-linux)",
        RUBY = "it answers 200 for ?platform=ruby when the version has a platform-independent gem",
        NO_RUBY = "it answers 404 for ?platform=ruby on a version pushed only as platform gems (sorbet-static 0.6.13757)",
        UNPUBLISHED = "it answers 404 for a version never published (nokogiri 999.0.0, platform ruby)",
    ],
    scope = "two long-published gems (nokogiri, and sorbet-static for a version with only platform gems) and version 999.0.0 of nokogiri, asked on the live registry with the release scripts' URL and GET (scripts/release/registry.ts under Bun 1.4.4, with its User-Agent); nmax's own packages, not yet published, are taken to answer alike",
    version = any,
    control = none,
    faithful = [registries_as_observed],
    fails_if = [
        PUSHED: [rubygems_answer_404_for_the_pushed_platform],
        EXACT: [rubygems_answer_for_any_platform],
        RUBY: [rubygems_answer_404_for_ruby],
        NO_RUBY: [rubygems_answer_ruby_with_a_platform_gem],
        UNPUBLISHED: [rubygems_answer_200_for_any_version],
    ])]
fn rubygems_matches_the_platform_exactly(r: &Registries) {
    let pushed = answer(r, NOKOGIRI_GNU);
    let bare = answer(r, NOKOGIRI_BARE);
    let ruby = answer(r, NOKOGIRI_RUBY);
    let platforms_only = answer(r, SORBET_RUBY);
    let unpublished = answer(r, NOKOGIRI_NONE);
    clause(PUSHED, || assert_eq!(pushed.status, 200));
    clause(EXACT, || assert_eq!(bare.status, 404));
    clause(RUBY, || assert_eq!(ruby.status, 200));
    clause(NO_RUBY, || assert_eq!(platforms_only.status, 404));
    clause(UNPUBLISHED, || assert_eq!(unpublished.status, 404));
}

#[claim(REGISTRIES,
    clauses = [
        PUBLISHED = "the npm registry answers 200 for a published version of a scoped package requested as /@scope%2fname/<version> (@napi-rs/cli 3.12.0)",
        UNPUBLISHED = "it answers 404 for a version never published (@napi-rs/cli 999.0.0)",
    ],
    scope = "one long-published package per registry and version 999.0.0 of it, asked on the live registry with the release scripts' URL and GET (scripts/release/registry.ts under Bun 1.4.4, with its User-Agent); nmax's own packages, not yet published, are taken to answer alike",
    version = any,
    control = none,
    faithful = [registries_as_observed],
    fails_if = [PUBLISHED: [npm_answers_404_for_an_encoded_slash], UNPUBLISHED: [npm_answers_200_for_any_version]])]
fn npm_answers_a_scoped_version_by_its_encoded_name(r: &Registries) {
    let published = answer(r, NAPI_CLI);
    let unpublished = answer(r, NAPI_CLI_NONE);
    clause(PUBLISHED, || assert_eq!(published.status, 200));
    clause(UNPUBLISHED, || assert_eq!(unpublished.status, 404));
}

#[claim(REGISTRIES,
    clauses = [
        LISTED = "PyPI's version JSON answers 200 for a published version and lists every file of it in urls[].filename (maturin 1.9.0's 13 files)",
        UNPUBLISHED = "it answers 404 for a version never published (maturin 999.0.0)",
    ],
    scope = "one long-published package per registry and version 999.0.0 of it, asked on the live registry with the release scripts' URL and GET (scripts/release/registry.ts under Bun 1.4.4, with its User-Agent); nmax's own packages, not yet published, are taken to answer alike",
    version = any,
    control = none,
    faithful = [registries_as_observed],
    fails_if = [LISTED: [pypi_lists_one_file], UNPUBLISHED: [pypi_answers_200_for_any_version]])]
fn pypi_lists_each_file_of_a_version(r: &Registries) {
    let published = answer(r, MATURIN);
    let unpublished = answer(r, MATURIN_NONE);
    clause(LISTED, || {
        assert_eq!(published.status, 200);
        let mut files = published.files.clone();
        files.sort();
        assert_eq!(files, MATURIN_FILES);
    });
    clause(UNPUBLISHED, || assert_eq!(unpublished.status, 404));
}
