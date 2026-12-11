# frozen_string_literal: true

module Nmax
  # webmock's state around nmax's runs (the archive's ruby-wrapper plan,
  # "Strict mode", "Runs and webmock's state"): each run's request stubs,
  # global stubs and requests are read and put back after it
  # (spec/trusted/webmock_state_claim_spec.rb; WebMock.reset! keeps global
  # stubs, webmock_reset_claim_spec.rb), and net connect is allowed only
  # around the runs that use the real value, its previous settings put back
  # after (webmock_net_connect_claim_spec.rb). With webmock not loaded, each
  # is a plain call: no `ensure` frame, which would let nmax's rescue see a
  # magnus panic (spec/trusted/rspec_real_panic_claim_spec.rb's scope).
  module WebMockState
    NET_CONNECT = %i[allow_net_connect allow_localhost allow net_http_connect_on_start].freeze

    module_function

    def loaded?
      Object.const_defined?(:WebMock) && ::WebMock.const_defined?(:StubRegistry)
    end

    # webmock's stubs and requests, or nil when it isn't loaded.
    def state
      return nil unless loaded?

      registry = ::WebMock::StubRegistry.instance
      { stubs: registry.request_stubs.dup, globals: registry.global_stubs.to_h { |o, l| [o, l.dup] },
        requests: ::WebMock::RequestRegistry.instance.executed_requests }
    end

    def restore(saved)
      return unless saved

      registry = ::WebMock::StubRegistry.instance
      registry.request_stubs = saved[:stubs].dup
      globals = registry.global_stubs
      globals.clear
      saved[:globals].each { |order, list| globals[order].replace(list) }
      requests = ::WebMock::RequestRegistry.instance
      requests.reset!
      saved[:requests].each { |request| requests.put(request) }
    end

    # Runs a run with webmock's state put back after it.
    def around_run
      return yield unless loaded?

      saved = state
      begin
        yield
      ensure
        restore(saved)
      end
    end

    # Runs the block with webmock's net connect allowed, then puts its
    # previous settings back.
    def net_connect
      return yield unless loaded?

      config = ::WebMock::Config.instance
      saved = NET_CONNECT.to_h { |s| [s, config.public_send(s)] }
      begin
        ::WebMock.allow_net_connect!
        yield
      ensure
        saved.each { |s, value| config.public_send(:"#{s}=", value) }
      end
    end
  end
end
