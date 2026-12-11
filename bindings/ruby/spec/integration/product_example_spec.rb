# frozen_string_literal: true

require_relative "../support/native"

# docs/product.md §5's example in Ruby (spec/support/product_example.rb,
# registered as a consumer's in spec/claims/product_example_spec.rb): each
# claim run through `Nmax.run_claim` here, in process, checking what §5's
# "What this declares and runs" says of it. The twins that §5 describes
# but doesn't declare (denied_geo filed under each clause, ranged made red)
# are declared here, under nmax/runner alone, so nothing registers them.
RSpec.describe "product.md §5's example in Ruby" do
  before(:context) do
    NativeSupport.load!
    require_relative "../support/product_example"
  end

  def run(claim, tier) = Nmax.run_claim(claim, tier, context: self)

  # A run's report, and each run's announced name, in order.
  def announced(claim, tier)
    names = []
    report = Nmax.run_claim(claim, tier, context: self, announce: ->(line) { names << line })
    [report, names]
  end

  it "known_address must be green in both tiers, its unreachable stand-in's error accepted" do
    fast = run(ProductExample::KNOWN_ADDRESS, :fast)
    expect(fast.green?).to be(true), fast.message
    expect(fast.block)
      .to match(%r{^  unreachable stand-in of toy:geocoder: an error at spec/support/product_example.rb:\d+$})
    expect(run(ProductExample::KNOWN_ADDRESS, :real).green?).to be(true)
  end

  it "impossible_address must run its control, known_address, before the real run" do
    expect(run(ProductExample::IMPOSSIBLE_ADDRESS, :fast).green?).to be(true)
    real, names = announced(ProductExample::IMPOSSIBLE_ADDRESS, :real)
    expect(real.green?).to be(true), real.message
    expect(names).to eq(["nmax: impossible_address: control known_address",
                         "nmax: impossible_address: the real system"])
  end

  it "both_addresses must be green, IMPOSSIBLE not reached in KNOWN's wrong world" do
    fast = run(ProductExample::BOTH_ADDRESSES, :fast)
    expect(fast.green?).to be(true), fast.message
    run_line = "\n  wrong-world stand-in always_zero_geo: an assertion failure, a clause not reached\n"
    expect(fast.block).to match(
      /#{Regexp.escape(run_line)} {4}clause KNOWN: failed at .*\n(?: {6}.*\n)*? {4}clause IMPOSSIBLE: not reached\n/
    )
    expect(run(ProductExample::BOTH_ADDRESSES, :real).green?).to be(true)
  end

  it "denied_geo must serve both_addresses filed under KNOWN, and make it red filed under IMPOSSIBLE" do
    options = { clauses: ProductExample::BOTH, scope: ProductExample::SCOPE, version: :any,
                needs: { IMPOSSIBLE: [:KNOWN] }, control: :none, faithful: [ProductExample::FAITHFUL_GEO] }
    under_known = Nmax.claim(ProductExample::GEO, :denied_under_known, **options,
                             fails_if: { KNOWN: [ProductExample::DENIED_GEO],
                                         IMPOSSIBLE: [ProductExample::ALWAYS_OK_GEO] },
                             &ProductExample::BOTH_BODY)
    under_impossible = Nmax.claim(ProductExample::GEO, :denied_under_impossible, **options,
                                  fails_if: { KNOWN: [ProductExample::ALWAYS_ZERO_GEO],
                                              IMPOSSIBLE: [ProductExample::ALWAYS_OK_GEO, ProductExample::DENIED_GEO] },
                                  &ProductExample::BOTH_BODY)
    expect(run(under_known, :fast).green?).to be(true)
    red = run(under_impossible, :fast)
    expect(red.green?).to be(false)
    expect(red.message).to include("wrong-world stand-in denied_geo (for clause IMPOSSIBLE), clause KNOWN: needs a " \
                                   "pass, got an assertion failure")
  end

  it "perturbed must print its fast tier's note, and run answers_ok on the real value in the real tier" do
    fast = run(ProductExample::PERTURBED, :fast)
    expect(fast.green?).to be(true), fast.message
    expect(fast.fast_tier_notes).to eq(["nmax: perturbed: clause IMPOSSIBLE: wrong world only in the real tier"])
    real, names = announced(ProductExample::PERTURBED, :real)
    expect(real.green?).to be(true), real.message
    expect(names).to eq(["nmax: perturbed: the real system",
                         "nmax: perturbed: perturbation answers_ok in the claim's process"])
  end

  it "ranged must be green, its stand-in's dependency listed under its runs" do
    fast = run(ProductExample::RANGED, :fast)
    expect(fast.green?).to be(true), fast.message
    expect(fast.block).to include("  faithful stand-in stateless_geo: a pass\n    depends on assumption " \
                                  "answers_are_stateless: the toy geocoder answers each address the same way " \
                                  "every time")
  end

  it "ranged's red twin must report §5's text: the statement, scope, version, dependency, then the reason" do
    twin = Nmax.claim(ProductExample::GEO, :ranged_red, **ProductExample::RANGED_OPTIONS) do |g, t|
      status = g.geocode("1600 Amphitheatre Parkway")
      t.asserting { expect(%w[OK ZERO_RESULTS]).to include(status) }
    end
    red = run(twin, :fast)
    expect(red.green?).to be(false)
    expect(red.message).to start_with(
      ["a known address returns OK, with a range and a dependency",
       "  scope: the toy geocoder in this process: no network, no quota",
       "  version: >= 1.2, <2",
       "  depends on assumption answers_are_stateless: the toy geocoder answers each address the same way every " \
       "time",
       "the claim's evidence doesn't hold:",
       "  wrong-world stand-in always_zero_geo: needs an assertion failure, got a pass",
       ""].join("\n")
    )
    expect(red.message).not_to match(/verified by|proven by/)
  end
end
