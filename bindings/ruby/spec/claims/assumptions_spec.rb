# frozen_string_literal: true

# nmax's own Ruby assumptions, declared with nmax itself (the dogfood): each
# generated `nmax_assumption` example shows its report and never passes, and
# `nmax-ratchet --file nmax-assumptions -- spec/claims` (rb-check) counts
# them. spec/claims loads nmax/rspec, so it runs in its own rspec process:
# `.rspec`'s `--exclude-pattern` keeps it out of the main run, whose
# in-process specs declare claims while their examples run, which nmax/rspec
# refuses.
require_relative "../../lib/nmax/rspec"

# Relied on by the attempt counter's message, not by its safety: a retry
# plugin that reruns a generated example fails it either way
# (the archive's ruby-wrapper plan, "As built: RB4").
Nmax.assumption(
  :rspec_retry_reads_retry_one,
  about: "rspec-retry",
  statement: "rspec-retry reads an example's `retry: 1` metadata as one attempt, so it never runs a generated " \
             "example a second time",
  context: "rspec-retry's README as remembered, not read here and not tested (RB4, 2026-12-09); every generated " \
           "example carries `retry: 1`, and nmax's attempt counter fails a second attempt whatever reran it"
)
