# frozen_string_literal: true

require_relative "records"

module Nmax
  # A declaration's arguments as found, classified for the core's checks
  # (`nmax_core::bind`, through `Nmax::Native`'s `check_*`): any Ruby value
  # can arrive, so each is passed as what it is, and the core words every
  # refusal. Nothing here decides a rule. `given` says whether a key was
  # passed at all; a key passed as nil is given, and found as nil.
  module Shape
    KERNEL_CLASS = Kernel.instance_method(:class)
    ABSENT = { kind: :absent }.freeze

    module_function

    # How a refusal names a value that isn't what its position takes,
    # as the binding's own refusals do: nil, true and false as written; an
    # Integer, Float, String or Symbol with its value; a class or module by
    # name; anything else by its class.
    def found(value)
      case value
      when NilClass, TrueClass, FalseClass then value.inspect
      when Integer then "the Integer #{value}"
      when Float then "the Float #{value.inspect}"
      when String then "the String #{value.inspect}"
      when Symbol then "the Symbol #{value.inspect}"
      when Class then "the Class #{value.name || value.inspect}"
      when Module then "the Module #{value.name || value.inspect}"
      else article(Kernel === value ? KERNEL_CLASS.bind_call(value).to_s : "BasicObject") # rubocop:disable Style/CaseEquality -- a BasicObject has no is_a?
      end
    end

    def article(name)
      "#{name.match?(/\A[AEIOU]/) ? 'an' : 'a'} #{name}"
    end

    def other(value)
      { kind: :other, found: found(value) }
    end

    def text(value, given: true)
      return ABSENT unless given
      return { kind: :given, text: value } if value.is_a?(String)

      other(value)
    end

    # A declaration's name: a Symbol, given to the core as its text.
    def name(value)
      return { kind: :given, text: value.to_s } if value.is_a?(Symbol)

      other(value)
    end

    # `real`, `unreachable`, `version_probe`: any object responding to `call`.
    def callable(value, given: true)
      return ABSENT unless given
      return { kind: :function } if Kernel === value && value.respond_to?(:call) # rubocop:disable Style/CaseEquality

      other(value)
    end

    # A factory or a body: a block, given or not.
    def block(given)
      given ? { kind: :function } : ABSENT
    end

    # A key as the core names it: a Symbol's name, anything else as
    # inspected, or as `found` names it when its `inspect` raises.
    def key_name(key)
      return key.to_s if key.is_a?(Symbol)

      begin
        key.inspect
      rescue StandardError
        found(key)
      end
    end

    def options(options, optional: false)
      return ABSENT if optional && options.empty?

      { kind: :given, keys: options.keys.map { |k| key_name(k) } }
    end

    # A value given where a declaration belongs: what nmax made it as, or
    # what it is.
    def ref(value)
      case value
      when Subject then { kind: :subject, label: value.about }
      when StandIn then { kind: :stand_in, label: value.name.to_s }
      when OwnStandIn then { kind: :own_code_stand_in, label: value.name.to_s }
      when Perturbation then { kind: :perturbation, label: value.name.to_s }
      when Claim then { kind: :claim, label: value.name.to_s }
      when Assumption then { kind: :assumption, label: value.name.to_s }
      when SourceClaim then { kind: :source, label: value.name.to_s }
      else { kind: :other, label: found(value) }
      end
    end

    def refs(value, given)
      return ABSENT unless given
      return { kind: :given, refs: value.map { |v| ref(v) } } if value.is_a?(Array)

      other(value)
    end

    # The first entry of a Hash whose value fails `fits`, named for a refusal.
    def misfit(hash)
      bad = hash.find { |_, v| !yield(v) }
      bad && "a Hash whose `#{key_name(bad[0])}` is #{found(bad[1])}"
    end

    def clauses(value, given)
      return ABSENT unless given
      return other(value) unless value.is_a?(Hash)

      { kind: :given, clauses: value.map { |k, t| { name: key_name(k), text: text(t) } } }
    end

    def needs(value, given)
      return ABSENT unless given
      return other(value) unless value.is_a?(Hash)

      bad = misfit(value) { |v| v.is_a?(Array) }
      return { kind: :other, found: bad } if bad

      { kind: :given, entries: value.map { |k, list| { clause: key_name(k), needs: list.map { |n| key_name(n) } } } }
    end

    def fails_if(value, given)
      return ABSENT unless given
      return { kind: :flat, refs: value.map { |v| ref(v) } } if value.is_a?(Array)
      return other(value) unless value.is_a?(Hash)

      bad = misfit(value) { |v| v.is_a?(Array) }
      return { kind: :other, found: bad } if bad

      { kind: :keyed, entries: value.map { |k, list| { clause: key_name(k), refs: list.map { |r| ref(r) } } } }
    end

    def control(value, given)
      return ABSENT unless given
      return { kind: :none } if :none.equal?(value)

      { kind: :given, control: ref(value) }
    end

    def version(value, given)
      return ABSENT unless given
      return { kind: :any } if :any.equal?(value)
      return { kind: :range, text: value } if value.is_a?(String)
      return other(value) unless value.is_a?(Exact)

      bad = value.values.find { |v| !v.is_a?(String) }
      return { kind: :other, found: "Nmax.exact(…) with #{found(bad)}" } unless bad.nil?

      { kind: :exact, values: value.values.dup }
    end

    def source(value)
      return other(value) unless value.is_a?(Hash)

      { kind: :given, keys: value.keys.map { |k| key_name(k) },
        url: text(value[:url], given: value.key?(:url)), quote: text(value[:quote], given: value.key?(:quote)) }
    end

    def sources(value, given)
      return ABSENT unless given
      return { kind: :given, sources: value.map { |s| source(s) } } if value.is_a?(Array)

      other(value)
    end

    # The names in `clauses`', `needs`' and a keyed `fails_if`'s positions
    # that aren't Symbols, each with its key: Ruby names clauses by Symbol,
    # which the core, reading texts, can't see.
    def unnamed_clauses(options)
      bad = []
      { clauses: false, needs: true, fails_if: false }.each do |key, lists_names|
        value = options[key]
        next unless value.is_a?(Hash)

        value.each do |k, v|
          bad << [key, k] unless k.is_a?(Symbol)
          v.each { |n| bad << [key, n] unless n.is_a?(Symbol) } if lists_names && v.is_a?(Array)
        end
      end
      bad
    end
  end
end
