# frozen_string_literal: true

require_relative "allowance"
require_relative "errors"
require_relative "strict_inventory"
require_relative "thrown"
require_relative "webmock_state"

module Nmax
  # Strict mode on webmock (the archive's ruby-wrapper plan, "Strict
  # mode"; S1 c, S4 a): a module prepended to WebMock::StubRegistry refuses a
  # stub installed outside the allowance, through both of the registry's
  # hook points (spec/trusted/webmock_routes_claim_spec.rb), and the canary
  # proves the hook works on the webmock loaded. nmax/rspec installs the
  # hook (Nmax::StrictRSpec); with webmock not loaded, nothing is hooked.
  # Not hooked (§8): a write to the registry's lists that bypasses its API.
  module Strict
    LIBRARY = "webmock"
    CANARY_URL = "http://nmax-strict-mode-canary.invalid/"
    UNRECORDED = :__nmax_strict_unrecorded

    # The hook over the registry's two methods.
    module Hook
      def register_request_stub(stub)
        Strict.check!
        super
      end

      def register_global_stub(*args, &)
        Strict.check!
        super
      end
    end

    @refusals = []
    @lock = Mutex.new
    @running = nil

    class << self
      # The example running now (set by Nmax::StrictRSpec), to which a refusal
      # is charged: process-wide, so a thread the example starts is charged to it.
      attr_accessor :running

      def loaded?
        WebMockState.loaded?
      end

      def hooked?
        loaded? && ::WebMock::StubRegistry.ancestors.include?(Hook)
      end

      # Prepends the hook, once, after the inventory's check.
      def install!
        return unless loaded? && !hooked?

        StrictInventory.check!
        ::WebMock::StubRegistry.prepend(Hook)
      end

      # Raises the refusal unless the allowance is open; records it first.
      def check!
        return if Allowance.allowed?

        error = StrictModeError.new(Native.strict_refusal(LIBRARY, site))
        @lock.synchronize { @refusals << [running, error] } unless Thread.current[UNRECORDED]
        raise error
      end

      # The stub's call site: the first frame outside webmock's lib and nmax's.
      def site
        lib = webmock_lib
        frame = caller_locations(2).find do |l|
          path = Thrown.path_of(l)
          !(path.start_with?(Thrown::LIB) || path.start_with?("#{lib}/webmock/") || path == "#{lib}/webmock.rb" ||
            path.start_with?("<internal:"))
        end
        frame ? "#{Thrown.shown(Thrown.path_of(frame))}:#{frame.lineno}" : "an unknown place"
      end

      def webmock_lib
        File.dirname(::WebMock::StubRegistry.instance_method(:reset!).source_location.first, 2)
      end

      # The refusals recorded, each [example or nil, error], taken out.
      def take_refusals
        @lock.synchronize { @refusals.slice!(0..) }
      end

      # The refusals recorded for `example`, left in.
      def refusals_of(example)
        @lock.synchronize { @refusals.select { |(e, _)| e.equal?(example) }.map(&:last) }
      end

      # Each route through the hook outside any allowance must be refused;
      # one that installs is removed, and the run refused.
      def canary!
        bypassed = Allowance.forbidding do
          unrecorded { canary_routes.filter_map { |route, call| bypass(route, call) } }
        end
        return if bypassed.empty?

        raise Nmax::Error, "nmax: strict mode can't hook webmock #{::WebMock::VERSION}: #{bypassed.join('; ')}"
      end

      def canary_routes
        { "WebMock::API.stub_request" => -> { ::WebMock::API.stub_request(:get, CANARY_URL) },
          "WebMock.globally_stub_request" => -> { ::WebMock.globally_stub_request { |_request| nil } } }
      end

      # Why `route` failed the canary, or nil when it was refused.
      def bypass(route, call)
        saved = WebMockState.state
        begin
          call.call
        rescue StrictModeError
          return nil
        rescue StandardError => e
          WebMockState.restore(saved)
          return "#{route} raised #{Thrown.cause(e)} outside a factory, not strict mode's refusal"
        end
        WebMockState.restore(saved)
        "#{route} bypassed it"
      end

      def unrecorded
        Thread.current[UNRECORDED] = true
        yield
      ensure
        Thread.current[UNRECORDED] = nil
      end

      # Refuses the run when stubs are in the registry before it starts.
      def held!
        registry = ::WebMock::StubRegistry.instance
        stubs = registry.request_stubs.length
        globals = registry.global_stubs.values.sum(&:length)
        return if (stubs + globals).zero?

        raise Nmax::Error, "nmax: strict mode found #{stubs} webmock request stub#{'s' unless stubs == 1} and " \
                           "#{globals} global stub#{'s' unless globals == 1} already installed when the run " \
                           "started, outside any stand-in's factory: a file installs them while it loads (or a " \
                           "library such as VCR does); install them in a stand-in's factory (`Nmax.stand_in`), " \
                           "or an own-code stand-in's (`Nmax.own_stand_in`) for our own code"
      end
    end
  end
end
