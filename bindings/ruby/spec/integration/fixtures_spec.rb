# frozen_string_literal: true

require_relative "../support/native"
require_relative "../support/lean_fixtures"

# Q81 b: every validate and verdict case of the Lean fixtures through the
# binding's plain data, each tested claim a declaration can say through the
# declaration shape, as bindings/node/ts/tests/integration/fixtures.test.ts and nmax-py's
# test_fixtures.py. The counts of claims passed in the model's own shape, and
# of references no declaration can make, are pinned to TS's.
RSpec.describe "the Lean fixtures through Nmax::Native" do
  before(:context) { NativeSupport.load! }

  def disagreement(name, got, want)
    return ["#{name}: Lean lists an error twice"] unless want.uniq.length == want.length

    got == want ? [] : ["#{name}: lean #{want} / binding #{got}"]
  end

  it "agrees with Lean on every validate case" do
    cases = LeanFixtures.read("validate.json")["cases"]
    expect(cases.length).to eq(898)
    # The core lists an error once per occurrence, Lean once, so the binding's are made distinct.
    disagree = cases.flat_map do |c|
      got = Nmax::Native.validate_model(LeanFixtures.to_model(c["model"])).map { |v| LeanFixtures.error_key(v) }
      disagreement(c["name"], got.uniq.sort, c["errors"].map { |e| LeanFixtures.error_key(e) }.sort)
    end
    per = cases.map { |c| [LeanFixtures.raws(c["model"]), LeanFixtures.any_dangling?(c["model"])] }
    counts = {
      declared_claims: cases.zip(per).sum { |c, (raw, _)| c["model"]["claims"].length - raw.length },
      raw_claims: per.flat_map(&:first).tally,
      cases_all_declared: per.count { |raw, _| raw.empty? },
      cases_with_dangling: per.count { |_, d| d },
      cases_declarable_from_objects: per.count { |raw, d| raw.empty? && !d }
    }
    expect(disagree).to eq([])
    expect(counts).to eq(
      declared_claims: 8858,
      raw_claims: { "source claim" => 861, "under an undeclared clause" => 163 },
      cases_all_declared: 35,
      cases_with_dangling: 143,
      cases_declarable_from_objects: 27
    )
  end

  it "agrees with Lean on every verdict case, claim and tier" do
    fixture = LeanFixtures.read("verdict.json")
    cases = fixture["cases"]
    expect(cases.length).to eq(918)
    model_claims = LeanFixtures.to_model(fixture["model"])[:claims]
    expect(model_claims.length).to eq(fixture["model"]["claims"].length)
    # The first claim with each ID, as TS's `find`.
    claims = model_claims.reverse.to_h { |c| [c[:claim][:id], c] }
    expect(cases.flat_map { |c| c["verdicts"].map { |v| v["claim"] } }.uniq - claims.keys).to eq([])
    disagree = cases.flat_map do |c|
      table = LeanFixtures.run_table(c["run"])
      c["verdicts"].flat_map do |v|
        { fast: v["fast"], real: v["real_tier"] }.filter_map do |tier, lean|
          got = Nmax::Native.verdict_table(table, claims.fetch(v["claim"]), tier)
          "#{c['name']}: #{v['claim']} #{tier}: lean #{lean}, binding #{got[:reasons]}" unless got[:green] == lean
        end
      end
    end
    expect(disagree).to eq([])
    expect(LeanFixtures.raws(fixture["model"]).tally).to eq("source claim" => 1)
    expect(LeanFixtures.any_dangling?(fixture["model"])).to be(false)
  end

  it "refuses a fixture format other than v5, like the Rust reader" do
    expect { LeanFixtures.parse("validate.json", '{"format": "v3", "cases": []}') }
      .to raise_error(ArgumentError, 'validate.json.format: "v3", expected "v5"')
    expect(LeanFixtures.parse("validate.json", '{"format": "v5", "cases": []}')["cases"]).to eq([])
  end
end
