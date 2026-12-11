# frozen_string_literal: true

require_relative "errors"
require_relative "records"
require_relative "shape"
require_relative "registration"
require_relative "make"

# The declarations (writer's call 1). Each passes its arguments as found
# (Shape) to the core's check through the binding, raises the refusals as
# one Nmax::DeclarationError, one per line, before it makes anything, and
# is then keyed and registered where it was evaluated (Registration).
module Nmax
  class << self
    def subject(**options)
      about = options[:about]
      label = "Nmax.subject `#{about.is_a?(String) ? about : Shape.found(about)}`"
      site = Registration.site(label, caller_locations(1))
      refuse(Native.check_subject({ options: Shape.options(options), **texts(options, :about),
                                    **callables(options, :real, :unreachable, :version_probe) }))
      Registration.enter(site, :subject, about, Registration.fingerprint(options), label) { Make.subject(options) }
    end

    def stand_in(subject, name, **options, &factory)
      label = label("Nmax.stand_in", name)
      site = Registration.site(label, caller_locations(1))
      refuse(Native.check_stand_in({ subject: Shape.ref(subject), name: Shape.name(name),
                                     factory: Shape.block(factory), options: Shape.options(options, optional: true),
                                     depends_on: Shape.refs(options[:depends_on], options.key?(:depends_on)) }))
      Registration.enter(site, :stand_in, name.to_s, Registration.fingerprint([subject, options, factory]), label) do
        StandIn.new(name: name, subject: subject, factory: factory, depends_on: options.fetch(:depends_on, []).dup)
      end
    end

    # A stand-in for our own code (S4 a): the core has no check for it, so
    # its two rules, a name and a factory, are here, in the core's words.
    def own_stand_in(name, &factory)
      who = "Nmax.own_stand_in"
      label = label(who, name)
      site = Registration.site(label, caller_locations(1))
      refusals = []
      if !name.is_a?(Symbol) then refusals << "#{who}: the name is a Symbol, not #{Shape.found(name)}"
      elsif name.to_s.strip.empty? then refusals << "#{who}: the name is empty"
      end
      refusals << "#{who}: the factory is a block, and none was given" unless factory
      refuse(refusals)
      Registration.enter(site, :own_stand_in, name.to_s, Registration.fingerprint(factory), label) do
        OwnStandIn.new(name: name, factory: factory)
      end
    end

    def perturbation(subject, name, **options, &factory)
      label = label("Nmax.perturbation", name)
      site = Registration.site(label, caller_locations(1))
      refuse(Native.check_perturbation({ subject: Shape.ref(subject), name: Shape.name(name),
                                         factory: Shape.block(factory),
                                         options: Shape.options(options, optional: true) }))
      Registration.enter(site, :perturbation, name.to_s, Registration.fingerprint([subject, factory]), label) do
        Perturbation.new(name: name, subject: subject, factory: factory)
      end
    end

    def exact(*values)
      Exact.new(values.map { |v| v.is_a?(String) ? v.dup.freeze : v })
    end

    def claim(subject, name, **options, &body)
      who = "Nmax.claim"
      label = label(who, name)
      site = Registration.site(label, caller_locations(1))
      refuse(Shape.unnamed_clauses(options).map do |key, n|
        "#{who}: `#{key}` names clauses by Symbol, not #{Shape.found(n)}"
      end)
      version = Shape.version(options[:version], options.key?(:version))
      refuse(Native.check_claim(claim_shape(subject, name, options, version, body)))
      Registration.enter(site, :claim, name.to_s, Registration.fingerprint([subject, options, body]), label) do
        Make.claim(subject, name, options, version, body)
      end
    end

    def assumption(name, **options)
      label = label("Nmax.assumption", name)
      site = Registration.site(label, caller_locations(1))
      refuse(Native.check_assumption({ name: Shape.name(name), options: Shape.options(options),
                                       **texts(options, :about, :statement, :context) }))
      Registration.enter(site, :assumption, name.to_s, Registration.fingerprint(options), label) do
        Make.assumption(name, options)
      end
    end

    # A source claim's declaration.
    def source(name, **options)
      label = label("Nmax.source", name)
      site = Registration.site(label, caller_locations(1))
      version = Shape.version(options[:version], options.key?(:version))
      refuse(Native.check_source({ name: Shape.name(name), options: Shape.options(options),
                                   **texts(options, :about, :statement, :scope), version: version,
                                   depends_on: Shape.refs(options[:depends_on], options.key?(:depends_on)),
                                   sources: Shape.sources(options[:sources], options.key?(:sources)) }))
      Registration.enter(site, :source, name.to_s, Registration.fingerprint(options), label) do
        Make.source(name, options, version)
      end
    end

    private

    def label(who, name)
      "#{who} `#{name.is_a?(Symbol) ? name : Shape.found(name)}`"
    end

    def refuse(refusals)
      raise DeclarationError, refusals.join("\n") unless refusals.empty?
    end

    # Each text key as found.
    def texts(options, *keys)
      keys.to_h { |k| [k, Shape.text(options[k], given: options.key?(k))] }
    end

    # Each callable key as found.
    def callables(options, *keys)
      keys.to_h { |k| [k, Shape.callable(options[k], given: options.key?(k))] }
    end

    def claim_shape(subject, name, options, version, body)
      given = ->(key) { options.key?(key) }
      {
        subject: Shape.ref(subject), name: Shape.name(name), options: Shape.options(options),
        **texts(options, :statement, :scope), version: version,
        clauses: Shape.clauses(options[:clauses], given[:clauses]),
        needs: Shape.needs(options[:needs], given[:needs]),
        depends_on: Shape.refs(options[:depends_on], given[:depends_on]),
        control: Shape.control(options[:control], given[:control]),
        faithful: Shape.refs(options[:faithful], given[:faithful]),
        fails_if: Shape.fails_if(options[:fails_if], given[:fails_if]),
        body: Shape.block(body)
      }
    end
  end
end
