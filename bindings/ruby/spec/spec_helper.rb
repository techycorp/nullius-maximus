# frozen_string_literal: true

# Loads nothing native: specs that need the extension require "nmax"
# themselves, and the :pure specs run under every Ruby the gate checks.
# webmock is loaded, not enabled, before any example, so in-process specs
# reach nmax's webmock branches whatever the seed (spec/unit/suite_setup_spec.rb).
require "webmock"

RSpec.configure do |config|
  # The test bundle never shares a process with nmax's shipped bundle:
  # `rspec --tag test_bundle spec/test_bundle`, a run of its own.
  config.filter_run_excluding :test_bundle unless config.inclusion_filter[:test_bundle]
  # That run fails when it selects nothing (a spec that lost its tag, a
  # moved file). The command line's filters reach the configuration after
  # this file loads, so the tag is read when the suite starts.
  config.before(:suite) do
    config.fail_if_no_examples = true if config.inclusion_filter[:test_bundle]
  end
  config.disable_monkey_patching!
  config.warnings = true
end
