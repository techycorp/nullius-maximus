# frozen_string_literal: true

require_relative "handle"
require_relative "records"
require_relative "thrown"
require_relative "allowance"
require_relative "webmock_state"

module Nmax
  # One run, as both tiers make it (Python's `_runs.py`): the factory, the
  # body on a fresh handle, the value's close; and the stand-in a planned
  # run names.
  module Runs
    OK = { kind: :ok }.freeze

    module_function

    # The wrong worlds `claim` names: its statement's `fails_if`, or every
    # clause's.
    def wrong_worlds(claim)
      claim.statement ? claim.fails_if : claim.clauses.flat_map(&:fails_if)
    end

    # The stand-in named `world` among those `claim` names.
    def stand_in(claim, world)
      found = (claim.faithful + wrong_worlds(claim)).find { |w| w.is_a?(StandIn) && w.name.to_s == world }
      raise Nmax::Error, "nmax: internal: no stand-in #{world} for a planned run of #{claim.name}" unless found

      found
    end

    # One run on a fresh value: the factory, the body, the value's close. A
    # factory that raises leaves no row, as does a value `refused` names (a
    # String; that value isn't closed); a close that raises spoils the run
    # (the core joins it after the run's cause). What propagates closes the
    # value first, and wins over what its close raises.
    def run_on(claim, run, factory, context, refused: nil)
      WebMockState.around_run { made_and_run(claim, run, factory, context, refused) }
    end

    # A stand-in's (or `unreachable`'s) factory, run inside strict mode's allowance.
    def allowed(factory)
      -> { Allowance.allowing { factory.call } }
    end

    def made_and_run(claim, run, factory, context, refused)
      value, row = made(run, factory, refused)
      return row if row

      begin
        live, body_end = run_body(claim, value, context)
      rescue Exception # rubocop:disable Lint/RescueException
        close_ending(value)
        raise
      end
      dispose, close_end = close(value)
      last = close_end || body_end
      { run: run, result: { kind: :rows, events: live.events, errors: live.errors }, dispose: dispose,
        at: last && Thrown.place(last), backtrace: last && Thrown.backtrace(last) }
    end

    # The factory's value, or the row a factory that raised, or a refused
    # value, leaves.
    def made(run, factory, refused)
      value = factory.call
      why = refused&.call(value)
      why ? [nil, refused_row(run, why)] : [value, nil]
    rescue Exception => e # rubocop:disable Lint/RescueException
      raise if Thrown.propagates?(e)

      [nil, no_row(run, e)]
    end

    def no_row(run, error)
      { run: run, result: { kind: :no_row, reason: { kind: :factory_failed, message: Thrown.cause(error) } },
        dispose: OK, at: Thrown.place(error), backtrace: Thrown.backtrace(error) }
    end

    def refused_row(run, why)
      { run: run, result: { kind: :no_row, reason: { kind: :factory_failed, message: why } }, dispose: OK, at: nil,
        backtrace: nil }
    end

    # Runs the body on `value` with a fresh handle; seals the record when it
    # returns or raises. What the handle hasn't recorded already errors the run.
    def run_body(claim, value, context)
      live = Live.new(claim)
      t = Handle.new(live)
      begin
        context ? context.instance_exec(value, t, &claim.body) : claim.body.call(value, t)
      rescue Exception => e # rubocop:disable Lint/RescueException
        live.seal!
        raise if Thrown.propagates?(e)

        live.errors << { kind: :threw, message: Thrown.cause(e) } unless live.marked?(e)
        return [live, e]
      end
      live.seal!
      [live, nil]
    end

    # Ends the value (writer's call 4): its `close`, if it has one.
    def close(value)
      value.close if Kernel === value && value.respond_to?(:close) # rubocop:disable Style/CaseEquality
      [OK, nil]
    rescue Exception => e # rubocop:disable Lint/RescueException
      raise if Thrown.propagates?(e)

      [{ kind: :threw, message: Thrown.cause(e) }, e]
    end

    # Ends the value while something propagates (PY6's teardown rule): what
    # its close raises never replaces what ends the run.
    def close_ending(value)
      close(value)
    rescue Exception # rubocop:disable Lint/RescueException
      nil
    end
  end
end
