# frozen_string_literal: true

require_relative "../support/native"

# Identity is the declaration's key, never its ID or `about` (TS writer's
# call 4): two objects sharing an ID reach `validate` as two, as
# bindings/node/ts/tests/integration/identity.test.ts and nmax-py's test_identity.py. A
# key is an Integer from 0 to 2**32 - 1, and nothing else (writer's call 8).
RSpec.describe "identity through Nmax::Native.validate" do
  before(:context) { NativeSupport.load! }

  geo = { key: 1, about: "geo" }.freeze
  wrong_key = 20
  define_method(:geo) { geo }

  def world(key, id, interface = geo)
    { key: key, id: id, interface: interface, depends_on: [] }
  end

  define_method(:claim) do |key, id, faithful, control = nil|
    {
      key: key, id: id, interface: geo,
      control: control.nil? ? { kind: :none } : { kind: :claim, key: control[:key], id: control[:id] },
      faithful: [faithful],
      form: { kind: :statement, fails_if: [{ kind: :stand_in, world: world(wrong_key, "wrong") }] }
    }
  end

  def alone(claim)
    { claim: claim, control: nil }
  end

  # The distinct violations' rule and IDs: the core reports a duplicate once per extra one.
  def rules(validated)
    validated[:violations].map { |x| [x[:rule], x[:world], x[:about], x[:claim]] }.uniq
  end

  it "reports two stand-ins sharing an ID, declared as two, as dup_world" do
    control = claim(2, "control", world(11, "ok"))
    v = Nmax::Native.validate({ claim: claim(3, "claim", world(10, "ok"), control), control: control })
    expect(rules(v)).to eq([["dup_world", "ok", nil, nil]])
    expect(v[:failure]).to eq(
      "the claim's declarations break a rule:\n  " \
      "dup_world: two stand-ins or perturbations have the ID ok\n  " \
      "dup_world: two stand-ins or perturbations have the ID ok"
    )
  end

  it "gives two subjects sharing an about two unreachables" do
    twin = { key: 2, about: "geo" }
    expect(rules(Nmax::Native.validate(alone(claim(3, "claim", world(10, "ok", twin))))))
      .to eq([["dup_unreachable", nil, "geo", nil]])
  end

  it "reports a claim and its control sharing an ID as dup_claim" do
    ok = world(10, "ok")
    control = claim(2, "same", ok)
    v = Nmax::Native.validate({ claim: claim(3, "same", ok, control), control: control })
    expect(rules(v)).to include(["dup_claim", nil, nil, "same"])
  end

  it "finds nothing when one object is named twice" do
    ok = world(10, "ok")
    control = claim(2, "control", ok)
    v = Nmax::Native.validate({ claim: claim(3, "claim", ok, control), control: control })
    expect(v).to eq(violations: [], failure: nil)
  end

  it "counts a claim given as its own control once" do
    ok = world(10, "ok")
    itself = claim(3, "claim", ok)
    found = rules(Nmax::Native.validate({ claim: claim(3, "claim", ok, itself), control: itself })).map(&:first)
    expect(found).to include("bad_control")
    expect(found).not_to include("dup_claim")
  end

  {
    "2**32 + 10" => [(2**32) + 10, "the Integer 4294967306"],
    "2**64" => [2**64, "the Integer 18446744073709551616"],
    "-1" => [-1, "the Integer -1"],
    "10.0" => [10.0, "the Float 10.0"],
    "true" => [true, "true"],
    "nil" => [nil, "nil"],
    "\"10\"" => ["10", "the String \"10\""]
  }.each do |name, (key, shown)|
    it "refuses the key #{name}, accepting 4294967295" do
      ok = claim(3, "claim", world(4_294_967_295, "ok"))
      expect(Nmax::Native.validate(alone(ok))[:violations]).to eq([])
      bad = ok.merge(faithful: [world(0, "ok").merge(key: key)])
      refused = NativeSupport.raised { Nmax::Native.validate(alone(bad)) }
      expect([refused.class, refused&.message]).to eq(
        [Nmax::Error, "nmax: world: :key must be an Integer from 0 to 4294967295, not #{shown}"]
      )
    end
  end
end
