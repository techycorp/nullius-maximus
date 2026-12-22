# Backlog

Open work not yet scheduled.

## Before the next release

- **The Python wheel is unproven on macOS with Python 3.14** (PR #62, 2026-12-21). `py-smoke (macos-latest, 3.14)`
  in `release.yml`'s [dry run](glossary.md#dry-run) never got a runner in two attempts (GitHub's macOS capacity), so
  #62 was enqueued without it. It passed on macOS with 3.10 and on Linux with 3.14. That job must pass in a dry run
  that includes #62 before the next release.
