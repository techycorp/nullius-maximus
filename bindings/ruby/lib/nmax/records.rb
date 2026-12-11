# frozen_string_literal: true

require_relative "allowance"

module Nmax
  # What each declaration holds. Identity is the object (TS writer's call
  # 4): each gets an Integer key from one module counter when it is made,
  # and the binding's plain data names every declaration by its key. Every
  # record is frozen, its Arrays too.
  module Records
    @last_key = 0
    @lock = Mutex.new

    def self.next_key
      @lock.synchronize { @last_key += 1 }
    end
  end

  # A stand-in's or own-code stand-in's value in an ordinary example: its
  # factory run inside strict mode's allowance (Nmax::Allowance). With a
  # block, the value is yielded and then closed (writer's call 4: its
  # `close`, if it has one), and the block's result returned.
  module Makes
    def make
      value = Allowance.allowing { factory.call }
      return value unless block_given?

      begin
        result = yield value
      rescue Exception # rubocop:disable Lint/RescueException
        begin
          Makes.close(value)
        rescue Exception # rubocop:disable Lint/RescueException
          nil
        end
        raise
      end
      Makes.close(value)
      result
    end

    def self.close(value)
      value.close if Kernel === value && value.respond_to?(:close) # rubocop:disable Style/CaseEquality
    end
  end

  # A system our code relies on, made by `Nmax.subject`.
  class Subject
    attr_reader :key, :about, :real, :unreachable, :version_probe

    def initialize(about:, real:, unreachable:, version_probe:)
      @key = Records.next_key
      @about = about
      @real = real
      @unreachable = unreachable
      @version_probe = version_probe
      freeze
    end
  end

  # A stand-in for a subject, made by `Nmax.stand_in`.
  class StandIn
    include Makes

    attr_reader :key, :name, :subject, :factory, :depends_on

    def initialize(name:, subject:, factory:, depends_on:)
      @key = Records.next_key
      @name = name
      @subject = subject
      @factory = factory
      @depends_on = depends_on.freeze
      freeze
    end
  end

  # A stand-in for our own code (S4 a), made by `Nmax.own_stand_in`: no
  # subject and no claims, so never a claim's world.
  class OwnStandIn
    include Makes

    attr_reader :key, :name, :factory

    def initialize(name:, factory:)
      @key = Records.next_key
      @name = name
      @factory = factory
      freeze
    end
  end

  # The real subject set up differently, made by `Nmax.perturbation`.
  class Perturbation
    attr_reader :key, :name, :subject, :factory

    def initialize(name:, subject:, factory:)
      @key = Records.next_key
      @name = name
      @subject = subject
      @factory = factory
      freeze
    end
  end

  # The versions `Nmax.exact` names, opaque ones.
  class Exact
    attr_reader :values

    def initialize(values)
      @values = values.freeze
      freeze
    end
  end

  # One clause of a claim declared with `clauses:`: its name, text, the
  # clauses it needs (each once) and its wrong worlds.
  class Clause
    attr_reader :name, :text, :needs, :fails_if

    def initialize(name:, text:, needs:, fails_if:)
      @name = name
      @text = text
      @needs = needs.freeze
      @fails_if = fails_if.freeze
      freeze
    end
  end

  # A tested claim, made by `Nmax.claim`. `statement` is nil for a claim
  # with clauses, `clauses` empty for one with a statement; `fails_if` is a
  # statement claim's wrong worlds; `control` is nil for `control: :none`.
  class Claim
    attr_reader :key, :name, :subject, :statement, :clauses, :fails_if, :scope, :version, :depends_on, :control,
                :faithful, :body

    def initialize(**fields)
      @key = Records.next_key
      @name, @subject, @statement, @scope, @version, @control, @body =
        fields.values_at(:name, :subject, :statement, :scope, :version, :control, :body)
      @clauses, @fails_if, @depends_on, @faithful =
        fields.values_at(:clauses, :fails_if, :depends_on, :faithful).map(&:freeze)
      freeze
    end
  end

  # A belief taken without evidence, made by `Nmax.assumption`.
  class Assumption
    attr_reader :key, :name, :about, :statement, :context

    def initialize(name:, about:, statement:, context:)
      @key = Records.next_key
      @name = name
      @about = about
      @statement = statement
      @context = context
      freeze
    end
  end

  # A claim whose evidence is each source's exact quote, made by
  # `Nmax.source`. `sources` holds `{ url:, quote: }` Hashes.
  class SourceClaim
    attr_reader :key, :name, :about, :statement, :scope, :version, :depends_on, :sources

    def initialize(**fields)
      @key = Records.next_key
      @name, @about, @statement, @scope, @version = fields.values_at(:name, :about, :statement, :scope, :version)
      @depends_on = fields[:depends_on].freeze
      @sources = fields[:sources].map { |s| s.dup.freeze }.freeze
      freeze
    end
  end
end
