# frozen_string_literal: true

require "json"

# The Lean fixtures (spec/lean/fixtures, format v5) as the binding's plain
# data, as bindings/node/ts/tests/support/fixtures.ts and bindings/python's
# tests/integration/lean_fixtures.py read them. Each tested claim a
# declaration can say goes through the declaration shape (a claim, the one
# `judge`'s neighbourhoods use); a source claim, and a tested claim listing
# a wrong world or a need under a clause it doesn't declare, go in the
# model's own shape (a raw claim) and are counted. The fixtures' JSON has
# String keys; the binding's plain data has Symbol keys and Symbol tags.
module LeanFixtures
  DIR = File.expand_path("../../../../spec/lean/fixtures", __dir__)

  module_function

  # A fixture file's text, refused unless its format is v5, like the Rust reader.
  def parse(name, text)
    parsed = JSON.parse(text)
    found = parsed["format"]
    raise ArgumentError, "#{name}.format: #{JSON.generate(found)}, expected \"v5\"" unless found == "v5"

    parsed
  end

  def read(name)
    parse(name, File.read(File.join(DIR, name)))
  end

  # Why a claim is passed in the model's own shape, if it is.
  def raw_reason(claim)
    ev = claim["evidence"]
    return "source claim" if ev["kind"] == "unverified.source"

    under = ev["fails_if"].map { |e| e["clause"] } + ev["perturbs"].map { |e| e["clause"] } +
            claim["needs"].map { |n| n["clause"] }
    under.any? { |k| !claim["clauses"].include?(k) } ? "under an undeclared clause" : nil
  end

  def raws(model)
    model["claims"].filter_map { |c| raw_reason(c) }
  end

  # The position of the first claim other than `claim` with ID `id`.
  def first_other(model, claim, id)
    model["claims"].each_index.find { |i| !model["claims"][i].equal?(claim) && model["claims"][i]["id"] == id }
  end

  def has?(among, id)
    among.any? { |w| w["id"] == id }
  end

  # The references in `claim` to nothing in `model` (a control must be another claim).
  def dangling(model, claim)
    ev = claim["evidence"]
    return [] if ev["kind"] == "unverified.source"

    control = !ev["control"].nil? && first_other(model, claim, ev["control"]).nil?
    worlds = ev["faithful"].reject { |g| has?(model["stand_ins"], g) } +
             ev["fails_if"].reject { |e| has?(model["stand_ins"], e["stand_in"]) } +
             ev["perturbs"].reject { |e| has?(model["perturbations"], e["perturbation"]) }
    (control ? ["control"] : []) + (["world"] * worlds.length)
  end

  def any_dangling?(model)
    model["claims"].any? { |c| !dangling(model, c).empty? }
  end

  # The fixture model as the binding's model, its claims in order: an
  # interface per `about`, a claim key per position, a fresh key per other object.
  def to_model(model)
    ToModel.new(model).model
  end

  # The binding's raw claim for a fixture claim; `control` gives a control's reference.
  def raw_claim(claim, control)
    ev = claim["evidence"]
    {
      id: claim["id"], about: claim["about"], clauses: claim["clauses"].dup,
      needs: claim["needs"].map { |n| { clause: n["clause"], needs: n["needs"] } },
      evidence: if ev["kind"] == "unverified.source"
                  { kind: :source }
                else
                  {
                    kind: :tested, control: control.call(claim, ev["control"]), faithful: ev["faithful"].dup,
                    fails_if: ev["fails_if"].map { |e| { clause: e["clause"], world: e["stand_in"] } },
                    perturbs: ev["perturbs"].map { |e| { clause: e["clause"], world: e["perturbation"] } }
                  }
                end
    }
  end

  # Lean's run table as the binding's: Symbol keys and Symbol outcomes.
  def run_table(table)
    %w[stand_in unreachable real ctl proc].to_h do |t|
      [t.to_sym, table[t].map { |row| row.to_h { |k, v| [k.to_sym, k == "outcome" ? v.to_sym : v] } }]
    end
  end

  # An error as a comparable key: its rule and IDs, not its text.
  def error_key(error)
    error.to_h { |k, v| [k.to_s, v] }.reject { |k, v| k == "text" || v.nil? }.sort.to_h.to_json
  end

  # The fixture model's conversion, keeping the keys it hands out.
  class ToModel
    def initialize(model)
      @m = model
      @abouts = (@m["claims"] + @m["stand_ins"] + @m["perturbations"]).map { |x| x["about"] }
      @abouts = (@abouts + @m["unreachable"]).uniq
      @fresh = @abouts.length + @m["claims"].length
    end

    def model
      {
        claims: @m["claims"].each_with_index.map { |c, i| model_claim(i, c) },
        stand_ins: @m["stand_ins"].map { |w| shape(w) },
        perturbations: @m["perturbations"].map { |w| shape(w) },
        unreachable: @m["unreachable"].map { |a| iface(a) }
      }
    end

    private

    def fresh
      (@fresh += 1) - 1
    end

    def iface(about)
      { key: @abouts.index(about), about: about }
    end

    # The control's key: the first other claim with its ID; a dangling one gets a fresh key.
    def control(claim, id)
      return { kind: :none } if id.nil?

      target = LeanFixtures.first_other(@m, claim, id)
      { kind: :claim, key: target.nil? ? fresh : @abouts.length + target, id: id }
    end

    def world(id, fallback, among)
      about = among.find { |w| w["id"] == id }&.fetch("about") || fallback
      { key: fresh, id: id, interface: iface(about), depends_on: [] }
    end

    # A clause declared twice: its needs and wrong worlds go under the first.
    def named(claim, evidence, index, name)
      return { name: name, needs: [], fails_if: [] } unless claim["clauses"].index(name) == index

      needs = claim["needs"].select { |n| n["clause"] == name }.map { |n| n["needs"] }
      { name: name, needs: needs, fails_if: wrong_worlds(claim, evidence, name) }
    end

    def wrong_worlds(claim, evidence, name)
      stand_ins = evidence["fails_if"].select { |e| e["clause"] == name }.map do |e|
        { kind: :stand_in, world: world(e["stand_in"], claim["about"], @m["stand_ins"]) }
      end
      perturbations = evidence["perturbs"].select { |e| e["clause"] == name }.map do |e|
        { kind: :perturbation, world: world(e["perturbation"], claim["about"], @m["perturbations"]) }
      end
      stand_ins + perturbations
    end

    def declared(index, claim, evidence)
      {
        key: @abouts.length + index, id: claim["id"], interface: iface(claim["about"]),
        control: control(claim, evidence["control"]),
        faithful: evidence["faithful"].map { |g| world(g, claim["about"], @m["stand_ins"]) },
        form: {
          kind: :named,
          clauses: claim["clauses"].each_with_index.map { |name, j| named(claim, evidence, j, name) }
        }
      }
    end

    def model_claim(index, claim)
      ev = claim["evidence"]
      if LeanFixtures.raw_reason(claim).nil? && ev["kind"] == "verified.test"
        return { kind: :declared, claim: declared(index, claim, ev) }
      end

      { kind: :raw, claim: LeanFixtures.raw_claim(claim, method(:control)) }
    end

    def shape(world)
      { key: fresh, id: world["id"], interface: iface(world["about"]), depends_on: [] }
    end
  end
end
