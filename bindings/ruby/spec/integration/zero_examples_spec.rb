# frozen_string_literal: true

require "rbconfig"

require_relative "../support/bounded_capture"

# The run that selects examples by tag, `rspec --tag test_bundle
# spec/test_bundle` (the gate), fails when it selects none: a moved file or a renamed tag
# must not pass as "0 examples, 0 failures" (spec/spec_helper.rb). Each is a
# child rspec of this bundle in bindings/ruby/, with nmax's own spec_helper, given a
# spec file that has no example of that tag; the control is the same run
# without the tag, which passes.
RSpec.describe "a tagged run that selects no example" do
  rb = File.expand_path("../..", __dir__)
  untagged = "spec/unit/platform_spec.rb"

  define_method(:rspec) do |*args|
    out, err, status = BoundedCapture.capture3(RbConfig.ruby, "-S", "rspec", *args, chdir: rb)
    [out + err, status]
  end

  it "passes without a tag (the control)" do
    out, status = rspec(untagged)
    expect(status.success?).to be(true), out
  end

  %w[test_bundle].each do |tag|
    it "fails under --tag #{tag}" do
      out, status = rspec("--tag", tag, untagged)
      expect(out).to include("0 examples")
      expect(status.success?).to be(false), out
    end
  end
end
