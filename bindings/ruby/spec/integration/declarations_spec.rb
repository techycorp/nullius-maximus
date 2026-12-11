# frozen_string_literal: true

require_relative "../support/native"

# A declared claim's plain data, field by field: the counterpart of
# crates/nmax/tests/claims.rs's checks on the macros' declarations and of
# bindings/node/ts/tests/integration/declarations.test.ts. What the binding receives is
# what the declaration said, every reference by its object's key.
RSpec.describe "a declared claim's plain data" do
  # Declared once, when the group starts: the :pure runs under other Rubies
  # load this file without the extension.
  before(:context) do
    NativeSupport.load!
    @geo = Nmax.subject(about: "toy:geocoder", real: -> { "OK" }, unreachable: -> { "down" })
    @stateless = Nmax.assumption(
      :answers_are_stateless,
      about: "toy:geocoder",
      statement: "the toy geocoder answers each address the same way every time",
      context: "a toy belief for the field-by-field spec (2026-12-09); nothing real relies on it"
    )
    @faithful = Nmax.stand_in(@geo, :faithful_geo, depends_on: [@stateless]) { "OK" }
    @always_zero = Nmax.stand_in(@geo, :always_zero_geo) { "ZERO_RESULTS" }
    @answers_ok = Nmax.perturbation(@geo, :answers_ok) { |real| real }
    @known = Nmax.claim(
      @geo, :known_address,
      statement: "a known address returns OK",
      scope: "the toy geocoder in this process: no network, no quota",
      version: ">= 1.2, <2",
      depends_on: [@stateless],
      control: :none,
      faithful: [@faithful],
      fails_if: [@always_zero]
    ) { |_g, _t| nil }
    @both = Nmax.claim(
      @geo, :both_addresses,
      clauses: { KNOWN: "a known address returns OK", IMPOSSIBLE: "an impossible address returns ZERO_RESULTS" },
      scope: "a toy subject in this spec process: no real subject",
      version: Nmax.exact("sha256:0a1b2c3d", "2001-02-03"),
      needs: { IMPOSSIBLE: %i[KNOWN KNOWN] },
      control: @known,
      faithful: [@faithful],
      fails_if: { KNOWN: [@always_zero], IMPOSSIBLE: [@answers_ok] }
    ) { |_g, _t| nil }
  end

  def iface
    { key: @geo.key, about: "toy:geocoder" }
  end

  def stateless_dependency
    { id: "answers_are_stateless", statement: "the toy geocoder answers each address the same way every time" }
  end

  it "gives a statement claim its statement, scope, version and dependencies" do
    d = Nmax::Plain.claim_data(@known)
    expect(d[:statement]).to eq("a known address returns OK")
    expect(d[:clauses]).to eq([])
    expect(d[:scope]).to eq("the toy geocoder in this process: no network, no quota")
    expect(d[:version]).to eq(kind: :range, text: ">= 1.2, <2")
    expect(d[:depends_on]).to eq([stateless_dependency])
  end

  it "gives the binding a statement claim's subject, control, faithful stand-ins and wrong worlds by key" do
    expect(Nmax::Plain.claim_data(@known)[:claim]).to eq(
      key: @known.key,
      id: "known_address",
      interface: iface,
      control: { kind: :none },
      faithful: [{ key: @faithful.key, id: "faithful_geo", interface: iface, depends_on: [stateless_dependency] }],
      form: {
        kind: :statement,
        fails_if: [{ kind: :stand_in,
                     world: { key: @always_zero.key, id: "always_zero_geo", interface: iface, depends_on: [] } }]
      }
    )
  end

  it "gives a clauses claim its clauses, each need once, keyed wrong worlds and its control's key" do
    d = Nmax::Plain.claim_data(@both)
    expect(d[:statement]).to be_nil
    expect(d[:clauses]).to eq([
                                { name: "KNOWN", text: "a known address returns OK" },
                                { name: "IMPOSSIBLE", text: "an impossible address returns ZERO_RESULTS" }
                              ])
    expect(d[:scope]).to eq("a toy subject in this spec process: no real subject")
    expect(d[:version]).to eq(kind: :exact, values: ["sha256:0a1b2c3d", "2001-02-03"])
    expect(d[:depends_on]).to eq([])
    expect(d[:claim][:control]).to eq(kind: :claim, key: @known.key, id: "known_address")
    expect(d[:claim][:form]).to eq(
      kind: :named,
      clauses: [
        { name: "KNOWN", needs: [],
          fails_if: [{ kind: :stand_in,
                       world: { key: @always_zero.key, id: "always_zero_geo", interface: iface, depends_on: [] } }] },
        { name: "IMPOSSIBLE", needs: ["KNOWN"],
          fails_if: [{ kind: :perturbation,
                       world: { key: @answers_ok.key, id: "answers_ok", interface: iface, depends_on: [] } }] }
      ]
    )
  end

  it "gives each declaration its own key" do
    keys = [@known.key, @both.key, @geo.key, @stateless.key, @faithful.key, @always_zero.key, @answers_ok.key]
    expect(keys).to all(be_a(Integer))
    expect(keys.uniq.length).to eq(7)
  end

  it "gives a claim naming another as its control a neighbourhood the core accepts, with the control's run" do
    n = Nmax::Plain.neighbourhood(@both)
    expect(n[:control]).to eq(Nmax::Plain.claim_data(@known)[:claim])
    expect(Nmax::Native.validate(n)).to eq(violations: [], failure: nil)
    expect(Nmax::Native.plan(n[:claim], :real).map { |r| r[:run] }).to include(kind: :control, control: "known_address")
  end

  it "gives the public objects their names, and an assumption its texts" do
    expect([@both.name, @always_zero.name, @answers_ok.name, @geo.about])
      .to eq([:both_addresses, :always_zero_geo, :answers_ok, "toy:geocoder"])
    expect([@stateless.name, @stateless.about, @stateless.statement])
      .to eq([:answers_are_stateless, "toy:geocoder", stateless_dependency[:statement]])
    expect(@stateless.context).to start_with("a toy belief")
  end

  it "freezes every public object" do
    expect([@geo, @stateless, @faithful, @always_zero, @answers_ok, @known, @both]).to all(be_frozen)
  end
end
