# frozen_string_literal: true

require_relative "../support/test_bundle"

# The test bundle's loader (spec/support/test_bundle.rb) refuses a process
# that loaded nmax's shipped bundle; no native code loads here.
RSpec.describe TestBundle, :pure do
  it "refuses to load where Nmax::Native is loaded, naming the way to run its specs" do
    expect { described_class.load!(nmax_loaded: "constant") }.to raise_error(
      RuntimeError, "nmax's test bundle can't load: this process loaded nmax's shipped bundle (Nmax::Native); run " \
                    "its specs alone: rspec --tag test_bundle spec/test_bundle"
    )
  end
end
