# frozen_string_literal: true

require "rbconfig"

# Loads the test bundle (lib/nmax_test/nmax_test.bundle, from
# scripts/build-test-ext.rb: NmaxTest::Native.source_real_local), never in a
# process that loaded nmax's shipped bundle: the two are one crate, and
# `require "nmax"` refuses the other way round. Specs that load it in process
# are in spec/test_bundle, tagged :test_bundle, and run by their own rspec
# (`rspec --tag test_bundle spec/test_bundle`).
module TestBundle
  PATH = File.expand_path("../../lib/nmax_test/nmax_test.#{RbConfig::CONFIG['DLEXT']}", __dir__)

  module_function

  def load!(nmax_loaded: defined?(::Nmax::Native))
    if nmax_loaded
      raise "nmax's test bundle can't load: this process loaded nmax's shipped bundle (Nmax::Native); run its " \
            "specs alone: rspec --tag test_bundle spec/test_bundle"
    end
    raise "no test bundle at #{PATH}; build it: ruby scripts/build-test-ext.rb" unless File.file?(PATH)

    require PATH
  end
end
