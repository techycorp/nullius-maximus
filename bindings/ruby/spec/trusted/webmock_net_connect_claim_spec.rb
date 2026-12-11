# frozen_string_literal: true

require "net/http"
require_relative "../support/local_http"

# How webmock's net connect setting is read and put back, as nmax's real
# tier relies on it (the archive's ruby-wrapper plan, "Strict mode",
# "Runs and webmock's state"): webmock 3.42.0 required and enabled in this
# process for the example, Net::HTTP as the client, a local server
# (LocalHTTP), Ruby 3.3.5. The read and the put back are written here as
# Nmax::Strict does them. `world` is the world: nil for webmock as
# installed; the red sets it (a patch, reverted) to a stand-in, prepended to
# WebMock's singleton class, for a webmock that keeps the setting outside
# WebMock::Config.

# Claim:    in webmock 3.42.0, `WebMock::Config.instance`'s `allow_net_connect`, `allow_localhost`, `allow` and
#           `net_http_connect_on_start`, read, then assigned back after `WebMock.allow_net_connect!`, make an
#           unstubbed request refused again (WebMock::NetConnectNotAllowedError) (RESTORED).
# Scope:    real use: Net::HTTP through webmock's adapter to a local server, from webmock's defaults (nothing
#           allowed), as under `webmock/rspec`.
# Relied on by: Nmax::Strict's net connect window, opened with `WebMock.allow_net_connect!` around the runs that
#           use the real value and closed by putting those four settings back.
# Fails if: `allow_net_connect!` records the setting outside WebMock::Config, which `net_connect_allowed?` reads
#           (world :setting_elsewhere): putting the four back leaves the request allowed, and it reaches the
#           server.
# Control:  the request is refused before `allow_net_connect!` and reaches the server under it.
RSpec.describe "webmock's net connect settings, read and put back" do
  world = nil
  settings = %i[allow_net_connect allow_localhost allow net_http_connect_on_start]

  before(:context) do
    require "webmock"
    next unless world

    WebMock.singleton_class.prepend(Module.new do
      def allow_net_connect!(*)
        @nmax_elsewhere = true
      end

      def net_connect_allowed?(*)
        @nmax_elsewhere || super
      end
    end)
  end

  before { WebMock.enable! }

  after { WebMock.disable! }

  def body(url)
    Net::HTTP.get(URI(url))
  rescue WebMock::NetConnectNotAllowedError
    :refused
  end

  it "refuses an unstubbed request again once the four settings are put back (RESTORED)" do
    config = WebMock::Config.instance
    LocalHTTP.serve("real") do |url|
      expect(body(url)).to eq(:refused)
      saved = settings.to_h { |s| [s, config.public_send(s)] }
      WebMock.allow_net_connect!
      expect(body(url)).to eq("real")
      saved.each { |s, value| config.public_send(:"#{s}=", value) }
      expect(body(url)).to eq(:refused)
    end
  end
end
