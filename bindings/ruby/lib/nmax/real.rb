# frozen_string_literal: true

require_relative "runs"
require_relative "shape"
require_relative "thrown"
require_relative "webmock_state"

module Nmax
  # The real tier (Decisions 33, 37 and 43; TS's `realTier`, Python's
  # `_real.py`): one real value, made by the subject's `real`; its version
  # probe, once, on that value, before any run; each run in `plan`'s order
  # (the control, the real run, perturbations, in-process runs) while it
  # lives; then its close. The core decides what to skip (`real_skip`),
  # what a failed `real` or a close that raised leaves, and the version
  # check (`judge_real`). What propagates closes the real value first, and
  # wins over what its close raises.
  module RealTier
    # Values nothing can mutate, by exact class (Ruby hands the same object
    # on for them, an immediate or a frozen literal, and no copy is wanted),
    # with no instance variables and no singleton methods: a frozen String
    # can still hold a mutable object in an instance variable, or reach one
    # through a singleton method (the review's S2). Each is read through
    # Kernel's or BasicObject's own method, so the value can't answer for
    # itself.
    IMMUTABLE = [NilClass, TrueClass, FalseClass, Integer, Float, Symbol].freeze
    CLASS_OF = Kernel.instance_method(:class)
    FROZEN = Kernel.instance_method(:frozen?)
    IVARS = Kernel.instance_method(:instance_variables)
    SINGLETON_METHODS = Kernel.instance_method(:singleton_methods)
    SAME = BasicObject.instance_method(:equal?)

    # What every run of a claim's real tier shares: the claim, its
    # neighbourhood, what bodies run on, and who gets each run's name.
    Setting = Struct.new(:claim, :neighbourhood, :context, :announce)

    module_function

    # The real tier's runs, as passed to the core, and its judgement.
    def run(setting, planned, declared)
      claim = setting.claim
      begin
        real = WebMockState.net_connect { claim.subject.real.call }
      rescue Exception => e # rubocop:disable Lint/RescueException
        raise if Thrown.propagates?(e)

        return without_real_value(setting, declared, e)
      end
      begin
        probe = WebMockState.net_connect { probe(claim.subject, real) }
        runs = runs(setting, planned, real)
      rescue Exception # rubocop:disable Lint/RescueException
        WebMockState.net_connect { Runs.close_ending(real) }
        raise
      end
      dispose, ended = WebMockState.net_connect { Runs.close(real) }
      made = { kind: :made, dispose: dispose, at: ended && Thrown.place(ended),
               backtrace: ended && Thrown.backtrace(ended) }
      [runs, Native.judge_real(setting.neighbourhood, made, runs, { declared: declared, probe: probe })]
    end

    # `real` raised: no run happens, and the probe isn't called.
    def without_real_value(setting, declared, error)
      failed = { kind: :failed, message: Thrown.cause(error), at: Thrown.place(error),
                 backtrace: Thrown.backtrace(error) }
      probe = setting.claim.subject.version_probe ? { kind: :not_run } : { kind: :no_probe }
      [[], Native.judge_real(setting.neighbourhood, failed, [], { declared: declared, probe: probe })]
    end

    # The subject's version probe on the real value: its answer as given,
    # or why it failed (it raised, or answered something not a String).
    def probe(subject, real)
      probe = subject.version_probe
      return { kind: :no_probe } unless probe

      begin
        answer = probe.call(real)
      rescue Exception => e # rubocop:disable Lint/RescueException
        raise if Thrown.propagates?(e)

        return { kind: :failed, message: Thrown.cause(e), at: Thrown.place(e) }
      end
      return { kind: :answered, answer: answer } if answer.is_a?(String)

      { kind: :failed, message: "answered #{Shape.found(answer)}, not a string", at: nil }
    end

    # Each planned run on the real value, or the core's reason to skip it.
    def runs(setting, planned, real)
      planned.each_with_object([]) do |p, runs|
        run = p[:run]
        scheduled = Native.real_skip(setting.neighbourhood, run, runs)
        if scheduled[:kind] == :skip
          runs << { run: run, result: { kind: :no_row, reason: scheduled[:reason] }, dispose: Runs::OK, at: nil,
                    backtrace: nil }
          next
        end
        setting.announce&.call(Native.announce(setting.claim.name.to_s, run))
        runs << real_run(setting, run, real)
      end
    end

    # One real-tier run while the real value lives.
    def real_run(setting, run, real)
      claim = setting.claim
      context = setting.context
      case run[:kind]
      when :control then WebMockState.net_connect { on_real_value(claim.control, run, real, context) }
      when :real then WebMockState.net_connect { on_real_value(claim, run, real, context) }
      when :perturbation
        p = perturbation(claim, run[:perturbation])
        factory = -> { p.factory.call(real) }
        WebMockState.net_connect { Runs.run_on(claim, run, factory, context, refused: own_value(p, real)) }
      when :in_process then Runs.run_on(claim, run, Runs.allowed(Runs.stand_in(claim, run[:world]).factory), context)
      else raise Nmax::Error, "nmax: internal: a #{run[:kind]} run in the real tier of #{claim.name}"
      end
    end

    # A run of `claim`'s body (or its control's) on the real value itself, not closed.
    def on_real_value(claim, run, real, context)
      live, body_end = WebMockState.around_run { Runs.run_body(claim, real, context) }
      { run: run, result: { kind: :rows, events: live.events, errors: live.errors }, dispose: Runs::OK,
        at: body_end && Thrown.place(body_end), backtrace: body_end && Thrown.backtrace(body_end) }
    end

    # The perturbation named `world` among those `claim` names.
    def perturbation(claim, world)
      wrong = claim.statement ? claim.fails_if : claim.clauses.flat_map(&:fails_if)
      found = wrong.find { |w| w.is_a?(Perturbation) && w.name.to_s == world }
      raise Nmax::Error, "nmax: internal: no perturbation #{world} for a planned run of #{claim.name}" unless found

      found
    end

    # Refuses a perturbation's value that is the real value itself
    # (Decision 37: a perturbation makes a new value). The refusal comes after
    # the factory ran, so a mutation it made has already reached the real
    # value and carries into later runs. One nothing can mutate may be
    # passed on (a perturbation that changes the environment and gives back
    # the URL it was given). A copy passes; a mutated real value returned as a copy, or
    # a copy sharing what the real value's close ends, isn't detected.
    def own_value(perturbation, real)
      lambda do |value|
        next nil unless SAME.bind_call(real, value) && !immutable?(real)

        "perturbation #{perturbation.name} returned the real value itself; a perturbation must return a new value"
      end
    end

    def immutable?(value)
      return false unless Kernel === value # rubocop:disable Style/CaseEquality -- a BasicObject has no class

      klass = CLASS_OF.bind_call(value)
      return false unless IMMUTABLE.include?(klass) || (klass == String && FROZEN.bind_call(value))

      IVARS.bind_call(value).empty? && SINGLETON_METHODS.bind_call(value).empty?
    end
  end
end
