# frozen_string_literal: true

require "net/http"

# What `WebMock.reset!` clears, as nmax's snapshot relies on it
# (the archive's ruby-wrapper plan, "Strict mode"): webmock 3.42.0
# required and enabled in this process for each example, Net::HTTP as the
# client, Ruby 3.3.5. `world` is the world: nil for webmock as installed; the
# red sets it (a patch, reverted) to a stand-in `reset!` on the registry's
# instance that clears its global stubs too.

# Claim:    in webmock 3.42.0, `WebMock.reset!` leaves a global stub (`WebMock.globally_stub_request`) answering
#           requests (KEEPS_GLOBAL).
# Scope:    real use: Net::HTTP through webmock's adapter; `WebMock.reset!` as webmock/rspec calls it after each
#           example.
# Relied on by: `Nmax::WebMockState.around_run` (lib/nmax/webmock_state.rb), whose snapshot (`.state`,
#           `.restore`) reads and puts back the global stubs itself, since the reset between examples doesn't
#           remove them; and `Nmax::Strict.held!` (lib/nmax/strict.rb), the check for stubs held when the run
#           starts, which counts global stubs.
# Fails if: `reset!` clears the global stubs as it does the request stubs (world :clears_globals): the request
#           after it is refused (WebMock::NetConnectNotAllowedError), not answered.
# Control:  the global stub answers before the reset, and a request stub installed beside it no longer answers
#           after (`reset!` did run).
RSpec.describe "WebMock.reset!" do
  world = nil
  global_url = "http://nmax.invalid/global"
  local_url = "http://nmax.invalid/local"

  before(:context) do
    require "webmock"
    @registry = WebMock::StubRegistry.instance
  end

  before do
    WebMock.enable!
    registry = @registry
    @registry.define_singleton_method(:reset!) { super().tap { registry.global_stubs.clear } } if world
  end

  after do
    @registry.singleton_class.send(:remove_method, :reset!) if @registry.singleton_methods.include?(:reset!)
    WebMock.reset!
    @registry.global_stubs.clear
    WebMock.disable!
  end

  def body(url)
    Net::HTTP.get(URI(url))
  rescue WebMock::NetConnectNotAllowedError
    :refused
  end

  it "keeps a global stub answering (KEEPS_GLOBAL)" do
    WebMock.globally_stub_request { |r| { body: "global" } if r.uri.path == "/global" }
    WebMock.stub_request(:get, local_url).to_return(body: "local")
    expect([body(global_url), body(local_url)]).to eq(%w[global local])
    WebMock.reset!
    expect(body(local_url)).to eq(:refused)
    expect(body(global_url)).to eq("global")
  end
end
