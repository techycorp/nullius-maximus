# frozen_string_literal: true

require_relative "plain"

module Nmax
  # A source claim's tier through the binding, which runs `nmax-source`'s
  # sequencing: the URL rules and the own-repo rule, asked of git in `dir`
  # (the declaring file's directory); in the real tier, every page fetched
  # once per process and each quote matched. Gives the binding's
  # `{ green:, failure:, block: }`.
  module SourceRun
    module_function

    # The source claim as the binding's plain data.
    def data(source)
      {
        id: source.name.to_s,
        about: source.about,
        header: { stated: { kind: :statement, statement: source.statement }, scope: source.scope,
                  version: source.version, depends_on: source.depends_on.map { |a| Plain.dependency(a) } },
        sources: source.sources.map { |s| { url: s[:url], quote: s[:quote] } }
      }
    end

    def run(source, tier, dir)
      tier == :source_fast ? Native.source_fast(data(source), dir) : Native.source_real(data(source), dir)
    end
  end
end
