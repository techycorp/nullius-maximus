# frozen_string_literal: true

require_relative "strict"

module Nmax
  # Strict mode under RSpec (the archive's ruby-wrapper plan, "Strict
  # mode"): the hook is installed when nmax/rspec loads (webmock loaded
  # first) or by `before(:suite)`, which runs the canary and refuses stubs
  # already held; a global `before` installs it, and runs the canary, when
  # webmock was first loaded after that. A global `after` fails an example
  # during which webmock was first loaded, and one during which a refusal
  # was raised and didn't end it (rescued, skipped or pending after it);
  # `after(:suite)` fails the run for a refusal outside any example.
  module StrictRSpec
    RESCUED = "nmax: strict mode refused a webmock stub during this example, and something rescued the refusal " \
              "(the example, a hook or a claim's run), or a thread it started was refused; the example fails " \
              "all the same, whatever it did after (a skip or pending too):"
    FIRST_LOADED = "nmax: webmock was first loaded during this example, after strict mode's check, so the stubs " \
                   "it installed weren't checked; require webmock (or webmock/rspec) in spec_helper, before any " \
                   "example runs"

    @checked = false
    @broken = nil
    @loaded_before = false

    class << self
      def configure(config)
        Strict.install!
        config.prepend_before(:example) { |example| StrictRSpec.example_start!(example) }
        config.append_after(:example) { |example| StrictRSpec.example_end!(example) }
        config.after(:suite) { StrictRSpec.suite_end! }
      end

      # nmax's `before(:suite)`: hooks a loaded webmock, checks the hook, and
      # refuses stubs already installed.
      def suite_start!
        return unless Strict.loaded?

        check!
        Strict.held!
      end

      def check!
        Strict.install!
        Strict.canary!
        @checked = true
      rescue Nmax::Error => e
        @broken = e
        raise
      end

      def example_start!(example)
        Strict.running = example
        raise @broken if @broken

        @loaded_before = Strict.loaded?
        check! if @loaded_before && !@checked
      end

      def example_end!(example)
        Strict.running = nil
        texts = []
        texts << FIRST_LOADED if Strict.loaded? && !@loaded_before
        unseen = Strict.refusals_of(example).reject { |error| ended?(example, error) }
        texts << [RESCUED, *unseen.map { |e| "  #{e.message}" }].join("\n") unless unseen.empty?
        return if texts.empty?

        RSpecExample.clear_pending(example)
        raise StrictModeError, texts.join("\n")
      end

      # Whether `error` is what the example failed with.
      def ended?(example, error)
        raised = example.exception
        all = raised.respond_to?(:all_exceptions) ? raised.all_exceptions : [raised]
        all.any? { |e| e.equal?(error) }
      end

      # nmax's `after(:suite)`: a refusal outside any example (after nmax's
      # `append_after` cleared the running example, or before its
      # `prepend_before` set it) fails the run, rescued or not.
      def suite_end!
        outside = Strict.take_refusals.select { |(example, _)| example.nil? }.map { |(_, e)| "  #{e.message}" }
        return if outside.empty?

        raise StrictModeError, ["nmax: strict mode refused webmock stubs outside any example (in a group's " \
                                "hook, an `around` hook after the example ran, an `after` hook that runs after " \
                                "nmax's, or on a thread an example started):", *outside].join("\n")
      end
    end
  end
end
