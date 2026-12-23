# pyo3's build script (cargo clippy, cargo test --workspace, maturin develop)
# builds against this interpreter, the one `py-venv` makes; an absolute path,
# so it is the same from any recipe's directory.
export PYO3_PYTHON := justfile_directory() / "bindings/python/.venv/bin/python"

[private]
default:
    @just --list

[doc("build the release binary")]
release:
    cargo build --release

[doc("run the Rust tests")]
test: py-venv
    cargo test --workspace

# The gate for this change: the suites scripts/gate-scope says it needs,
# judged from the merge base with origin/master to the working tree
# (untracked files included); docs only runs just the always-run checks.
# AGENTS.md, "CI and the gate's suites". NMAX_GATE_SCOPE replaces
# scripts/gate-scope (tests/gate_suites.rs), with a warning before the run
# and again at its end.
[doc("run the gate for the suites this change needs")]
check:
    #!/usr/bin/env bash
    set -euo pipefail
    if [[ -n ${NMAX_GATE_SCOPE:-} ]]; then
        warning="gate: WARNING: NMAX_GATE_SCOPE=$NMAX_GATE_SCOPE replaces scripts/gate-scope"
        echo "$warning" >&2
        trap 'echo "$warning" >&2' EXIT
    fi
    suites=$("${NMAX_GATE_SCOPE:-{{justfile_directory()}}/scripts/gate-scope}")
    just gate $suites

# The whole gate: every suite.
[doc("run the whole gate")]
check-all:
    just gate rust node python ruby

# The fast tier only: the slow steps are the `slow-*` recipes' (ADR 0008, fast local gate).
# The always-run checks, then each suite named (rust, node, python, ruby), in
# the whole gate's order; `always` (gate-scope's word for no suite but the
# always-run checks) adds nothing. Without the rust suite, the root crate's
# tests and the node and python crates' clippy and tests run on their own;
# with it, its workspace-wide clippy and tests cover them. A suite set
# already passed on this tree is skipped (scripts/gate-memo.sh, keyed by the
# suites; NMAX_GATE_FORCE=1 runs it anyway). NMAX_GATE_DRY_RUN=1 prints the
# plan and runs nothing. Each step, and each sub-step a suite recipe times,
# prints its time; a summary ends the run (scripts/gate-steps.sh).
[doc("run the always-run checks and the named suites")]
gate *suites:
    #!/usr/bin/env bash
    set -euo pipefail
    rust= node= python= ruby=
    for s in {{suites}}; do
        case $s in
        rust | node | python | ruby) printf -v "$s" 1 ;;
        always) ;;
        *)
            echo "gate: unknown suite $s (rust, node, python, ruby, always)" >&2
            exit 2
            ;;
        esac
    done
    names=
    plan=(gate-always)
    if [[ -n $rust ]]; then
        names="$names rust"
        plan+=(gate-rust)
    else
        plan+=(gate-repo-tests)
        [[ -z $node ]] || plan+=(gate-node-rust)
        [[ -z $python ]] || plan+=(gate-python-rust)
    fi
    [[ -z $node ]] || { names="$names node"; plan+=(ts-check); }
    [[ -z $python ]] || { names="$names python"; plan+=(py-check); }
    [[ -z $ruby ]] || { names="$names ruby"; plan+=(rb-check); }
    names=${names# }
    echo "gate: suites: ${names:-none}" >&2
    if [[ ${NMAX_GATE_DRY_RUN:-} == 1 ]]; then
        printf 'gate: just %s\n' "${plan[@]}" >&2
        exit 0
    fi
    source "{{justfile_directory()}}/scripts/gate-steps.sh"
    gate_memo_skipped() {
        for r in "${plan[@]}"; do gate_step_skip "$r" "gate memo"; done
        gate_steps_summary
    }
    source "{{justfile_directory()}}/scripts/gate-memo.sh" "gate always${names:+ $names}"
    for r in "${plan[@]}"; do
        echo "gate: just $r" >&2
        gate_step "$r" just "$r"
    done
    gate_memo_record
    gate_steps_summary

# Run by every gate: the format check (the root workspace's crates, the node
# and python bindings' included), committed conflict markers
# (scripts/conflict-check), every README a packaging file names present
# (scripts/readme-check), imports that climb two levels or more
# (scripts/imports-check), the workflow lint (scripts/actionlint) and every
# stated version agreeing (scripts/version-check).
[doc("run the always-run checks")]
gate-always:
    #!/usr/bin/env bash
    set -euo pipefail
    source "{{justfile_directory()}}/scripts/gate-steps.sh" gate-always
    gate_step fmt cargo fmt --all -- --check
    gate_step conflict-check scripts/conflict-check
    gate_step readme-check scripts/readme-check
    gate_step imports-check mise exec -- scripts/imports-check
    gate_step actionlint scripts/actionlint
    # The first `version = ` line of Cargo.toml is [workspace.package]'s.
    gate_step version-check mise exec -- scripts/version-check "$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)"
    gate_steps_summary

# The root crate's tests (tests/*.rs: the scripts', the repo-wide metadata's
# and the gate's own), for a gate without the rust suite.
[doc("run the root crate's tests")]
gate-repo-tests:
    cargo test -p nullius-maximus

# The node binding's crate (nmax-node), for a gate without the rust suite.
[doc("run clippy and the tests of the node binding's crate")]
gate-node-rust:
    #!/usr/bin/env bash
    set -euo pipefail
    source "{{justfile_directory()}}/scripts/gate-steps.sh" gate-node-rust
    gate_step clippy cargo clippy -p nmax-node --all-targets -- -D warnings
    gate_step clippy-local-network cargo clippy -p nmax-node --features local-network --all-targets -- -D warnings
    gate_step test cargo test -p nmax-node
    gate_steps_summary

# The python binding's crate (nmax-py), for a gate without the rust suite.
[doc("run clippy and the tests of the python binding's crate")]
gate-python-rust:
    #!/usr/bin/env bash
    set -euo pipefail
    source "{{justfile_directory()}}/scripts/gate-steps.sh" gate-python-rust
    gate_step py-venv just py-venv
    gate_step clippy cargo clippy -p nmax-py --all-targets -- -D warnings
    gate_step clippy-local-network cargo clippy -p nmax-py --features local-network --all-targets -- -D warnings
    gate_step test cargo test -p nmax-py
    gate_steps_summary

# The rust suite: clippy (with its feature sets) and tests over every crate
# in the workspace, deps-check, crate-files, the THIRD-PARTY-NOTICES check
# (scripts/notices) and the Rust assumption ratchet. The macros' negative
# cases and the Linux targets are slow-rust's.
[doc("run the rust suite")]
gate-rust:
    #!/usr/bin/env bash
    set -euo pipefail
    source "{{justfile_directory()}}/scripts/gate-steps.sh" gate-rust
    gate_step py-venv just py-venv
    gate_step clippy-workspace cargo clippy --workspace --all-targets -- -D warnings
    gate_step clippy-nmax cargo clippy -p nmax --all-targets -- -D warnings
    gate_step clippy-nmax-source cargo clippy -p nmax --features source --all-targets -- -D warnings
    gate_step clippy-nmax-real cargo clippy -p nmax --features real --all-targets -- -D warnings
    gate_step clippy-nmax-source-real cargo clippy -p nmax --features source,real --all-targets -- -D warnings
    gate_step clippy-node-local-network cargo clippy -p nmax-node --features local-network --all-targets -- -D warnings
    gate_step clippy-py-local-network cargo clippy -p nmax-py --features local-network --all-targets -- -D warnings
    gate_step test-workspace cargo test --workspace
    gate_step test-nmax cargo test -p nmax
    gate_step test-nmax-source cargo test -p nmax --features source
    gate_step test-nmax-real cargo test -p nmax --features real --test claims --test git --test async_bodies --test readme_example
    gate_step deps-check scripts/deps-check
    gate_step crate-files just crate-files
    # notices-check reads every target's crates offline; a cold cache holds the host's only.
    gate_step fetch cargo fetch --locked
    gate_step fetch-ruby bash -c 'cd bindings/ruby && cargo fetch --locked'
    gate_step notices mise exec -- scripts/notices
    gate_step ratchet cargo run -q --bin nmax -- ratchet --features nmax/source,nmax/real
    gate_steps_summary

# What the gate compiles into the target dirs CI's cargo cache holds
# (target/ and bindings/ruby/target/), built and not run, for
# .github/workflows/cache-warm.yml: the Rust recipes' clippy runs as they
# run them, their `cargo test`s with --no-run, the ratchet's binary, the node
# addon in release (build-addon.mjs's, and ts-fresh-check's napi build, which lands in
# target/release), the python extension in release, the ruby extension
# (compile.rb's `rake compile`, into bindings/ruby/target/remapped) and the
# ruby workspace's clippy. The Ruby test bundle (build-test-ext.rb) builds
# in bindings/ruby/tmp/, which the cache doesn't hold, so it skips that; the
# slow tier's builds are not the gate's, so it skips those too.
# tests/cache_warm_workflow.rs holds its lines to the gate recipes'.
[doc("build what the gate compiles, running none of it")]
cache-warm:
    #!/usr/bin/env bash
    set -euo pipefail
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    just py-venv
    cargo clippy --workspace --all-targets -- -D warnings
    cargo clippy -p nmax --all-targets -- -D warnings
    cargo clippy -p nmax --features source --all-targets -- -D warnings
    cargo clippy -p nmax --features real --all-targets -- -D warnings
    cargo clippy -p nmax --features source,real --all-targets -- -D warnings
    cargo clippy -p nmax-node --all-targets -- -D warnings
    cargo clippy -p nmax-node --features local-network --all-targets -- -D warnings
    cargo clippy -p nmax-py --all-targets -- -D warnings
    cargo clippy -p nmax-py --features local-network --all-targets -- -D warnings
    cargo test --workspace --no-run
    cargo test -p nmax --no-run
    cargo test -p nmax --features source --no-run
    cargo test -p nmax --features real --test claims --test git --test async_bodies --test readme_example --no-run
    cargo test -p nullius-maximus --no-run
    cargo test -p nmax-node --no-run
    cargo test -p nmax-py --no-run
    cargo build --bin nmax
    cd "{{justfile_directory()}}/bindings/node"
    mise exec -- bun install --frozen-lockfile --ignore-scripts
    mise exec -- node ../../scripts/build-addon.mjs
    mise exec -- node_modules/.bin/napi build --release --no-const-enum --no-dts-cache \
      --manifest-path Cargo.toml --package-json-path package.json \
      --output-dir "$tmp/napi" --dts binding.d.ts >&2
    cd "{{justfile_directory()}}/bindings/python"
    mise exec -- uv run --no-sync maturin develop --release --locked --features local-network
    cd "{{justfile_directory()}}/bindings/ruby"
    BUNDLE_FROZEN=true mise exec -- bundle install --quiet
    mise exec -- ruby scripts/compile.rb
    mise exec -- cargo clippy --locked --all-targets -- -D warnings
    mise exec -- cargo clippy --locked -p nmax --features local-network --all-targets -- -D warnings

# The TypeScript side: install from the lockfile, the release addon, types,
# the committed bindings/node/ts/dist and binding.d.ts fresh, the vitest suite
# under Node (under Bun it is slow-node's), the type-level negative cases
# (bindings/node/ts/negative, one tsc program), the red corpus
# (bindings/node/ts/red, each test run alone in a child vitest), the
# assumption ratchet on nmax's own TS assumptions (its own count file), and
# the package's file list. Every step runs through `mise exec`, so Node and
# Bun are mise.toml's (bindings/node/ts/tests/integration/toolchain.test.ts
# checks each suite's runtime).
[doc("run the TypeScript checks")]
[working-directory: 'bindings/node']
ts-check:
    #!/usr/bin/env bash
    set -euo pipefail
    source "{{justfile_directory()}}/scripts/gate-steps.sh" ts-check
    gate_step install mise exec -- bun install --frozen-lockfile --ignore-scripts
    gate_step addon mise exec -- node ../../scripts/build-addon.mjs
    gate_step tsc mise exec -- node_modules/.bin/tsc -p tsconfig.json
    gate_step fresh-check mise exec -- ../../scripts/ts-fresh-check
    gate_step vitest mise exec -- node_modules/.bin/vitest run
    gate_step negative mise exec -- node ../../scripts/ts-negative-check.mjs
    gate_step red mise exec -- node ../../scripts/ts-red-check.mjs
    gate_step ratchet mise exec -- node ts/dist/bin/nmax-ratchet.js --file ts/nmax-assumptions
    gate_step pack-check mise exec -- ../../scripts/pack-check
    gate_step npm-platform-check mise exec -- ../../scripts/npm-platform-check
    gate_steps_summary

# The Ruby side, from bindings/ruby/ with NMAX_REAL unset, every Ruby step
# through `mise exec --`: a frozen bundle install, the extension compiled for
# mise.toml's Ruby with build.json, the test bundle (the local-network
# feature), cargo fmt and clippy over bindings/ruby/'s own workspace (and with
# the feature), the two Cargo.locks agreeing, rspec (spec/claims and
# spec/test_bundle left out), the test bundle's specs in their own rspec
# (never in one process with the shipped bundle), the red corpus (each case
# alone in a child rspec), nmax's own claims and assumptions (spec/claims, in
# their own rspec) and the assumption ratchet over them, then rubocop. The
# other Rubies and the gem builds are slow-ruby's.
[doc("run the Ruby checks")]
rb-check:
    #!/usr/bin/env bash
    set -euo pipefail
    source "{{justfile_directory()}}/scripts/gate-steps.sh" rb-check
    unset NMAX_REAL
    cd bindings/ruby
    BUNDLE_FROZEN=true gate_step bundle-install mise exec -- bundle install --quiet
    gate_step compile mise exec -- ruby scripts/compile.rb
    gate_step test-ext mise exec -- bundle exec ruby scripts/build-test-ext.rb
    gate_step fmt mise exec -- cargo fmt --all -- --check
    gate_step clippy mise exec -- cargo clippy --locked --all-targets -- -D warnings
    gate_step clippy-local-network mise exec -- cargo clippy --locked -p nmax --features local-network --all-targets -- -D warnings
    gate_step lock-agree ../../scripts/lock-agree
    gate_step rspec mise exec -- bundle exec rspec
    gate_step rspec-test-bundle mise exec -- bundle exec rspec --tag test_bundle spec/test_bundle
    gate_step red mise exec -- bundle exec ruby scripts/red-check.rb
    gate_step rspec-claims mise exec -- bundle exec rspec spec/claims
    gate_step ratchet mise exec -- bundle exec exe/nmax-ratchet --file nmax-assumptions -- spec/claims
    gate_step rubocop mise exec -- bundle exec rubocop
    gate_steps_summary

# The slow tier (ADR 0008, fast local gate): what the fast gate leaves out, by suite, each
# recipe runnable alone on a fresh checkout and timed as the gate's are;
# `just slow` runs all four. Run on request, and weekly on GitHub
# (.github/workflows/slow-tiers.yml).
[doc("run every suite's slow tier")]
slow:
    #!/usr/bin/env bash
    set -euo pipefail
    source "{{justfile_directory()}}/scripts/gate-steps.sh"
    gate_step slow-rust just slow-rust
    gate_step slow-node just slow-node
    gate_step slow-python just slow-python
    gate_step slow-ruby just slow-ruby
    gate_steps_summary

# The rust suite's slow tier: the macros' compile-fail cases (`just
# negative`) and the Linux targets' check (`just linux-targets`, which needs
# both targets' standard libraries).
[doc("run the rust suite's slow tier")]
slow-rust:
    #!/usr/bin/env bash
    set -euo pipefail
    source "{{justfile_directory()}}/scripts/gate-steps.sh" slow-rust
    gate_step negative just negative
    gate_step linux-targets just linux-targets
    gate_steps_summary

# The node suite's slow tier: the vitest suite under Bun
# (vitest.bun.config.ts: the tests bindings/node/ts/tests/support/bun-exclusions.ts
# names are left out, each with its reason, and its reporter fails the run
# unless exactly those and the assumptions were skipped), after the install
# and the release addon it needs.
[doc("run the node suite's slow tier")]
[working-directory: 'bindings/node']
slow-node:
    #!/usr/bin/env bash
    set -euo pipefail
    source "{{justfile_directory()}}/scripts/gate-steps.sh" slow-node
    gate_step install mise exec -- bun install --frozen-lockfile --ignore-scripts
    gate_step addon mise exec -- node ../../scripts/build-addon.mjs
    gate_step vitest-bun mise exec -- bun --bun node_modules/vitest/vitest.mjs run --config vitest.bun.config.ts
    gate_steps_summary

# The python suite's slow tier: the whole Python suite, the `child` modules
# (child pytests, Pythons and builds) included, with branch coverage: the one
# run that sees every test, so pyproject's `fail_under` gates on all of them.
# It rebuilds the extension so it never tests a stale one.
[doc("run every Python test with coverage")]
[working-directory: 'bindings/python']
slow-python:
    #!/usr/bin/env bash
    set -euo pipefail
    source "{{justfile_directory()}}/scripts/gate-steps.sh" slow-python
    gate_step py-venv just py-venv
    gate_step maturin mise exec -- uv run --no-sync maturin develop --release --locked --features local-network
    gate_step pytest-cov mise exec -- uv run --no-sync pytest --cov --inline-snapshot=disable
    gate_steps_summary

# The ruby suite's slow tier, from bindings/ruby/ with NMAX_REAL unset:
# `ruby -wc` under Ruby 3.1.7 and the :pure specs under 3.1.7 and 4.0.9
# (both Rubies installed through mise), then the fallback gem and, on macOS,
# the arm64-darwin gem built for 3.3.5 into a temp dir, each with its file
# list and platform checked.
[doc("run the ruby suite's slow tier")]
slow-ruby:
    #!/usr/bin/env bash
    set -euo pipefail
    source "{{justfile_directory()}}/scripts/gate-steps.sh" slow-ruby
    unset NMAX_REAL
    cd bindings/ruby
    gate_step other-rubies mise exec -- ruby scripts/other_rubies.rb --syntax 3.1.7 --pure 3.1.7 --pure 4.0.9
    out=$(mktemp -d)
    trap 'rm -rf "$out"' EXIT
    # The fallback gem builds anywhere. The arm64-darwin gem builds natively on
    # macOS; the Linux gems build in rb-sys-dock's containers in the release
    # workflow, then scripts/repack-gem.rb.
    gate_step gem-fallback mise exec -- ruby scripts/build-gem.rb --fallback --out "$out"
    if [ "$(uname -s)" = Darwin ]; then
        gate_step gem-darwin mise exec -- ruby scripts/build-gem.rb --abis 3.3.5 --out "$out"
    fi
    gate_steps_summary

# The arm64-darwin gem (a bundle per Ruby in bindings/ruby/ruby-abis.txt) into
# bindings/ruby/pkg.
[doc("build the Ruby gem")]
gem-build:
    mise exec -- ruby bindings/ruby/scripts/build-gem.rb

# The consumer smoke (bindings/ruby/scripts/consumer_smoke.rb) against a gem
# built here for Ruby 3.3.5 into a temp dir; its source claim fetches tokio's
# quotes from GitHub.
[doc("install the gem in a throwaway project and use it")]
gem-smoke-local:
    mise exec -- bindings/ruby/scripts/gem-smoke-local

# The Python wrapper's venv (bindings/python/.venv, uv-managed Python 3.13.11
# from .python-version) with its locked dev tools, without nmax itself: pyo3's
# build script needs PYO3_PYTHON to exist before any cargo build of nmax-py.
[doc("set up the Python dev environment")]
[working-directory: 'bindings/python']
py-venv:
    mise exec -- uv sync --locked --no-install-project

# The Python side: the release extension with the test-only local-network
# feature (`--no-sync`, so uv doesn't reinstall nmax without it), ruff, mypy
# and basedpyright (both targeting 3.10), pytest in-process (`child`
# deselected, pytest-randomly's order), the type-level negative cases
# (negative/), the red corpus (red/, each case alone in a child pytest), then
# the assumption ratchet on nmax's own Python assumptions (tests/; its count
# file bindings/python/nmax-assumptions). The fast loop; the coverage gate is
# slow-python's. Every step through `mise exec`, so uv is mise.toml's.
[doc("run the fast Python checks")]
[working-directory: 'bindings/python']
py-check:
    #!/usr/bin/env bash
    set -euo pipefail
    source "{{justfile_directory()}}/scripts/gate-steps.sh" py-check
    gate_step py-venv just py-venv
    gate_step maturin mise exec -- uv run --no-sync maturin develop --release --locked --features local-network
    gate_step ruff-format mise exec -- uv run --no-sync ruff format --check
    gate_step ruff mise exec -- uv run --no-sync ruff check
    gate_step mypy mise exec -- uv run --no-sync mypy
    gate_step basedpyright mise exec -- uv run --no-sync basedpyright
    gate_step pytest mise exec -- uv run --no-sync pytest -m "not child" --inline-snapshot=disable
    gate_step negative mise exec -- uv run --no-sync python scripts/py-negative-check.py
    gate_step red mise exec -- uv run --no-sync python scripts/py-red-check.py
    gate_step ratchet mise exec -- uv run --no-sync nmax-ratchet --file nmax-assumptions
    gate_steps_summary

# nmax's own Python claims in tests/claims, the tokio source claim (network)
# and the install route's claim (SSH to GitHub, gh, network, minutes of cold
# compiling; HEAD must be on GitHub), under nmax-real-guard, which fails
# unless every listed nmax_real ran. `py-venv` uninstalls nmax
# (`--no-install-project`), so it builds the extension again first. Given
# paths (from bindings/python), runs only the claims there: the weekly
# workflow leaves out the install route's, which needs the user's SSH key.
[doc("run the Python real-tier claims")]
[working-directory: 'bindings/python']
py-real *claims="tests/claims": py-venv
    mise exec -- uv run --no-sync maturin develop --release --locked --features local-network
    mise exec -- uv run --no-sync nmax-real-guard -- {{claims}} -p no:randomly -rA

# nmax added at a pushed commit (a full sha or a prefix GitHub expands;
# default HEAD) into throwaway consumers, each with a fresh uv cache, on
# Python 3.13.11 and the latest uv-managed 3.10; then a toy claim's tiers and
# its red twin, the list-comprehension refusal, the ratchet, the guard, and
# the tokio source claim in the installed build. SSH to GitHub, gh, network,
# minutes of cold compiling. Never in `check`. The script needs only the
# standard library, so it runs outside nmax's venv (`--no-project`).
[doc("install nmax from git in throwaway Python projects and use it")]
[working-directory: 'bindings/python']
py-smoke rev="":
    mise exec -- uv run --no-project --python 3.13.11 python scripts/py-smoke.py {{rev}}

# Regenerates the committed bindings/node/ts/dist and
# bindings/node/ts/native/binding.d.ts from the sources.
[doc("rebuild the committed TypeScript output")]
[working-directory: 'bindings/node']
ts-build:
    #!/usr/bin/env bash
    set -euo pipefail
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    mise exec -- node_modules/.bin/napi build --release --no-const-enum --no-dts-cache \
      --manifest-path Cargo.toml --package-json-path package.json \
      --output-dir "$tmp" --dts binding.d.ts
    cp "$tmp/binding.d.ts" ts/native/binding.d.ts
    rm -rf ts/dist
    mise exec -- node_modules/.bin/tsc -p tsconfig.build.json

# nmax's own claims against the real systems: GitHub and real source claims
# (network), Cargo's docs (network), the git CLI (also in `check`: local),
# the package registries the release scripts ask (network, through Bun, so
# under `mise exec --`), GitHub's docs on dispatching a workflow
# (network) and mise's lockfile (scripts/mise-pinned's mise in temp
# projects: several hundred MB of downloads, about a minute; network);
# then nmax's TypeScript, Ruby and Python claims under
# nmax-real-guard, which fails unless every listed nmax_real ran. Fails if a
# test binary would run no real-tier test: each listing uses the run's own
# arguments and filter, captured, never piped. The TS run builds nothing: it
# uses the committed bindings/node/ts/dist and the addon the gate's ts-check
# (or `just real-deps`) last built. Given paths, py-real runs only the Python
# claims there (from bindings/python; default: all of tests/claims).
[doc("run nmax's own real-tier claims")]
real *py_claims="tests/claims":
    #!/usr/bin/env bash
    set -euo pipefail
    args=(-p nmax --features source,real)
    filter=::nmax_real
    for t in github cargo git registries github_actions mise; do
        listing=$(cargo test "${args[@]}" --test "$t" -- --list "$filter")
        n=$(grep -c '::nmax_real: test$' <<<"$listing" || true)
        [ "$n" -ge 1 ] || { echo "real: $t lists no real-tier test" >&2; exit 1; }
    done
    mise exec -- cargo test "${args[@]}" --test github --test cargo --test git --test registries \
        --test github_actions --test mise -- "$filter" --nocapture
    (cd bindings/node && mise exec -- node ts/dist/bin/nmax-real-guard.js -- --config vitest.real.config.ts)
    (cd bindings/ruby && mise exec -- bundle exec exe/nmax-real-guard -- spec/claims)
    just py-real {{py_claims}}

# What `just real` uses that a fresh checkout lacks, without running the
# gate: the node install and release addon (ts-check's first two steps), the
# ruby bundle and extension (rb-check's). py-real builds its own.
[doc("build what the real tier uses, running none of it")]
real-deps:
    cd bindings/node && mise exec -- bun install --frozen-lockfile --ignore-scripts
    cd bindings/node && mise exec -- node ../../scripts/build-addon.mjs
    cd bindings/ruby && BUNDLE_FROZEN=true mise exec -- bundle install --quiet
    cd bindings/ruby && mise exec -- ruby scripts/compile.rb

# Red claims and declarations that must not compile.
[doc("check the macros' compile-fail cases")]
negative:
    scripts/negative-check

# cargo check of the pure-Rust crates for x86_64 and aarch64 Linux (glibc):
# compiles, links nothing. Needs `rustup target add x86_64-unknown-linux-gnu
# aarch64-unknown-linux-gnu`.
[doc("check the Rust crates compile for Linux")]
linux-targets:
    scripts/linux-targets

# Builds and gates the Lean logic model, and checks the negative modules and
# the fixtures. Run on request, and weekly on GitHub with `mutants`
# (.github/workflows/slow-tiers.yml).
[doc("check the Lean model")]
spec:
    scripts/spec-check

# After a deliberate model change.
[doc("regenerate the Lean fixtures")]
fixtures:
    cd spec/lean && rm -rf fixtures && lake exe fixtures fixtures

# Each deliberate bug in the Lean model must falsify its theorem (slow).
[doc("run the Lean model's mutants")]
mutants:
    scripts/spec-mutants

[doc("check the Lean model and its mutants")]
spec-all: spec mutants

# Each published crate's .crate holds exactly its committed package-files.txt
# (the root crate's is ./package-files.txt).
[doc("check each published crate's file list")]
crate-files:
    #!/usr/bin/env bash
    set -euo pipefail
    for c in nmax-core nmax-html nmax-fetch nmax-source nmax-macros nmax; do
        scripts/crate-files-check "crates/$c/Cargo.toml" "crates/$c/package-files.txt"
    done
    scripts/crate-files-check Cargo.toml package-files.txt

# Regenerates every THIRD-PARTY-NOTICES with cargo-about (mise.toml), after a
# dependency changes; the gate's scripts/notices then checks them.
[doc("regenerate the THIRD-PARTY-NOTICES files")]
notices:
    mise exec -- scripts/notices --write

# Rewrites mise.lock from mise.toml with the workflows' mise (scripts/mise-lock,
# through scripts/mise-pinned), for the runners' platforms. Run after changing
# mise.toml; commit both.
[doc("regenerate mise.lock with the workflows' mise")]
mise-lock:
    scripts/mise-lock

[doc("format the code")]
fmt:
    cargo fmt --all

# Runs the whole gate first, then copies target/release/nmax to ~/.local/bin.
[doc("build and install the nmax binary")]
install: check-all release
    mkdir -p ~/.local/bin
    cp target/release/nmax ~/.local/bin/
    @echo "Installed ~/.local/bin/nmax"

# The 0.0.0 placeholders (docs/releasing.md, step 1), built into a temp dir
# and run through `cargo publish --dry-run` and `npm publish --dry-run`:
# nothing is uploaded. Needs network for crates.io's index.
[doc("dry-run the 0.0.0 placeholder publishes (crates.io, npm)")]
placeholders-dry-run:
    #!/usr/bin/env bash
    set -euo pipefail
    out=$(mktemp -d)
    trap 'rm -rf "$out"' EXIT
    mise exec -- scripts/release/placeholders build "$out"
    mise exec -- scripts/release/placeholders publish "$out" --dry-run

# Publishes the 0.0.0 placeholders for real (docs/releasing.md, step 1), with
# the credentials `cargo login` and `npm login` left. The user runs this, once,
# by hand; builders and CI never do (the script refuses under GitHub Actions).
[doc("publish the 0.0.0 placeholders: the user runs this, once")]
placeholders-publish:
    #!/usr/bin/env bash
    set -euo pipefail
    out=$(mktemp -d)
    trap 'rm -rf "$out"' EXIT
    mise exec -- scripts/release/placeholders build "$out"
    mise exec -- scripts/release/placeholders publish "$out"
