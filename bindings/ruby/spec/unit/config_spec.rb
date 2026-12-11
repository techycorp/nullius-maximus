# frozen_string_literal: true

require_relative "../../lib/nmax/config"

# NMAX_REAL (writer's call 5): unset, "" or "1" accepted, anything else
# refused with its value, so a typo can't silently drop the real tier.
RSpec.describe Nmax::Config, :pure do
  it "reads unset and \"\" as the fast tier only" do
    expect([described_class.real_tier?({}), described_class.real_tier?({ "NMAX_REAL" => "" })]).to eq([false, false])
  end

  it "reads \"1\" as the real tier too" do
    expect(described_class.real_tier?({ "NMAX_REAL" => "1" })).to be(true)
  end

  %w[true yes 0 2 TRUE].push(" 1").each do |value|
    it "refuses NMAX_REAL=#{value.inspect}, naming it" do
      expect { described_class.real_tier?({ "NMAX_REAL" => value }) }.to raise_error(
        Nmax::DeclarationError,
        "nmax: NMAX_REAL is #{value.inspect}; it must be unset, \"\" (the fast tier only) or \"1\" (the real tier too)"
      )
    end
  end

  it "reads NMAX_GUARD_REPORT's file, unset and \"\" as none" do
    reads = [{}, { "NMAX_GUARD_REPORT" => "" }, { "NMAX_GUARD_REPORT" => "/tmp/r.jsonl" }]
    expect(reads.map { |vars| described_class.guard_report(vars) }).to eq([nil, nil, "/tmp/r.jsonl"])
  end
end
