# frozen_string_literal: true

module Nmax
  # The texts made in Ruby about a raised exception, and how a run sorts it
  # (writer's call 3). An assertion failure is an
  # RSpec::Expectations::ExpectationNotMetError (aggregate_failures' included)
  # or a Minitest::Assertion that isn't a Minitest::Skip, each checked only
  # if defined (spec/trusted/rspec_failures_claim_spec.rb). Inside a clause,
  # a StandardError, ScriptError or SystemStackError errors the run;
  # anything else propagates (an Interrupt, SystemExit, rspec-mocks'
  # MockExpectationError, a magnus panic's `fatal`). Places and sites are the
  # first frame outside nmax's lib and RSpec's own libraries, `file:line`,
  # relative to the working directory when inside it. Needs no native code.
  module Thrown
    LIB = "#{File.expand_path('..', __dir__)}/".freeze
    # RSpec's own frames, as rspec-core's CallerFilter names them.
    RSPEC = %r{/lib/rspec/(?:core|mocks|expectations|support|matchers|rails)(?:\.rb|/)}
    ASSERTIONS = ["RSpec::Expectations::ExpectationNotMetError", "Minitest::Assertion"].freeze
    ERRORS = [StandardError, ScriptError, SystemStackError].freeze

    module_function

    def assertion?(error)
      return false if defined_class("Minitest::Skip")&.===(error)

      ASSERTIONS.any? { |name| defined_class(name)&.===(error) }
    end

    # Neither an assertion failure nor an error: a run never records it.
    def propagates?(error)
      !assertion?(error) && ERRORS.none? { |c| c === error } # rubocop:disable Style/CaseEquality
    end

    # `Class::Name: message`, stripped; the name alone for an empty message.
    def cause(error)
      name = error.class.name || error.class.inspect
      message = error.message.to_s.strip
      message.empty? ? name : "#{name}: #{message}"
    rescue Exception # rubocop:disable Lint/RescueException
      "#{name} (its message can't be shown)"
    end

    # Where `error` was raised: its first frame outside nmax and RSpec.
    def place(error)
      frame = (error.backtrace_locations || []).find { |l| !hidden?(l) }
      frame && "#{shown(path_of(frame))}:#{frame.lineno}"
    end

    # `error`'s frames from the top down to the first of nmax's runner
    # frames (the code that called the factory, the body or close), the run
    # handle's left out: `at <label> (<file>:<line>)` each; nil when none is left.
    def backtrace(error)
      frames = error.backtrace_locations || []
      runner = frames.index { |l| nmax?(l) && !handle?(l) }
      kept = (runner ? frames.first(runner) : frames).reject { |l| handle?(l) }
      lines = kept.map { |l| "at #{l.label} (#{shown(path_of(l))}:#{l.lineno})" }
      lines.empty? ? nil : lines.join("\n")
    end

    # An assertion's site: the first frame of the caller's stack outside nmax.
    def site
      frame = caller_locations(1).find { |l| !nmax?(l) }
      frame && "#{shown(path_of(frame))}:#{frame.lineno}"
    end

    # A file as reports show it: relative to the working directory when inside it.
    def shown(path)
      cwd = "#{Dir.pwd}/"
      path.start_with?(cwd) ? path.delete_prefix(cwd) : path
    end

    def defined_class(name)
      Object.const_defined?(name) ? Object.const_get(name) : nil
    end

    def path_of(location)
      location.absolute_path || location.path
    end

    def nmax?(location)
      path_of(location).start_with?(LIB)
    end

    def handle?(location)
      path_of(location) == "#{LIB}nmax/handle.rb"
    end

    def hidden?(location)
      path = path_of(location)
      path.start_with?(LIB) || path.match?(RSPEC) || path.start_with?("<internal:")
    end
  end
end
