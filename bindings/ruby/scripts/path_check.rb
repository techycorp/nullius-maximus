# frozen_string_literal: true

require "open3"

# The repo's scripts/path-check (P2's plan, 2.6) from Ruby: each printable
# run in the files that holds a build machine's path (the repo root, cargo
# home, a home, temp or CI directory), as path-check names it, with the repo
# root as its --root. Run on each bundle before a gem is built.
module PathCheck
  ROOT = File.expand_path("../../..", __dir__)
  SCRIPT = File.join(ROOT, "scripts", "path-check")

  module_function

  # path-check's lines naming each leak in `files`; empty when they're clean.
  # Raises on bad usage or an unreadable file (path-check's exit 2).
  def problems(files)
    out, status = Open3.capture2e(SCRIPT, "--root", ROOT, *files)
    return [] if status.exitstatus.zero?
    raise "path-check failed (exit #{status.exitstatus}):\n#{out}" unless status.exitstatus == 1

    out.lines(chomp: true).reject(&:empty?)
  end
end
