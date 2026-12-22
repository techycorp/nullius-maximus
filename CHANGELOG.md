# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Removed

- Breaking: `nmax check` and the `vendor-claims.toml` manifest it read are removed; `nmax check` now fails as an unknown
  command (exit 2). Declare each claim in test code instead ([docs/migrating-from-vendor-claims.md](docs/migrating-from-vendor-claims.md));
  `nmax ratchet` is unchanged. A repository whose gate still calls `nmax check` must drop that step or stay on 0.6.1 or earlier.
- Breaking: the shims for the real tier's old name, `vendor`, are removed.
  `nmax::Tier::Vendor` (`nmax_core::Tier::Vendor`) and `nmax_core::verdict_vendor` are gone: use `Tier::Real` and `verdict_real_tier`. A crate enabling a `vendor` feature
  no longer fails to compile with a rename hint (and `nmax-allow-vendor` no longer means anything): name the feature
  `real`, or a stale `vendor` feature now builds with no real-tier tests.

### Fixed

- pytest: strict mode on `responses` fails closed when its check raises: the import and every later one are refused,
  where before a caller that swallowed the first error got an unchecked `responses`.
- TypeScript, Python, Ruby: a `version` that is neither a range, `any` nor `exact(...)` is refused with what was found
  (`not a float`), as the other shape refusals are, instead of the same text for any wrong shape.
- An empty `scope` on a source claim is refused with advice about the quoted pages, not the test's setup.

## [0.6.1] - 2026-12-21

### Fixed

- RubyGems: `techycorp-nmax` declares its rspec-core dependency (`>= 3.13, < 4`), so installing it installs
  rspec-core; before, a project without rspec got a load error from `require "nmax/rspec"`.

## [0.6.0] - 2026-12-13

### Added

- nmax: claims about the outside systems a test relies on, declared in test code and checked, with a Rust core and
  wrappers for Rust, TypeScript (vitest), Python (pytest) and Ruby (RSpec).
- npm: `@techycorp/nmax`'s native addon ships in one package per platform (`@techycorp/nmax-darwin-arm64`,
  `@techycorp/nmax-linux-arm64-gnu`, `@techycorp/nmax-linux-x64-gnu`), installed as its optional dependencies; install
  without `--omit=optional`.
- PyPI: `nmax` ships one stable-ABI (`abi3`) wheel per platform, for CPython 3.10 and later (not free-threaded
  builds).
- The npm addon, the PyPI wheels and the RubyGems gems carry no build-machine paths.
- Every artifact is built, checked and published by one GitHub Actions workflow, `.github/workflows/release.yml`, the
  npm packages through npm trusted publishing.
- Platform floors: the Linux npm addons and the Linux wheels need glibc 2.28 or later, the Linux gems glibc 2.31 or
  later, and every macOS artifact macOS 11.0 or later.
- RubyGems: `techycorp-nmax` ships one gem per platform (`arm64-darwin`, `x86_64-linux`, `aarch64-linux`) for Ruby 3.1
  to 4.0, and a platform-independent gem that installs anywhere else and says why on `require`.
