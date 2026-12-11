# frozen_string_literal: true

require_relative "listed"
require_relative "rspec_cli"

module Nmax
  # `nmax-real-guard [-- rspec args]` (the plan's "The ratchet and the
  # guard"; TS's real-tier guard): runs the real tier and fails unless every
  # real-tier example it lists ran. With NMAX_REAL=1, set here for both runs,
  # `rspec --dry-run` with the run's own arguments must list a `nmax_real`
  # example; the run then shows its output as the project's formatters print
  # it, and nmax's record of it (Nmax::GuardRecord, through
  # NMAX_GUARD_REPORT; only its own rspec's lines, by process) must show
  # every listed one finished passed. The
  # listing alone isn't enough: an example a hook skips, or one a run that
  # ends early (an `exit` in an earlier example) never reaches, is listed. A
  # red run exits with rspec's own code (1 if a signal ended it); the
  # guard's own refusals exit 1.
  module Guard
    REAL = { "NMAX_REAL" => "1" }.freeze

    module_function

    # Runs the guarded real tier in `cwd` with the bin's arguments, prints
    # its verdict and gives the exit code.
    def main(argv, cwd, out: $stdout, err: $stderr)
      RSpecCLI.on_signals
      RSpecCLI.finish("nmax-real-guard", out, err) do
        ran = verdict(argv, cwd)
        "ok (#{ran} real-tier example#{'s' unless ran == 1} ran)"
      end
    end

    # A refusal after the run, with the exit code it gives.
    class Refused < BinError
      attr_reader :code

      def initialize(message, code)
        @code = code
        super(message)
      end
    end

    def verdict(argv, cwd)
      args = Listed.args(argv, file: false)[:rspec]
      root = RSpecCLI.project_root(cwd)
      real = Listed.real(RSpecCLI.list(root, args, REAL)[:examples])
      raise BinError, "rspec lists no real-tier example (<claim> nmax_real) with these arguments" if real.empty?

      RSpecCLI.with_temp_dir do |dir|
        record = File.join(dir, "record.jsonl")
        status = RSpecCLI.run(root, args, REAL.merge("NMAX_GUARD_REPORT" => record))
        text = File.file?(record) ? File.read(record) : ""
        Listed.judge_run(real, Listed.records(text, pid: status.pid), red: RSpecCLI.ended(status),
                                                                      others: Listed.others(text, pid: status.pid))
      rescue BinError => e
        raise Refused.new(e.message, status ? RSpecCLI.code(status) : 1)
      end
    end
  end
end
