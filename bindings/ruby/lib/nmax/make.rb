# frozen_string_literal: true

require_relative "records"

module Nmax
  # The records of declarations the core's checks accepted, their texts
  # copied and frozen.
  module Make
    module_function

    def text(value)
      value.dup.freeze
    end

    def subject(options)
      Subject.new(about: text(options[:about]), real: options[:real], unreachable: options[:unreachable],
                  version_probe: options[:version_probe])
    end

    def assumption(name, options)
      Assumption.new(name: name, about: text(options[:about]), statement: text(options[:statement]),
                     context: text(options[:context]))
    end

    def source(name, options, version)
      SourceClaim.new(name: name, about: text(options[:about]), statement: text(options[:statement]),
                      scope: text(options[:scope]), version: version.freeze,
                      depends_on: options.fetch(:depends_on, []).dup,
                      sources: options[:sources].map { |s| { url: text(s[:url]), quote: text(s[:quote]) } })
    end

    # A claim's clauses, each with what it needs (each once) and its wrong worlds.
    def clauses(options)
      needs = options.fetch(:needs, {})
      options.fetch(:clauses, {}).map do |k, t|
        Clause.new(name: k.to_s, text: text(t), needs: needs.fetch(k, []).map(&:to_s).uniq,
                   fails_if: options[:fails_if].fetch(k, []).dup)
      end
    end

    def claim(subject, name, options, version, body)
      statement = options[:statement]
      Claim.new(
        name: name, subject: subject, statement: statement && text(statement), clauses: clauses(options),
        fails_if: statement ? options[:fails_if].dup : [], scope: text(options[:scope]), version: version.freeze,
        depends_on: options.fetch(:depends_on, []).dup,
        control: :none.equal?(options[:control]) ? nil : options[:control],
        faithful: options.fetch(:faithful, []).dup, body: body
      )
    end
  end
end
