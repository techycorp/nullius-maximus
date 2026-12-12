# frozen_string_literal: true

require "open3"

# The repo's scripts/path-check (P2's plan, 2.6) from Ruby: each printable
# run in the files that holds a build machine's path (the repo root, cargo
# home, the rustc sysroot, a home, temp or CI directory), and each file holding
# no remapped path (/nmax/ or /cargo/registry/), as path-check names them, with
# the repo root as its --root and --expect-remapped. Run on each bundle before
# a gem is built.
module PathCheck
  ROOT = File.expand_path("../../..", __dir__)
  SCRIPT = File.join(ROOT, "scripts", "path-check")
  TOTAL = /\Apath-check: \d+ build-machine paths? in \d+ files?\z/

  module_function

  # path-check's lines naming each leak in `files`, or a file with no remapped
  # path, each naming its file (path-check's total left out); empty when
  # they're clean. Raises on bad usage, an unreadable file or no rustc sysroot
  # (path-check's exit 2), or when it was killed.
  def problems(files)
    out, status = Open3.capture2e(SCRIPT, "--root", ROOT, "--expect-remapped", *files)
    raise "path-check was killed (#{status}):\n#{out}" if status.exitstatus.nil?
    return [] if status.exitstatus.zero?
    raise "path-check failed (exit #{status.exitstatus}):\n#{out}" unless status.exitstatus == 1

    out.lines(chomp: true).reject { |line| line.empty? || line.match?(TOTAL) }
  end
end
