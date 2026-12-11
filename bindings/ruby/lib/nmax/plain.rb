# frozen_string_literal: true

require_relative "records"

module Nmax
  # A declared claim as the binding's plain data (TS writer's calls 4 and
  # 6): every declaration and subject by its Integer key, so two sharing an
  # ID stay two; the declaration's texts beside it for the report's header.
  module Plain
    module_function

    def interface(subject)
      { key: subject.key, about: subject.about }
    end

    def dependency(assumption)
      { id: assumption.name.to_s, statement: assumption.statement }
    end

    def world(world)
      deps = world.is_a?(StandIn) ? world.depends_on.map { |a| dependency(a) } : []
      { key: world.key, id: world.name.to_s, interface: interface(world.subject), depends_on: deps }
    end

    def wrong_world(world)
      { kind: world.is_a?(StandIn) ? :stand_in : :perturbation, world: world(world) }
    end

    def form(claim)
      return { kind: :statement, fails_if: claim.fails_if.map { |w| wrong_world(w) } } if claim.statement

      { kind: :named, clauses: claim.clauses.map do |c|
        { name: c.name, needs: c.needs.dup, fails_if: c.fails_if.map { |w| wrong_world(w) } }
      end }
    end

    # The claim as `validate`, `plan` and `judge` take it.
    def binding_claim(claim)
      control = claim.control
      {
        key: claim.key,
        id: claim.name.to_s,
        interface: interface(claim.subject),
        control: control ? { kind: :claim, key: control.key, id: control.name.to_s } : { kind: :none },
        faithful: claim.faithful.map { |f| world(f) },
        form: form(claim)
      }
    end

    # A claim's plain data: what `validate`, `plan` and `judge` take, and its texts.
    def claim_data(claim)
      {
        claim: binding_claim(claim),
        statement: claim.statement,
        clauses: claim.clauses.map { |c| { name: c.name, text: c.text } },
        scope: claim.scope,
        version: claim.version,
        depends_on: claim.depends_on.map { |a| dependency(a) }
      }
    end

    # The claim and its control's declaration, as `validate` and `judge` take them.
    def neighbourhood(claim)
      { claim: binding_claim(claim), control: claim.control && binding_claim(claim.control) }
    end
  end
end
