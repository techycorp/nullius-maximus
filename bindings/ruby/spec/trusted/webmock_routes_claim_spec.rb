# frozen_string_literal: true

# How webmock installs a stub, as strict mode's hook relies on it
# (the archive's ruby-wrapper plan, "Strict mode" and RB8's trusted
# base): webmock 3.42.0 required in this process (`require "webmock"`, not
# enabled: no request is made), Ruby 3.3.5. `bypass` is the world: nil for
# webmock as installed; a clause's red sets it to a route's replacement (a
# patch, reverted), the stand-in for a webmock release whose route writes
# the registry's lists itself.

# Claim:    in webmock 3.42.0, each public route that installs a stub (`stub_request` and `stub_http_request` as
#           methods of an object that includes WebMock::API, `WebMock::API.stub_request`, `WebMock.stub_request`,
#           `WebMock.globally_stub_request`) calls, exactly once, `register_request_stub` (the first four) or
#           `register_global_stub` (the last) on `WebMock::StubRegistry.instance` and no other of the two
#           (ROUTED), and the stub is then in that registry: its request stubs, or its global stubs (INSTALLED).
# Scope:    real use: the routes a consumer's spec calls; the registry's two methods are observed by a recorder on
#           the instance's singleton class, which calls the real method.
# Relied on by: Nmax::Strict's hook, a module prepended to WebMock::StubRegistry over those two methods, and its
#           canary, which removes a stub that bypassed it.
# Fails if: (ROUTED) a route writes `request_stubs` or `global_stubs` itself (bypass :direct): the recorder sees no
#           call; (INSTALLED) a route builds its stub and registers nothing (bypass :dropped): the registry is
#           empty. Considered, not modelled: routes added in a later webmock (the canary covers the two the plan
#           names; a new public route is a webmock update, this claim's version).
# Control:  ROUTED asserts the exact list of calls (one, the named method); INSTALLED asserts the count is one.
RSpec.describe "webmock's stub routes" do
  bypass = nil
  url = "http://nmax.invalid/routes"

  routes = {
    "stub_request on an object including WebMock::API" => [:request, ->(api) { api.stub_request(:get, url) }],
    "stub_http_request on an object including WebMock::API" =>
      [:request, ->(api) { api.stub_http_request(:get, url) }],
    "WebMock::API.stub_request" => [:request, ->(_api) { WebMock::API.stub_request(:get, url) }],
    "WebMock.stub_request" => [:request, ->(_api) { WebMock.stub_request(:get, url) }],
    "WebMock.globally_stub_request" => [:global, ->(_api) { WebMock.globally_stub_request { |_r| nil } }]
  }

  # The route as the world has it.
  define_method(:route) do |hook, call|
    case bypass
    when :direct
      lambda do |_api|
        registry = WebMock::StubRegistry.instance
        stub = WebMock::RequestStub.new(:get, url)
        hook == :request ? registry.request_stubs.insert(0, stub) : registry.global_stubs[:before_local_stubs] << stub
      end
    when :dropped then ->(_api) { WebMock::RequestStub.new(:get, url) }
    else call
    end
  end

  before(:context) do
    require "webmock"
    @registry = WebMock::StubRegistry.instance
    @api = Class.new { include WebMock::API }.new
  end

  after do
    WebMock.reset!
    @registry.global_stubs.clear
  end

  # The registry's calls to its two methods while the block runs.
  def recorded
    calls = []
    @registry.define_singleton_method(:register_request_stub) do |stub|
      calls << :request
      super(stub)
    end
    @registry.define_singleton_method(:register_global_stub) do |*args, &block|
      calls << :global
      super(*args, &block)
    end
    yield
    calls
  ensure
    %i[register_request_stub register_global_stub].each { |m| @registry.singleton_class.send(:remove_method, m) }
  end

  def installed(hook)
    hook == :request ? @registry.request_stubs : @registry.global_stubs.values.flatten
  end

  routes.each do |name, (hook, call)|
    it "#{name} calls register_#{hook}_stub once, and nothing else (ROUTED)" do
      expect(recorded { route(hook, call).call(@api) }).to eq([hook])
    end

    it "#{name} leaves its stub in the registry (INSTALLED)" do
      expect(installed(hook)).to be_empty
      route(hook, call).call(@api)
      expect(installed(hook).length).to eq(1)
    end
  end
end
