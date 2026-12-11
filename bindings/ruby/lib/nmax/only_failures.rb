# frozen_string_literal: true

require "ripper"
require "rspec/core"

module Nmax
  # nmax's check of an `rspec --only-failures` run, from its first
  # `before(:suite)` hook (nmax/rspec).
  module OnlyFailures
    # The declarations that define a group.
    GROUP_CALLS = %w[claim source assumption].map { |name| [:on_ident, name] }.freeze
    # `Nmax` and the call operators after it (`.`, `::`, `&.`), as Ripper lexes them.
    RECEIVER = [:on_const, "Nmax"].freeze
    CALL_OPERATORS = [[:on_period, "."], [:on_op, "::"], [:on_op, "&."]].freeze
    # Tokens between the parts of `Nmax.claim`.
    BLANK = %i[on_sp on_nl on_ignored_nl on_comment on_embdoc_beg on_embdoc on_embdoc_end].freeze

    class << self
      # Under --only-failures RSpec loads only the spec files with failures,
      # so a support file holding a failed claim loads only when one of them
      # requires it; otherwise RSpec skips the claim and says nothing. Run
      # in nmax's before(:suite) hook, this fails the run instead, naming
      # each failed ID in a file that isn't a spec file (RSpec's `pattern`),
      # exists, holds no group this run and still declares a claim
      # (`declares?`; RSpec keeps a failure of a file it doesn't load, so a
      # claim moved out would block --only-failures for good). A run given
      # paths of its own is left to RSpec, which skips
      # other files' failures there too
      # (spec/trusted/rspec_only_failures_claim_spec.rb).
      def check!
        config = RSpec.configuration
        return unless config.only_failures?
        return if narrowed?(config)

        statuses = config.respond_to?(:last_run_statuses) && config.last_run_statuses
        unless statuses.is_a?(Hash)
          raise "nmax: --only-failures: nmax can't read the last run's statuses: rspec-core " \
                "#{RSpec::Core::Version::STRING} has no public RSpec::Core::Configuration#last_run_statuses, a Hash"
        end
        skipped = unloaded_failures(config, statuses)
        return if skipped.empty?

        raise skipped.map { |file, ids| unloaded_message(config, file, ids) }.join("\n")
      end

      def unloaded_message(config, file, ids)
        lines = ids.length == 1 ? "#{ids[0]}'s line" : "the lines of #{ids.join(', ')}"
        "nmax: --only-failures: #{ids.join(', ')} failed in the last run, but no spec file this run loads " \
          "#{file}, so RSpec would skip it without a word; run without --only-failures, or require #{file} " \
          "from spec_helper; if it no longer declares a claim, delete #{lines} from " \
          "#{config.example_status_persistence_file_path}"
      end

      # Whether the run was given paths other than RSpec's default one
      # (`rspec spec/a_spec.rb`, parallel_tests' file lists): RSpec keeps
      # them in a Configuration instance variable with no reader
      # (spec/trusted/rspec_given_paths_claim_spec.rb); without it nmax
      # fails the run, naming why.
      def narrowed?(config)
        given = config.instance_variable_get(:@files_or_directories_to_run)
        unless given.is_a?(Array)
          raise "nmax: --only-failures: nmax can't tell which paths this run was given: rspec-core " \
                "#{RSpec::Core::Version::STRING}'s RSpec::Core::Configuration has no @files_or_directories_to_run " \
                "Array"
        end
        !given.empty? && given.map { |p| File.expand_path(p) } != [File.expand_path(config.default_path)]
      end

      # Whether `path`'s source calls `Nmax.claim`, `Nmax.source` or
      # `Nmax.assumption` by name (with `.`, `::` or `&.`), read with Ripper
      # (comments and strings don't count). A declaration's site is the file
      # holding that call,
      # so a file without one declares no claim; one made through an alias
      # of Nmax or `send` isn't seen. A file Ripper can't read counts as
      # declaring, so the run fails rather than skip.
      def declares?(path)
        tokens = Ripper.lex(File.read(path)).filter_map do |(_, type, text, _)|
          [type, text] unless BLANK.include?(type)
        end
        tokens.each_cons(3).any? do |a, b, c|
          a == RECEIVER && CALL_OPERATORS.include?(b) && GROUP_CALLS.include?(c)
        end
      rescue StandardError
        true
      end

      # The failed IDs of the last run whose file nothing loads this run, by file.
      def unloaded_failures(config, statuses)
        loaded = RSpec.world.example_group_counts_by_spec_file.keys
        failed = statuses.select { |_, status| status == "failed" }.keys
        failed.group_by { |id| id[/\A(.*?)(?:\[[\d\s:,]+\])?\z/, 1] }.select do |file, _|
          path = File.expand_path(file)
          File.file?(path) && !loaded.include?(path) && !spec_file?(config, file) && declares?(path)
        end
      end

      # Whether RSpec's `pattern` names `file` (a path from the project's
      # root) a spec file; its commas are alternatives, as RSpec reads them.
      def spec_file?(config, file)
        glob = "{#{config.pattern.gsub(/\s*,\s*/, ',')}}"
        File.fnmatch?(glob, file.sub(%r{\A\./}, ""), File::FNM_PATHNAME | File::FNM_EXTGLOB)
      end
    end
  end
end
