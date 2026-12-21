# nmax in Python

How to use the `nmax` package with pytest. The example is in the [README](../README.md#python); what nmax does,
precisely, is in [product.md](product.md). The package's own README is
[bindings/python/README.md](../bindings/python/README.md).

The `@nmax.claim` decorator, `nmax.source` and `nmax.assumption` declare claims, source claims and assumptions at a
test module's top level.

## Install

`nmax` is on PyPI since 0.6.0 (2026-12-13), as three abi3 wheels: manylinux_2_28 x86_64, manylinux_2_28 aarch64 and
macOS arm64. There is no source distribution, so no other platform installs it from PyPI.

```sh
pip install nmax
```

or `uv add --dev nmax`.

pytest loads nmax's plugin through the package's `pytest11` entry point. The console scripts `nmax-ratchet` and
`nmax-real-guard` come with the package.

### From a commit

To take an unreleased commit instead, a consumer adds a uv git dependency over SSH, pinned to it, and maturin
compiles the Rust on install:

```sh
uv add --dev "nmax @ git+ssh://git@github.com/techycorp/nullius-maximus.git@<sha>#subdirectory=bindings/python"
```

`<sha>` is a full commit SHA, never a branch or tag. With an exact commit, uv refuses a lock whose commit differs from
it; with a branch, `uv sync --locked` installs whatever commit the lock holds (observed with uv 0.12.24:
the archive's uv-git-lock-observations notes). The install route itself is a tested real-tier claim.

Prerequisites:

- rustup's Rust toolchain. A build from the repository uses the repository's pinned Rust, 1.99.1; rustup installs it
  if missing (not yet observed).
- Xcode's command-line tools.
- An SSH key with access to `techycorp/nullius-maximus`. A CI without that key can't install it (outpunch's CI can't,
  so its pilot branch stayed local).
- Network to crates.io, PyPI and GitHub at install.

The first install compiles the crate in release: 26 s in outpunch's consumer check, with uv's cache warm for crates
(nmax at b74951c, 2026-12-10; PY1's skeleton took 9 s). uv caches the build per commit.

## Supported Pythons and platforms

Supported Pythons: 3.10 to 3.14 (pyo3 0.28.2). The gate runs 3.13.11. `just py-smoke` installs and runs nmax on
3.13.11 and the latest uv-managed 3.10 (3.10.22 on 2026-12-10). 3.11, 3.12 and 3.14 are accepted, untested by nmax;
a consumer's CI has run them on Linux (below).

On a Python above 3.14 the install still builds (`requires-python` has no upper bound), but `import nmax` raises
`ImportError: nmax supports Python 3.10 to 3.14 (pyo3 0.28.2); this is 3.15.0`, with that Python's version.

nmax's gate runs the Python suite, on 3.13.11 with the extension built from the checkout rather than a wheel, on
darwin-arm64 and, in CI, on Linux x86_64 and arm64 (ubuntu-24.04, glibc 2.39). On Linux, 0.6.0's manylinux x86_64 wheel from PyPI has been seen running in a consumer's CI:
outpunch PR #10's PY12 claim ("127.0.0.1:1 refuses") ran nmax's fast tier, green, on GitHub's ubuntu-26.04 (image
20261129.15.1) on each of Python 3.10 to 3.14 (2026-12-13; run 49142529284, job 151170522142 is 3.13's).
Its [faithful stand-in](glossary.md#faithful-stand-in) is the real port 1, so that run made a real loopback connect.
The aarch64 Linux wheel hasn't been seen running. Windows is not supported.

## In a consumer's gate

Two console scripts come with the package, so they move with the consumer's pin. Each takes its own options first,
then pytest's arguments, with an optional `--` between them.

- `nmax-ratchet [--file F] [pytest args]`: the assumption ratchet, a required step of the gate. It lists the project
  with `pytest --collect-only <args>`, run at the project's root (the nearest directory holding a `pyproject.toml`),
  counts each `<file>::<name>::nmax_assumption` once, and fails unless the [count file](glossary.md#count-file)
  (`nmax-assumptions` beside `pyproject.toml`, or `F`) holds that number. Adding or removing an `nmax.assumption`
  changes the file in the same change. A session with nmax's plugin disabled (`-p no:nmax`, or autoload off without
  `-p nmax`) fails it: pytest refuses the ratchet's `--nmax-list` option.
- `nmax-real-guard [pytest args]`: runs the real tier with `NMAX_REAL=1` and fails unless:
  - `pytest --collect-only <args>` lists at least one `::nmax_real` item,
  - every listed one then passed or failed (one a `-k` deselects, a hook drops from the run, or an early stop leaves
    unrun fails it),
  - and no test module was skipped at collection (a module-level `pytest.importorskip`).

  A red real tier exits with pytest's own code (1 if a signal killed pytest).

On SIGINT or SIGTERM either script passes the signal to the pytest it runs, waits for it, removes its temp files, and
exits 128 + the signal's number. Two narrow windows aren't covered: a signal while the script is starting pytest can
leave that pytest running, and one while it removes its temp dir can leave part of it behind.

An assumption's `nmax_assumption` item is reported skipped, never passed. Its report is the skip reason, shown under
`-rs`, and is also printed in the summary section `nmax`. It is the only nmax item ever reported skipped. An
`nmax_fast` or `nmax_real` item that a hook skips (`pytest.skip`, or a skip, `skipif` or `xfail` mark added after
collection) fails, naming the item and saying its claim never ran.

nmax's output doesn't depend on pytest's CI mode (`CI` or `BUILD_NUMBER` set and non-empty, as on most CI runners):
nmax's own lines in the summary section `nmax` and in a red item's failure text are the same with it as without it.
One part of them is pytest's, not nmax's: a run's failure shows its assertion's message as raised, and pytest rewrites
a plain `assert` (in test modules, conftests and plugins) to explain itself, more fully under CI mode (a full diff of
two lists instead of "Use -v to get more diff"). Outside nmax's output, pytest's short test summary prints each
failure's text whole under CI mode, rather than its first line cut to the terminal's width, so a red claim's whole text
appears there too.

## Strict mode on `responses`

Always on wherever nmax's pytest plugin loads, with no opt-out. A stub registered on any
`responses.RequestsMock`, the module-level `responses.add`, `responses.get` and the like included, raises
`nmax.StrictModeError` naming the line that registered it, unless a stand-in's factory registers it:

```python
GEO = nmax.subject(about="geocoder over HTTP", real=real_geo, unreachable=geo_down)


@nmax.stand_in(GEO)
def faithful_geo() -> Iterator[str]:
    with responses.RequestsMock() as mock:
        mock.get(URL, json={"status": "OK"})
        yield URL


geo = nmax.fixture(faithful_geo)  # or: with faithful_geo.use() as url: ...
```

A `@nmax.stand_in`'s factory, an `@nmax.own_code_stand_in`'s (a stub of our own code: no subject, no claims) and a
subject's `unreachable` may register stubs up to their first `yield`. These are refused:

- a stub added to the value afterwards,
- one on a thread the factory starts, or in an asyncio task or a copied context run after the factory returned,
- one in `real` or a perturbation.

A refusal fails its test even when the test catches it (`except`, `pytest.raises`), skips or is marked `xfail`: no
stub was installed, so whatever the test checks next isn't checking the stub. Inside a claim's clause a refusal errors
the run.

When `responses` is imported, nmax checks that it covers every way that version registers a stub (responses 0.26.3 is
the one tested). Otherwise it fails the import, naming what it doesn't cover, then and on every later import: pin
`responses` to a version nmax covers. Bypasses nmax doesn't catch (a registry class of your own, writing to
`registered` directly, other mocking libraries) are listed in [product.md](product.md), section 8.

The example above runs as written in
[bindings/python/tests/integration/test_strict_mode_example.py](../bindings/python/tests/integration/test_strict_mode_example.py).

## The version probe

`nmax.subject(…, version_probe=f)`, called with the real value and answering a string. It answers the real value's
version exactly as the claims' `version` should compare it: strip a trailing newline or a pre-release suffix there, or
declare `exact`. The real tier calls it once on the real value and makes a claim red when the answer is outside its
`version`, isn't a version, or the probe fails ("read the changelog, then update the claim's version"); the runs still
run. It prints `nmax: <claim>: version: <about> is <answer>; the claim says <version>` before the block, and
`version not checked` for a claim whose `version` isn't `any` on a subject without one. Prefer `>=` to `=` for a
subject that updates itself, so an update stays green while the evidence holds. Details: [product.md](product.md),
section 3.

## A larger example

[product.md](product.md), section 5, "In Python": clauses, a control, a perturbation and an assumption.

## Developing the wrapper

From the repository root: `just py-check` (the fast loop, in-process tests only; run by `just check` when the python
[suite](glossary.md#suite) is in scope), `just slow-python` (every test, child processes included, under the coverage
gate's `fail_under`; the [slow tier](glossary.md#slow-tier), weekly on GitHub and on request, never in `just check`) and
`just py-real` (run by
`just real`: nmax's own Python claims in `tests/claims`, the tokio source claim and the install route's claim, under
`nmax-real-guard`; `HEAD` must be on GitHub).

How the wrapper was built, milestone by milestone: its plan, the archive's python-wrapper plan.
