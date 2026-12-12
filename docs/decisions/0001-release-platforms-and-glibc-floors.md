# The 0.6.0 release platforms and glibc floors

## Context and Problem Statement

nmax 0.6.0 is the first release of native artifacts to npm, PyPI and RubyGems. Every Linux artifact needs a
[glibc floor](../glossary.md#glibc-floor), and the npm Linux addons' floor and build were open
([Q5](../open-questions.md#q5-the-npm-linux-addons-glibc-floor)). One platform, the aarch64-linux Ruby gem, depends on
an unproven compiler fix for the ring crate in rb-sys-dock's images
([Q4](../open-questions.md#q4-the-aarch64-linux-gem-if-its-ring-fix-fails)). Which platforms does 0.6.0 ship, at which
floors, and what happens if an unproven build fails? Decided 2026-12-12 by the user and the project director.

## Considered Options

* npm Linux addons: napi's cross build (`napi build --use-napi-cross`) at a glibc floor of 2.17
* npm Linux addons: the manylinux_2_28 image at a glibc floor of 2.28, as the Python wheels
* npm Linux addons: cargo-zigbuild
* npm Linux addons: a manylinux2014 container
* aarch64-linux gem, if its ring fix fails: release 0.6.0 without it
* aarch64-linux gem, if its ring fix fails: hold the release

## Decision Outcome

Chosen option: "napi's cross build at a glibc floor of 2.17" for the npm Linux addons, because it keeps older
distributions in reach, `@napi-rs/cli` is already a dev dependency, and the sibling project outpunch ships the same
build and floor check ([release.yml, L214-241](https://github.com/techycorp/outpunch/blob/6f4065d828687c805b752b15061f942be421fe09/.github/workflows/release.yml#L214-L241),
[check-glibc-floor.sh](https://github.com/techycorp/outpunch/blob/6f4065d828687c805b752b15061f942be421fe09/.github/scripts/check-glibc-floor.sh)).
If the first release dry run can't build ring under napi's cross build, or the 2.17 floor check fails, the addons move
to the manylinux_2_28 image at a floor of 2.28, without a new decision.

Chosen option: "release 0.6.0 without it" for the aarch64-linux gem if its ring fix fails in the dry run, because the
other artifacts don't wait on one platform. The gem is then dropped from `release/expected.txt` for 0.6.0, noted in
the CHANGELOG, and added by a follow-up. If it builds, all 18 artifacts ship.

The supported platforms are otherwise unchanged: darwin-arm64, linux-x64-gnu and linux-arm64-gnu for npm;
manylinux_2_28 x86_64 and aarch64, and macOS arm64, for PyPI; arm64-darwin, x86_64-linux and aarch64-linux, and the
fallback gem, for RubyGems.

### Consequences

* Good, because the npm addons run on end-of-life distributions (RHEL 7, Ubuntu 18.04), as long as the 2.17 build
  holds.
* Good, because no new build tool is added.
* Bad, because napi's cross build downloads a toolchain whose pinning is unverified, and its build of ring's C code is
  unproven.
* Bad, because the npm and PyPI Linux artifacts have two floors and two build images, unless the 2.28 fallback applies.
* Bad, because the 2.28 fallback, if taken, drops those end-of-life distributions from npm.
* Good, because one platform's build can't block the release.
* Bad, because if the aarch64-linux gem is dropped, ARM Linux Ruby users get the fallback gem's message until the
  follow-up ships.
