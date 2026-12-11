# frozen_string_literal: true

require "rspec/core"
require_relative "errors"
require_relative "runner"
require_relative "source_run"

module Nmax
  # The generated `nmax_fast`, `nmax_real` and `nmax_assumption` examples'
  # bodies under RSpec.
  module RSpecExample
    # What RSpec doesn't rescue in an example (its
    # AllExceptionsExceptOnesWeMustNotRescue): these end the session.
    ENDING = [NoMemoryError, SignalException, SystemExit].freeze
    # The generated examples that run a claim's tier.
    TIERS = %i[fast real].freeze
    # The generated examples whose body a hook's skip mustn't replace: an
    # assumption's must show its report.
    GENERATED = %i[fast real source_fast source_real assumption].freeze
    # What a hook's skip or pending would do: before the example ran, or after.
    NEVER_RAN = "so its claim never ran, and RSpec would report it pending and pass the run"
    AFTER_RUN = "under which RSpec reports it pending whatever its claim found, and passes the run"
    ONLY_OTHERS = "skip only other examples (those whose metadata has no :nmax)"
    # The same for an assumption's example, whose pending note is its report.
    REPORT_NEVER_SHOWN = "so its report never showed, and RSpec would show the hook's note in its place"
    REPORT_REPLACED = "under which RSpec shows the hook's note in place of its report"

    @attempts = Hash.new(0)
    @generated = []
    @reports = {}

    class << self
      # Notes a generated example as it is defined. Its metadata is final
      # then, so a later pending mark comes from a hook. A skipped example
      # never runs its body, so `:skip` metadata moves to `:nmax_skip`,
      # which `run` refuses (as `nmax_assumption` must).
      def prepare(example)
        @generated << example if GENERATED.include?(example.metadata[:nmax])
        example.metadata[:nmax_pending] = true if example.metadata[:pending]
        return unless example.metadata[:skip]

        example.metadata[:nmax_skip] = example.metadata[:skip]
        example.metadata[:skip] = false
      end

      # nmax's `after` hook on a generated example: one a hook skipped
      # before its body (`skip` in a `before` hook) fails.
      def after_example!(example)
        return unless @attempts[example.id].zero? && example.metadata[:pending]

        text = hook_skipped(example)
        clear_pending(example)
        raise Nmax::Error, text
      end

      # nmax's `after(:suite)` hook: a generated `nmax_fast` or `nmax_real`
      # example left pending fails the run, whether a hook skipped it before
      # it ran, where no `after` hook runs (`skip` in an `around` hook), or
      # after it ran (`skip` in an `after` hook, or in an `around` hook after
      # `run`), where RSpec files a red claim's Nmax::Red as the pending
      # exception (the review's S1). A generated `nmax_assumption` is
      # pending on purpose: only one whose pending note isn't the report its
      # own body gave (a hook skipped it, before or after its body) fails.
      def after_suite!
        skipped = @generated.select { |e| e.execution_result.status == :pending && !reported?(e) }
        texts = skipped.map { |e| hook_skipped(e, ran: !@attempts[e.id].zero?) }
        raise Nmax::Error, texts.join("\n") unless texts.empty?
      end

      def hook_skipped(example, ran: false)
        how = example.metadata[:skip] ? "skipped" : "marked pending"
        said = example.execution_result.pending_message.inspect
        assumption = example.metadata[:nmax] == :assumption
        never, after = assumption ? [REPORT_NEVER_SHOWN, REPORT_REPLACED] : [NEVER_RAN, AFTER_RUN]
        why = ran ? "after its run (#{said}), #{after}" : "(#{said}), #{never}"
        "nmax: #{example.full_description} was #{how} by a hook #{why}; #{ONLY_OTHERS}"
      end

      # The generated `nmax_assumption` example's body, run on the example
      # (`context`): ends it pending with the assumption's report, which the
      # default formatter shows under "Pending:"
      # (spec/trusted/rspec_skip_note_claim_spec.rb). `:skip` metadata,
      # moved to `:nmax_skip` so this body runs, is refused: under it RSpec
      # would show the metadata's note in place of the report. A second
      # attempt reports again: an assumption has no red to repeat.
      def assume(context, example, assumption)
        @attempts[example.id] += 1
        if example.metadata[:nmax_skip]
          clear_pending(example)
          raise Nmax::Error, "nmax: #{assumption.name} nmax_assumption carries :skip metadata, under which RSpec " \
                             "shows another note in place of its report; set it only on other examples (skip " \
                             "those whose metadata has :nmax)"
        end
        report = Native.assumption_report(assumption.about, assumption.statement, assumption.context)
        @reports[example.id] = report
        context.skip(report)
      end

      # Whether an assumption's example is pending with the report its own
      # body gave it.
      def reported?(example)
        report = @reports[example.id]
        !report.nil? && example.metadata[:nmax] == :assumption && example.execution_result.pending_message == report
      end

      # The generated `nmax_fast` or `nmax_real` example's body, run on the
      # example (`context`): refuses a second attempt, `:aggregate_failures`
      # and `:pending` or `:skip` (writer's calls 3 and 5), runs the claim's
      # tier, prints to stderr its version note, a green real tier's block
      # of runs (V1; a red one's is in its Nmax::Red, and the fast tier's
      # would be noise), then its fast tier's notes and site notes (TS's
      # order), and raises Nmax::Red with the core's text when red. The
      # runs' names are buffered and printed only when something raises.
      def run(context, example, claim, tier)
        name = "#{claim.name} nmax_#{tier}"
        refuse_start!(example, name)
        announced = []
        begin
          report = Nmax.run_claim(claim, tier, context: context, announce: announced.method(:<<))
          unpend!(example, name, tier, report)
          printed(report, tier).each { |line| $stderr.puts(line) } # rubocop:disable Style/StderrPuts
          raise Red, report.message unless report.green?
        rescue Exception => e # rubocop:disable Lint/RescueException
          $stderr.puts(announced) unless announced.empty? # rubocop:disable Style/StderrPuts
          unpend!(example, name, tier) if ENDING.none? { |c| c === e } # rubocop:disable Style/CaseEquality
          raise
        end
      end

      # The generated `nmax_fast` or `nmax_real` example of a source claim,
      # declared in `dir`: refuses what `run` refuses, prints the real
      # tier's block to stderr, green or red, and raises Nmax::Red with the
      # core's text when red.
      def run_source(example, source, tier, dir)
        refuse_start!(example, "#{source.name} nmax_#{tier == :source_fast ? 'fast' : 'real'}")
        judged = SourceRun.run(source, tier, dir)
        $stderr.puts(judged[:block]) if judged[:block] # rubocop:disable Style/StderrPuts
        raise Red, judged[:failure] unless judged[:green]
      end

      # What a report prints to stderr ($stderr, not Kernel#warn, which
      # prints nothing under -W0), in order.
      def printed(report, tier)
        block = tier == :real && report.green? ? report.block : nil
        [report.version_note, block, *report.fast_tier_notes, *report.site_notes].compact
      end

      def refuse_start!(example, name)
        @attempts[example.id] += 1
        if @attempts[example.id] > 1
          raise Nmax::Error, "nmax: #{name} ran a second time (a retry plugin?); a retry could turn a red claim green"
        end
        if example.metadata[:aggregate_failures]
          raise Nmax::Error, "nmax: #{name} carries :aggregate_failures, under which a failing expect inside " \
                             "t.clause doesn't raise, so the clause would read as passed; set it only on other " \
                             "examples (skip those whose metadata has :nmax)"
        end
        hooked!(example, name)
        key = (:pending if example.metadata[:pending]) || (:skip if example.metadata[:nmax_skip])
        return unless key

        clear_pending(example)
        raise Nmax::Error, "nmax: #{name} carries :#{key} metadata, under which RSpec reports a red claim as " \
                           "pending and the run passes; set it only on other examples (skip those whose metadata " \
                           "has :nmax)"
      end

      # A pending mark set after the example was defined: a `before` or
      # `around` hook called `pending`.
      def hooked!(example, name)
        return unless example.metadata[:pending] && !example.metadata[:nmax_pending]

        said = example.execution_result.pending_message
        clear_pending(example)
        raise Nmax::Error, "nmax: #{name} was marked pending by a hook (#{said.inspect}), under which RSpec " \
                           "reports a red claim as pending and the run passes; call pending only in other " \
                           "examples (those whose metadata has no :nmax)"
      end

      # RSpec files whatever fails an example marked pending (by `skip` or
      # `pending` in the body, or, in the real tier, in anything it runs)
      # as its pending exception, so the run would pass; the mark is
      # cleared and the example fails with nmax's error.
      def unpend!(example, name, tier, report = nil)
        return unless example.metadata[:pending]

        how = example.metadata[:skip] ? "skip" : "pending"
        said = example.execution_result.pending_message
        clear_pending(example)
        text = if tier == :real
                 "nmax: #{name}: its runs called #{how} (#{said.inspect}) (in real, its version probe, a factory, a " \
                   "body or close), under which RSpec reports a red claim as pending and the run passes; a claim " \
                   "can't be skipped from its runs"
               else
                 "nmax: #{name}: its body called #{how} (#{said.inspect}), under which RSpec reports a red claim " \
                   "as pending and the run passes; a claim can't be skipped from its body"
               end
        text += "\n\n#{report.message}" if report && !report.green?
        raise Nmax::Error, text
      end

      def clear_pending(example)
        example.metadata[:pending] = false
        example.metadata[:skip] = false
        example.execution_result.pending_message = nil
      end
    end
  end
end
