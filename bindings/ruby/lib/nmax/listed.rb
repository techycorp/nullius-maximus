# frozen_string_literal: true

require "json"

module Nmax
  # Why a bin (nmax-ratchet, nmax-real-guard) refuses: its message is the
  # bin's text after "<bin>: ".
  class BinError < StandardError; end

  # The bins' logic, no native code and no I/O: their arguments, the listing
  # Nmax::Listing writes from `rspec --dry-run`, the names the core's
  # ratchet counts, the real-tier examples, and nmax-real-guard's verdict on
  # the record Nmax::GuardRecord writes during the run.
  module Listed
    # The nmax metadata of the real tier's generated examples.
    REAL = %w[real source_real].freeze
    # The generated assumption example's name ends in this; the core counts by it.
    ASSUMPTION = " nmax_assumption"
    # The generated real-tier example's name ends in this, a claim's or a source claim's.
    REAL_NAME = " nmax_real"
    # Worst first: an example recorded twice reads as the worse.
    WORST = %w[failed pending passed].freeze

    module_function

    # `[--file F] [-- rspec args]` (`file: true`, the ratchet) or
    # `[-- rspec args]` (the guard): `{ file:, rspec: }`.
    def args(argv, file:)
      at = argv.index("--") || argv.length
      before = argv[0...at]
      { file: file_arg(before, file), rspec: argv[(at + 1)..] || [] }
    end

    # The count file `--file` names among the arguments before `--`, which
    # may hold nothing else (`file: false`: nothing at all).
    def file_arg(before, file)
      given = []
      rest = before.dup
      until rest.empty?
        arg = rest.shift
        raise BinError, "unexpected argument #{arg.inspect} before --; give rspec's arguments after --" unless
          file && arg == "--file"
        raise BinError, "--file needs a path" if rest.empty?

        given << rest.shift
      end
      raise BinError, "--file given twice" if given.length > 1

      given.first
    end

    # The listing's examples (`{ id:, name:, nmax: }`, nmax the tier as a
    # String or nil) and the count of errors outside examples.
    def listing(text)
      data = parse(text, "rspec's listing")
      examples = data.is_a?(Hash) && data["examples"]
      errors = data.is_a?(Hash) && data["errors_outside_examples"]
      unreadable("rspec's listing", "no examples Array") unless examples.is_a?(Array)
      unreadable("rspec's listing", "no errors_outside_examples Integer") unless errors.is_a?(Integer)
      { examples: examples.map { |e| example(e) }, errors: errors }
    end

    def example(entry)
      id, name, nmax = entry.values_at("id", "name", "nmax") if entry.is_a?(Hash)
      unless id.is_a?(String) && name.is_a?(String) && (nmax.nil? || nmax.is_a?(String))
        unreadable("rspec's listing", "an example isn't { id, name, nmax }: #{entry.inspect}")
      end
      { id: id, name: name, nmax: nmax }
    end

    # The names the core's `ratchet_count` takes: an assumption's name, and
    # any other example's ID, which ends in "]" and so never counts. So the
    # count goes by metadata, never by a consumer's example name.
    def ratchet_names(examples)
      examples.map do |e|
        next e[:id] unless e[:nmax] == "assumption"
        next e[:name] if e[:name].end_with?(ASSUMPTION)

        not_nmax(e, ASSUMPTION)
      end
    end

    # The listing's real-tier examples, each ID once. One not named as nmax
    # names its own (a consumer's `it "x", nmax: :real`) is refused, so it
    # can't stand in for a claim's real tier.
    def real(examples)
      kept = examples.select { |e| REAL.include?(e[:nmax]) }.uniq { |e| e[:id] }
      kept.each { |e| not_nmax(e, REAL_NAME) unless e[:name].end_with?(REAL_NAME) }
    end

    def not_nmax(example, suffix)
      raise BinError, "#{example[:id]} (#{example[:name].inspect}) carries nmax: :#{example[:nmax]} metadata but its " \
                      "name doesn't end in #{suffix.inspect}; nmax sets that metadata only on its own examples"
    end

    # The record of the run: one JSON object per line, `{ id:, status:,
    # pid: }`, kept only for the process `pid`, the guard's own rspec; a
    # nested rspec a spec runs inherits the record's path and writes there too.
    def records(text, pid:)
      text.each_line.reject { |l| l.strip.empty? }.map { |line| record(line) }
          .select { |r| r[:pid] == pid }.map { |r| r.slice(:id, :status) }
    end

    # How many of the record's lines came from processes other than `pid`.
    def others(text, pid:)
      text.each_line.reject { |l| l.strip.empty? }.count { |line| record(line)[:pid] != pid }
    end

    def record(line)
      data = parse(line, "nmax's record of the run")
      id, status, pid = data.is_a?(Hash) && data.values_at("id", "status", "pid")
      unreadable("nmax's record of the run", "a line isn't { id, status, pid }: #{line.strip}") unless
        id.is_a?(String) && status.is_a?(String) && pid.is_a?(Integer)
      { id: id, status: status, pid: pid }
    end

    # How many real-tier examples ran: rspec must have exited 0 (`red` is
    # how it ended otherwise: "exited 1", "exited on SIGKILL"), and every one
    # listed must have finished passed, by its worst record; one that failed
    # is red, one never recorded or left pending didn't run; when none ran in
    # the guard's own rspec but `others` lines came from other processes,
    # that is said instead. Every problem found is named, one per line.
    def judge_run(real, records, red: nil, others: 0)
      worst = worst(records)
      failed = real.select { |e| worst[e[:id]] == "failed" }
      missing = real.reject { |e| %w[passed failed].include?(worst[e[:id]]) }
      problems = [red_text(red, failed), missing_text(missing, real, records.empty? ? others : 0)].compact
      raise BinError, problems.join("\n") unless problems.empty?

      real.length
    end

    # A red run's line: how rspec ended, else the failed examples.
    def red_text(red, failed)
      return "the real tier is red (rspec #{red})" if red

      "the real tier is red: #{names(failed)} failed" unless failed.empty?
    end

    def missing_text(missing, real, others)
      return nil if missing.empty?
      if others.positive?
        return "none of the #{real.length} listed real-tier examples ran in the rspec nmax-real-guard started, but " \
               "#{others} nmax records came from other processes: does a wrapper start rspec as a child, or a spec " \
               "run rspec? The guard must start the rspec that runs them: #{names(missing)}"
      end

      "#{missing.length} of #{real.length} listed real-tier examples didn't run (skipped, filtered out, or left " \
        "out when the run stopped early): #{names(missing)}"
    end

    # Each recorded ID's worst status (an unknown one reads as failed).
    def worst(records)
      records.group_by { |r| r[:id] }.transform_values do |rs|
        rs.map { |r| r[:status] }.min_by { |s| WORST.index(s) || 0 }
      end
    end

    def names(examples)
      examples.map { |e| e[:name] }.join(", ")
    end

    def parse(text, what)
      JSON.parse(text)
    rescue JSON::ParserError => e
      unreadable(what, e.message.lines.first.to_s.strip)
    end

    def unreadable(what, why)
      raise BinError, "can't read #{what}: #{why}"
    end
  end
end
