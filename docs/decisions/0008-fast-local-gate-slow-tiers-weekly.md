# The gate runs the fast tier only; the slow tiers run weekly on GitHub

Amended on 2026-12-28: CI for each change runs on Linux only, and the weekly run's one macOS job runs the whole gate as
well as `slow-ruby` ([ADR 0007](0007-split-the-macos-check.md), its first paragraph).

## Context and Problem Statement

The maintainer asked to "get running on github what we can; make the local check fast only": the gate (`just check`,
`check-all`, `gate`, `install`, and CI's `just gate $SUITES`) should run unit and integration tests, lint, types,
formatting and static checks, and nothing slower. In CI run 50529725677 (a full-scope pull request; the `gate-time:`
lines of `gh run view 50529725677 --log`), the x86_64 Linux gate took 910 s, of which these steps took 377 s:

| Step | ubuntu-24.04 | ubuntu-24.04-arm | macOS half |
|---|---|---|---|
| `py-integration` (every Python test, child processes included, coverage gate) | 161 s | 103 s | 183 s (2 of 2) |
| `ts-check/vitest-bun` (the vitest suite again, under Bun) | 105 s | 71 s | 121 s (1 of 2) |
| `gate-rust/negative` (compile-fail builds) | 79 s | 57 s | 114 s (1 of 2) |
| `rb-check/other-rubies` (Ruby 3.1.7 and 4.0.9) | 25 s | 13 s | 18 s (2 of 2) |
| `gate-rust/linux-targets` | 7 s | 4 s | 11 s (1 of 2) |
| `rb-check/gem-fallback`, `gem-darwin` (macOS) | 0 s | 0 s | 3 s (2 of 2) |

The real tier (`just real`) already ran only locally, on demand.

## Considered Options

* Keep the slow steps in the gate
* Move them to `slow-*` recipes, run on request and weekly on GitHub with the real tier
* Move them to `slow-*` recipes, run on every push to master

## Decision Outcome

Chosen option: "Move them to `slow-*` recipes, run on request and weekly on GitHub with the real tier", because it cuts
about 6 minutes off every full-scope gate on Linux and 3 to 4 off each macOS half, keeps the required checks' names and
shape, and still runs every check at least weekly. A run on every push to master would cost about as many minutes as
the change saves, and CI never runs on master: ADR 0006 (merge queue).

`just slow-rust` (`negative`, `linux-targets`), `slow-node` (vitest under Bun), `slow-python` (the former
`py-integration`, with pyproject's `fail_under`) and `slow-ruby` (the other Rubies, the fallback gem, the arm64-darwin
gem on macOS) each run alone on a fresh checkout and time their steps; `just slow` runs all four. The TS and Python
negative cases and red corpora (1 to 8 s each) and the package checks (0 s) stay in the gate: they are static or cheap.
`tests/gate_suites.rs` holds that no gate recipe runs a slow-tier command. `.github/workflows/slow-tiers.yml` runs on a
schedule (Sunday 03:23 UTC) and `workflow_dispatch`, never on a push or pull request: each slow recipe on
ubuntu-24.04, `slow-ruby` once on macos-latest (the arm64-darwin gem builds only on a Mac), and `just real` on
ubuntu-24.04 without the Python install route's claim, which needs SSH to GitHub with the maintainer's key and stays
local. `tests/slow_tiers_workflow.rs` holds its shape. The real tier stays out of every gate.

Actions minutes, for a private plan's budget (nmax is public, so GitHub-hosted runners cost it nothing; macOS minutes
count ten times; each job rounds up to a whole minute; arm64 Linux counted as Linux):

* A full-scope pull request run, before: 15.7, 10.3, 12.4 and 10.4 minutes (ubuntu, arm, macOS halves) plus two
  short jobs, billed 16 + 11 + 1 + 1 + 10 × (13 + 11) = 269 minutes. After, subtracting the moved steps' times: about
  9.4, 6.2, 8.3 and 7.0, billed 10 + 7 + 1 + 1 + 10 × (9 + 8) = 189 minutes: 80 fewer (30%), and the required checks
  end about 6 minutes sooner.
* A weekly run, estimated before its first run: Linux slow jobs about 3 + 3 + 4 + 1 minutes, the real job 10 to 15,
  macOS `slow-ruby` 2 to 5 minutes × 10: about 40 to 75 minutes a week, 175 to 325 a month (× 4.33), what 2 to 4
  full-scope pull request runs save.

### Consequences

* Good, because `just check` and every CI run take about 6 minutes less at full scope, and `just install` no longer
  needs the two Linux targets' standard libraries.
* Good, because the real tier now runs weekly on GitHub, all but one Python claim, where before it ran only when the
  maintainer ran it.
* Bad, because a change that breaks only a slow check (the Bun suite, a compile-fail case, Ruby 3.1.7's syntax, the
  Python coverage threshold, the gem builds) merges green and shows up only in the next weekly run, or a dispatched
  one; the coverage threshold no longer blocks a pull request.
* Bad, because a red weekly run blocks nothing and reaches the maintainer only through GitHub's notice of a failed
  scheduled run.
