# frozen_string_literal: true

require_relative "errors"

module Nmax
  # Strict mode's inventory of webmock (PY8's of `responses`): checked when
  # strict mode hooks webmock, before the hook goes in. The stub entry points
  # (WebMock::StubRegistry's and WebMock::API's public methods, WebMock's own
  # module methods) must be exactly those of webmock 3.42.0, so an upgrade
  # can't add a route strict mode doesn't hook; the hooked methods must take
  # 3.42.0's parameters; and every internal strict mode reads or calls
  # (WebMockState's state, restore and net connect; the `reset!`,
  # `enable!` and `disable!` webmock/rspec calls) must be there. Any other version passes only if it has all the same.
  module StrictInventory
    KNOWN = "3.42.0"
    # Each surface's public methods, exactly.
    EXACT = {
      "WebMock::StubRegistry" => %i[global_stubs register_global_stub register_request_stub registered_request?
                                    remove_request_stub request_stubs request_stubs= reset! response_for_request],
      "WebMock::API" => %i[a_request assert_not_requested assert_requested executed_requests hash_excluding
                           hash_including refute_requested remove_request_stub reset_executed_requests!
                           stub_http_request stub_request],
      "WebMock" => %i[after_request allow_net_connect! disable! disable_net_connect! disallow_net_connect! enable!
                      enable_net_connect! globally_stub_request hide_body_diff! hide_stubbing_instructions! included
                      net_connect_allowed? net_connect_allowed_by_settings? net_connect_explicit_allowed?
                      net_http_connect_on_start? print_executed_requests registered_request? request reset!
                      reset_callbacks reset_webmock show_body_diff! show_body_diff? show_stubbing_instructions!
                      show_stubbing_instructions? version]
    }.freeze
    # Public methods strict mode reads or calls, beyond EXACT's.
    NEEDED = {
      "WebMock::RequestRegistry" => %i[executed_requests put reset!],
      "WebMock::Config" => %i[allow allow= allow_localhost allow_localhost= allow_net_connect allow_net_connect=
                              net_http_connect_on_start net_http_connect_on_start=]
    }.freeze
    # The hooked methods' parameters, as Method#parameters gives them.
    HOOKED = {
      register_request_stub: [%i[req stub]],
      register_global_stub: [%i[opt order], %i[block block]]
    }.freeze

    # The names VCR's `hook_into :webmock` adds to WebMock, around
    # `net_connect_allowed?`.
    VCR = %i[net_connect_allowed_with_vcr? net_connect_allowed_without_vcr?].freeze

    module_function

    # Raises Nmax::Error naming VCR when it is hooked into webmock (a
    # documented refusal: its stubs go in outside any stand-in), else naming
    # every difference, unless there is none.
    def check!
      vcr = (VCR & public_methods_of("WebMock")).sort
      unless vcr.empty?
        raise Nmax::Error, "nmax: strict mode can't hook webmock #{version}: VCR is hooked into it (WebMock has " \
                           "#{vcr.join(', ')}, VCR's names); nmax refuses VCR, which installs its stubs outside any " \
                           "stand-in's factory"
      end
      found = problems
      return if found.empty?

      raise Nmax::Error, "nmax: strict mode can't hook webmock #{version}: #{found.join('; ')}; strict mode knows " \
                         "webmock #{KNOWN}'s stub entry points and the internals it reads, and a name missing, " \
                         "added or changed could let a stub bypass it (use webmock #{KNOWN}, or an nmax that knows " \
                         "this version)"
    end

    def version
      ::WebMock.const_defined?(:VERSION) ? ::WebMock::VERSION : "(no WebMock::VERSION)"
    end

    def problems
      exact = EXACT.flat_map { |name, known| exact_problems(name, known) }
      needed = NEEDED.flat_map { |name, known| missing(name, public_methods_of(name), known) }
      exact + needed + hooked_problems
    end

    def public_methods_of(name)
      return ::WebMock.singleton_methods(false) if name == "WebMock"

      Object.const_get(name).public_instance_methods(false)
    end

    def exact_problems(name, known)
      have = public_methods_of(name)
      extra = (have - known).sort
      problems = missing(name, have, known)
      return problems if extra.empty?

      added = "has #{extra.join(', ')}, which nmax doesn't know"
      problems.empty? ? ["#{name} #{added}"] : ["#{problems.pop}, and #{added}", *problems]
    end

    def missing(name, have, known)
      gone = (known - have).sort
      gone.empty? ? [] : ["#{name} has no #{gone.join(', ')}"]
    end

    def hooked_problems
      registry = ::WebMock::StubRegistry
      HOOKED.filter_map do |method, params|
        next unless registry.public_method_defined?(method, false)

        have = registry.instance_method(method).parameters
        next if have == params

        "WebMock::StubRegistry##{method} takes (#{shown(have)}), not (#{shown(params)})"
      end
    end

    # Parameters as written: `stub`, `order = …` for an optional one, `&block`.
    def shown(params)
      params.map do |kind, name|
        { req: name.to_s, opt: "#{name} = …", rest: "*#{name}", key: "#{name}: …", keyreq: "#{name}:",
          keyrest: "**#{name}", block: "&#{name}" }.fetch(kind, "#{kind} #{name}")
      end.join(", ")
    end
  end
end
