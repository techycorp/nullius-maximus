# frozen_string_literal: true

require_relative "shape"
require_relative "thrown"

module Nmax
  # What `t.clause` gives back: whether the clause passed, and its block's
  # value (nil when it failed).
  class ClauseResult
    attr_reader :value

    def initialize(passed, value)
      @passed = passed
      @value = value
      freeze
    end

    def passed?
      @passed
    end
  end

  # A run's record while its body runs (writer's call 2): its events and
  # errors in the binding's plain data, the clause depth, whether it is
  # sealed, and the exceptions it has recorded already (by identity), which
  # it never records again when they reach the body's end (TS's branding).
  class Live
    # The core's ID of a claim's one implicit clause, declared with `statement`.
    IMPLICIT = "statement"

    attr_reader :claim, :named, :events, :errors
    attr_accessor :depth

    def initialize(claim)
      @claim = claim.name.to_s
      @named = claim.statement ? nil : claim.clauses.map(&:name)
      @events = []
      @errors = []
      @depth = 0
      @sealed = false
      @marked = []
    end

    def seal!
      @sealed = true
    end

    def sealed?
      @sealed
    end

    def mark(error)
      @marked << error
    end

    def marked?(error)
      @marked.any? { |m| m.equal?(error) }
    end
  end

  # The run handle `t` a claim's body gets, bound to one run's record:
  # `t.clause(:K) { … }` for a declared clause, `t.asserting { … }` for a
  # claim's implicit clause. Each call appends an event (the clause, its
  # site, passed or failed with its cause and place); what isn't an assertion
  # failure errors the run. Once the run ended, each raises Nmax::Error and
  # records nothing. This file holds the handle alone: its frames are left
  # out of a run's backtrace (Thrown.backtrace).
  class Handle
    def initialize(live)
      @live = live
      freeze
    end

    # An assertion failure in the block fails clause `name`, and the body
    # goes on; anything else that isn't propagated errors the run and is
    # raised again. A nested call is flagged and asserts for the outer clause.
    def clause(name, &)
      live = @live
      k = Shape.key_name(name)
      raise Nmax::Error, "nmax: clause #{k} asserted after its run ended" if live.sealed?

      site = Thrown.site
      unless name.is_a?(Symbol) && live.named&.include?(k)
        live.errors << { kind: :undeclared_clause, claim: live.claim, clause: k }
        raise refused(live, "t.clause(#{k})")
      end
      if live.depth.positive?
        live.errors << { kind: :nested_clause, clause: k }
        return ClauseResult.new(true, yield)
      end

      asserted(live, k, site, &)
    end

    # The implicit clause: a failure is recorded and raised again, ending
    # the run unless the body rescues it.
    def asserting
      live = @live
      raise Nmax::Error, "nmax: t.asserting asserted after its run ended" if live.sealed?

      site = Thrown.site
      implicit = live.named.nil?
      live.errors << { kind: :unnamed_asserting } unless implicit
      begin
        value = yield
      rescue Exception => e # rubocop:disable Lint/RescueException
        raise if live.marked?(e) || Thrown.propagates?(e)

        asserting_raised(live, site, e)
        raise
      end
      live.events << passed(Live::IMPLICIT, site) if implicit
      value
    end

    private

    # Records what `t.asserting`'s block raised: an assertion failure fails
    # the implicit clause (a claim with clauses has none); anything else
    # errors the run. Either way it is marked, to be raised again.
    def asserting_raised(live, site, error)
      if !Thrown.assertion?(error)
        live.errors << not_a_failure("t.asserting", error)
      elsif live.named.nil?
        live.events << failed(Live::IMPLICIT, site, error)
      end
      live.mark(error)
    end

    def asserted(live, clause, site)
      live.depth += 1
      begin
        value = yield
      rescue Exception => e # rubocop:disable Lint/RescueException
        raise if live.marked?(e) || Thrown.propagates?(e)

        if Thrown.assertion?(e)
          live.events << failed(clause, site, e)
          return ClauseResult.new(false, nil)
        end
        live.errors << not_a_failure("clause #{clause}", e)
        live.mark(e)
        raise
      ensure
        live.depth -= 1
      end
      live.events << passed(clause, site)
      ClauseResult.new(true, value)
    end

    def passed(clause, site)
      { clause: clause, site: site, outcome: { kind: :passed } }
    end

    def failed(clause, site, error)
      { clause: clause, site: site, outcome: { kind: :failed, cause: Thrown.cause(error), at: Thrown.place(error) } }
    end

    def not_a_failure(who, error)
      { kind: :cause, text: "#{who}: the assertion raised #{Thrown.cause(error)}, not an assertion failure" }
    end

    # A refused call's error: its cause is in the run's record already.
    def refused(live, what)
      error = Nmax::Error.new("nmax: #{what}: the run is errored (its cause is in the claim's report)")
      live.mark(error)
      error
    end
  end
end
