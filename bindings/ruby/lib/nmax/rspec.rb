# frozen_string_literal: true

require "rspec/core"
require_relative "../nmax"
require_relative "config"
require_relative "guard_record"
require_relative "only_failures"
require_relative "runner"
require_relative "rspec_example"
require_relative "strict_rspec"

module Nmax
  # nmax under RSpec (`require "nmax/rspec"` in spec_helper): rspec-core is
  # the gem's runtime dependency, its version checked here too; a claim, source claim or
  # assumption defines its own top-level group where it is evaluated
  # (writer's call 6, "Registration"); declarations are refused while an
  # example runs and once loading ended, which nmax's first `before(:suite)`
  # hook marks.
  module RSpecIntegration
    REQUIRED = Nmax::RSPEC_CORE

    # The examples each kind defines, with their metadata's tier:
    # [name, tier, real tier only].
    EXAMPLES = {
      claim: [["nmax_fast", :fast, false], ["nmax_real", :real, true]],
      source: [["nmax_fast", :source_fast, false], ["nmax_real", :source_real, true]],
      assumption: [["nmax_assumption", :assumption, false]]
    }.freeze

    @loaded = false
    @real = nil

    class << self
      # Refuses rspec-core outside REQUIRED, naming both.
      def check_version!(version)
        return if Gem::Requirement.new(*REQUIRED).satisfied_by?(Gem::Version.new(version))

        raise Nmax::LoadError, "techycorp-nmax needs rspec-core #{REQUIRED.join(', ')}; this is rspec-core #{version}"
      end

      def loading_ended!
        @loaded = true
      end

      # Reads NMAX_REAL once, at the first declaration or when nmax/rspec
      # loads after some (writer's call 5), refusing a bad value.
      def prepare
        @real = Config.real_tier? if @real.nil?
      end

      # Why no declaration may be made now, or nil.
      def refusal(label)
        example = RSpec.current_example
        if example
          return "#{label}: declared while the example \"#{example.full_description}\" runs; declare it when its " \
                 "file loads"
        end
        if @loaded
          return "#{label}: declared after RSpec finished loading the spec files; declare it when its file loads"
        end

        prepare
        nil
      end

      # The top-level group of a claim, source claim or assumption, located
      # at its declaration's site, whatever group encloses the call.
      def define(kind, record, site, label)
        prepare
        rerunnable!(site, label)
        at = ["#{site.path}:#{site.line}"]
        name = record.name.to_s
        examples = EXAMPLES.fetch(kind).reject { |(*, real_only)| real_only && !@real }
        top_level(site) do
          RSpec.describe(name, caller: at) do
            examples.each do |example, tier, _|
              generated = it(example, nmax: tier, retry: 1, caller: at) do |ran|
                next RSpecExample.run(self, ran, record, tier) if kind == :claim
                next RSpecExample.assume(self, ran, record) if kind == :assumption

                RSpecExample.run_source(ran, record, tier, File.dirname(site.realpath))
              end
              RSpecExample.prepare(generated)
            end
          end
        end
      end

      # The file RSpec counts a group located at `site` under: the absolute
      # path it makes from the group's location.
      def group_file(site)
        File.expand_path(RSpec::Core::Metadata.relative_path(site.path))
      end

      # RSpec prints a failed example's rerun line with its location only
      # when the group's file is in `RSpec.configuration.loaded_spec_files`
      # (the spec files it loads, and the files of groups defined before
      # it loads them). A support file a spec file requires is in neither,
      # so nmax adds the declaration's file
      # (spec/trusted/rspec_rerun_claim_spec.rb); without that list, it
      # refuses, naming why.
      def rerunnable!(site, label)
        files = RSpec.configuration.respond_to?(:loaded_spec_files) && RSpec.configuration.loaded_spec_files
        unless files.is_a?(RSpec::Core::Set)
          raise DeclarationError, "#{label}: nmax can't give it a rerun line: rspec-core " \
                                  "#{RSpec::Core::Version::STRING} has no public " \
                                  "RSpec::Core::Configuration#loaded_spec_files, an RSpec::Core::Set"
        end
        files << group_file(site)
      end

      # `RSpec.describe` refuses to run while a group's body is evaluated
      # ("Creating an isolated context from within a context"), which it
      # tells by this thread's `:in_example_group`; the flag is lifted for
      # the call and put back after. RSpec numbers a top-level group one
      # past the groups it has recorded for its file, and records the
      # enclosing group only after its body, so a group defined inside
      # would take the enclosing group's number: the count is raised by
      # one first (spec/trusted/rspec_registration_claim_spec.rb).
      def top_level(site)
        data = RSpec::Support.thread_local_data
        nested = data.delete(:in_example_group)
        RSpec.world.example_group_counts_by_spec_file[group_file(site)] += 1 if nested
        yield
      ensure
        data[:in_example_group] = nested if nested
      end
    end
  end
end

Nmax::RSpecIntegration.check_version!(RSpec::Core::Version::STRING)
Nmax::Registration.attach(Nmax::RSpecIntegration)
RSpec.configure do |config|
  config.prepend_before(:suite) do
    Nmax::RSpecIntegration.loading_ended!
    Nmax::OnlyFailures.check!
    record = Nmax::Config.guard_report
    Nmax::GuardRecord.install(config.reporter, record) if record
    Nmax::StrictRSpec.suite_start!
  end
  Nmax::StrictRSpec.configure(config)
  Nmax::RSpecExample::GENERATED.each do |tier|
    config.after(:example, nmax: tier) { |example| Nmax::RSpecExample.after_example!(example) }
  end
  config.after(:suite) { Nmax::RSpecExample.after_suite! }
end
