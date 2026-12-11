# frozen_string_literal: true

require "net/http"
require_relative "../support/local_http"

# The main suite's process loads webmock before any example, not enabled, so
# in-process specs reach nmax's webmock branches (Nmax::WebMockState) whatever
# the seed; the trusted webmock claims enable it around their own examples.
# Child rspec runs have their own spec_helper.
RSpec.describe "the suite's setup", :pure do
  it "has webmock loaded before any example runs" do
    expect(defined?(WebMock::StubRegistry)).to eq("constant")
  end

  # Enabled, webmock records every request it sees, net connect allowed or
  # not, and refuses one when net connect isn't allowed; disabled, it sees none.
  it "leaves webmock disabled: a request reaches a local server and webmock records nothing" do
    LocalHTTP.serve("answered") do |url|
      expect(Net::HTTP.get(URI(url))).to eq("answered")
      expect(WebMock::RequestRegistry.instance.times_executed(WebMock::RequestPattern.new(:get, url))).to eq(0)
    end
  end
end
