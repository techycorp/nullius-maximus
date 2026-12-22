# frozen_string_literal: true

require "net/http"
require_relative "../../lib/nmax/webmock_state"

# What a snapshot of webmock's state and its restore do, as nmax's runs rely
# on them (the archive's ruby-wrapper plan, "Strict mode", "Runs and
# webmock's state"): webmock 3.42.0 required and enabled in this process for
# each example (`WebMock.enable!`, disabled after), Net::HTTP as the client,
# Ruby 3.3.5. The read and the restore are nmax's own,
# `Nmax::WebMockState.state` and `.restore`, called here.
# `world` is the world: nil for webmock as installed; a clause's red sets it
# (a patch, reverted) to a stand-in on the registry's instance for a webmock
# that keeps that state somewhere the read or the restore doesn't reach.

# Claim:    in webmock 3.42.0, `WebMock::StubRegistry.instance.request_stubs`, copied and later assigned back with
#           `request_stubs=`, removes from what answers a request a stub installed in between, and the stub
#           installed before answers again (REQUEST_STUBS); `global_stubs`, each list copied and later put back
#           into the same Hash with `replace`, likewise removes a global stub installed in between
#           (GLOBAL_STUBS); `WebMock::RequestRegistry.instance.executed_requests`, read and later put back with
#           `reset!` and one `put` per request, makes `have_requested` count the requests made before the read,
#           repeats included, and not those made in between (REQUESTS).
# Scope:    real use: Net::HTTP through webmock's adapter, stubs installed with `stub_request` and
#           `WebMock.globally_stub_request`, the count read with webmock's `have_requested` matcher.
# Relied on by: `Nmax::WebMockState.state` and `.restore` (lib/nmax/webmock_state.rb), through `.around_run`
#           around each run (`Nmax::Runs.run_on`, lib/nmax/runs.rb; `Nmax::RealTier.on_real_value`,
#           lib/nmax/real.rb), so a run never sees another run's stubs and `have_requested` never counts another
#           run's requests; and `Nmax::Strict.bypass` (lib/nmax/strict.rb), which puts back what a canary route
#           installed.
# Fails if: (REQUEST_STUBS) the lookup reads a list other than the one `request_stubs=` assigns (world
#           :stubs_elsewhere): the stub installed in between still answers; (GLOBAL_STUBS) `global_stubs` hands
#           out a copy, so `replace` changes nothing the lookup reads (world :globals_copied): the global stub
#           still answers; (REQUESTS) `executed_requests` gives each distinct request once (world
#           :requests_unique), the nearest wrong model of a counter keyed by request: the count put back is 1,
#           not 2.
# Control:  each clause first asserts the in-between state took effect (the new stub answers, the count is 3).
RSpec.describe "webmock's state, read and put back" do
  world = nil
  url = "http://nmax.invalid/state"

  define_method(:world) { world }
  define_method(:url) { url }

  before(:context) do
    require "webmock"
    require "webmock/rspec/matchers"
    self.class.include(WebMock::Matchers)
    @registry = WebMock::StubRegistry.instance
    @requests = WebMock::RequestRegistry.instance
  end

  before do
    WebMock.enable!
    install_world
  end

  after do
    %i[request_stubs= global_stubs executed_requests].each do |m|
      [@registry, @requests].each { |o| o.singleton_class.send(:remove_method, m) if o.singleton_methods.include?(m) }
    end
    WebMock.reset!
    @registry.global_stubs.clear
    WebMock.disable!
  end

  def install_world
    case world
    when :stubs_elsewhere
      @registry.define_singleton_method(:request_stubs=) { |list| @elsewhere = list }
    when :globals_copied
      # The registry's own calls get its Hash; every other caller a copy.
      globals = @registry.global_stubs
      @registry.define_singleton_method(:global_stubs) do
        next globals if caller_locations(1, 1).first.path.end_with?("webmock/stub_registry.rb")

        globals.each_with_object(Hash.new { |h, k| h[k] = [] }) { |(k, v), copy| copy[k] = v.dup }
      end
    when :requests_unique
      @requests.define_singleton_method(:executed_requests) { super().uniq }
    end
  end

  def body
    Net::HTTP.get(URI(url))
  end

  it "puts back the request stubs: the stub installed in between no longer answers (REQUEST_STUBS)" do
    WebMock.stub_request(:get, url).to_return(body: "before")
    saved = Nmax::WebMockState.state
    WebMock.stub_request(:get, url).to_return(body: "in between")
    expect(body).to eq("in between")
    Nmax::WebMockState.restore(saved)
    expect(body).to eq("before")
  end

  it "puts back the global stubs: the global stub installed in between no longer answers (GLOBAL_STUBS)" do
    WebMock.stub_request(:get, url).to_return(body: "before")
    saved = Nmax::WebMockState.state
    WebMock.globally_stub_request { |_request| { body: "global" } }
    expect(body).to eq("global")
    Nmax::WebMockState.restore(saved)
    expect(body).to eq("before")
  end

  it "puts back the requests: have_requested counts those made before the read, repeats included (REQUESTS)" do
    WebMock.stub_request(:get, url).to_return(body: "ok")
    2.times { body }
    saved = Nmax::WebMockState.state
    body
    expect(WebMock).to have_requested(:get, url).times(3)
    Nmax::WebMockState.restore(saved)
    expect(WebMock).to have_requested(:get, url).twice
  end
end
