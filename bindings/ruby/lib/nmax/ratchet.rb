# frozen_string_literal: true

require_relative "../nmax"
require_relative "listed"
require_relative "rspec_cli"

module Nmax
  # `nmax-ratchet [--file F] [-- rspec args]` (the plan's "The ratchet and
  # the guard"): the assumption ratchet for RSpec, the counterpart of
  # `nmax ratchet`. It lists the project's examples with `rspec --dry-run`
  # at the project's root (the nearest directory holding a Gemfile), keeps
  # the generated `nmax_assumption` examples by their metadata, and has the
  # core count them and judge the count against the count file
  # (`nmax-assumptions` at the root, or `--file`, from the working
  # directory).
  module Ratchet
    COUNT_FILE = "nmax-assumptions"

    module_function

    # Runs the ratchet in `cwd` with the bin's arguments, prints its verdict
    # and gives the exit code.
    def main(argv, cwd, out: $stdout, err: $stderr)
      RSpecCLI.on_signals
      RSpecCLI.finish("nmax-ratchet", out, err) { verdict(argv, cwd) }
    end

    def verdict(argv, cwd)
      args = Listed.args(argv, file: true)
      root = RSpecCLI.project_root(cwd)
      file = args[:file] ? File.expand_path(args[:file], cwd) : File.join(root, COUNT_FILE)
      listing = RSpecCLI.list(root, args[:rspec], {})
      counted = Native.ratchet_count(Listed.ratchet_names(listing[:examples]))
      raise BinError, counted[:message] unless counted[:kind] == :counted

      judged = Native.ratchet_judge(counted[:count], File.basename(file), count_text(file))
      raise BinError, judged[:message] unless judged[:kind] == :ok

      judged[:line]
    end

    # The count file's text, nil when there is no file.
    def count_text(file)
      File.file?(file) ? File.read(file) : nil
    rescue SystemCallError => e
      raise BinError, "#{file}: #{e.message}"
    end
  end
end
