# frozen_string_literal: true

require "json"
require "rbconfig"

require_relative "../support/bounded_capture"

# The shipped bundle and the test bundle (one crate) never load in one
# process, each loader refusing as wired: `require "nmax"` after the test
# bundle, and the test loader (spec/support/test_bundle.rb) after nmax. Each
# order in a spawned child Ruby, which first loads the one bundle alone (the
# control) and reports the second load's outcome as JSON.
RSpec.describe "the shipped bundle and the test bundle in one process" do
  rb = File.expand_path("../..", __dir__)
  support = File.join(rb, "spec", "support", "test_bundle")

  define_method(:child) do |script|
    out, err, status = BoundedCapture.capture3(RbConfig.ruby, "-I", File.join(rb, "lib"), "-rjson", "-e", script,
                                               chdir: rb)
    expect(status.success?).to be(true), err
    JSON.parse(out)
  end

  it "refuses require \"nmax\" once the test bundle is loaded" do
    report = child(<<~RUBY)
      require #{support.dump}
      TestBundle.load!
      first = !defined?(NmaxTest::Native).nil?
      begin
        require "nmax"
        outcome = "loaded"
      rescue ::LoadError => e
        outcome = [e.class.name, e.message]
      end
      puts JSON.generate("first" => first, "outcome" => outcome, "nmax" => !defined?(Nmax::Native).nil?)
    RUBY
    expect(report).to eq(
      "first" => true,
      "outcome" => ["Nmax::LoadError", "techycorp-nmax can't load: this process loaded nmax's test bundle " \
                                       "(NmaxTest::Native), and the two never load together"],
      "nmax" => false
    )
  end

  it "refuses the test bundle once nmax is loaded" do
    report = child(<<~RUBY)
      require "nmax"
      first = !defined?(Nmax::Native).nil?
      require #{support.dump}
      begin
        TestBundle.load!
        outcome = "loaded"
      rescue RuntimeError => e
        outcome = e.message
      end
      puts JSON.generate("first" => first, "outcome" => outcome, "test" => !defined?(NmaxTest::Native).nil?)
    RUBY
    expect(report).to eq(
      "first" => true,
      "outcome" => "nmax's test bundle can't load: this process loaded nmax's shipped bundle (Nmax::Native); " \
                   "run its specs alone: rspec --tag test_bundle spec/test_bundle",
      "test" => false
    )
  end
end
