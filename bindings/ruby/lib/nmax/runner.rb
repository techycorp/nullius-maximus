# frozen_string_literal: true

require_relative "../nmax"
require_relative "runs"
require_relative "real"
require_relative "registration"
require_relative "thrown"

# The runner: `Nmax.run_claim` and what it gives back.
module Nmax
  # A claim's judged runs (`Nmax.run_claim`): green, or the red text (the
  # header, the reasons, then the block of runs if any ran).
  class ClaimReport
    attr_reader :message, :block, :site_notes, :fast_tier_notes, :version_note, :runs

    # Fields: green, message, block, site_notes, fast_tier_notes, version_note, runs.
    def initialize(**fields)
      @green, @message, @block, @version_note = fields.fetch_values(:green, :message, :block, :version_note)
      @site_notes, @fast_tier_notes, @runs = fields.fetch_values(:site_notes, :fast_tier_notes, :runs).map(&:freeze)
      freeze
    end

    def green?
      @green
    end
  end

  # The runner (`require "nmax/runner"`, no RSpec needed): validates a
  # claim's neighbourhood, runs each run `plan` names (the fast tier: each on
  # a fresh value its factory makes, closed after its body), and judges them,
  # all through the core. `context` is what the body runs on (the generated
  # example; `instance_exec`), else the body is called; `announce` gets each
  # run's name before it starts.
  module Runner
    module_function

    def run_claim(claim, tier, context: nil, announce: nil)
      data = Plain.claim_data(claim)
      neighbourhood = Plain.neighbourhood(claim)
      header = header(data)
      failure = Native.validate(neighbourhood)[:failure]
      return invalid(header, failure) if failure

      planned = Native.plan(data[:claim], tier)
      if tier == :real
        runs, judged = RealTier.run(RealTier::Setting.new(claim, neighbourhood, context, announce), planned,
                                    data[:version])
        return report(header, judged, runs)
      end

      runs = planned.map do |p|
        announce&.call(Native.announce(data[:claim][:id], p[:run]))
        fast_run(claim, p[:run], context)
      end
      report(header, Native.judge(neighbourhood, tier, runs), runs)
    end

    def header(data)
      stated = if data[:statement]
                 { kind: :statement, statement: data[:statement] }
               else
                 { kind: :clauses, clauses: data[:clauses] }
               end
      { stated: stated, scope: data[:scope], version: data[:version], depends_on: data[:depends_on] }
    end

    def invalid(header, failure)
      text = Native.red_text(header, { text: failure, version_field: { kind: :declared } }, nil)
      ClaimReport.new(green: false, message: text, block: nil, site_notes: [], fast_tier_notes: [], version_note: nil,
                      runs: [])
    end

    def report(header, judged, runs)
      failure = judged[:failure]
      message = failure && Native.red_text(header, { text: failure, version_field: judged[:version_field] },
                                           judged[:block])
      ClaimReport.new(green: judged[:green], message: message, block: judged[:block], site_notes: judged[:site_notes],
                      fast_tier_notes: judged[:fast_tier_notes], version_note: judged[:version_note], runs: runs)
    end

    def fast_run(claim, run, context)
      case run[:kind]
      when :faithful, :wrong_world
        Runs.run_on(claim, run, Runs.allowed(Runs.stand_in(claim, run[:world]).factory), context)
      when :unreachable then Runs.run_on(claim, run, Runs.allowed(claim.subject.unreachable), context)
      else raise Nmax::Error, "nmax: internal: a #{run[:kind]} run in the fast tier of #{claim.name}"
      end
    end
  end

  def self.run_claim(claim, tier, context: nil, announce: nil)
    Runner.run_claim(claim, tier, context: context, announce: announce)
  end
end

Nmax::Registration.runner = true
