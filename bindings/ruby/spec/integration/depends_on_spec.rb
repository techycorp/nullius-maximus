# frozen_string_literal: true

require_relative "../support/native"

# A toy geocoder's answer to any address.
DependsOnGeo = Struct.new(:nowhere) do
  def answer(_address) = nowhere
end

# A geocoder nothing answers from.
class DependsOnDown
  def answer(_address) = raise("connection refused")
end

# `scope`, `version` and `depends_on` in what the runner reports (Decision
# 37), the counterpart of TS's depends-on.test.ts and Rust's depends_on.rs,
# through `Nmax.run_claim` in process: the header under the statement, and
# each stand-in's dependencies under its runs, in both tiers. An assumption
# is shown as what it is, never as evidence. Reds:
# the archive's ruby-wrapper plan, "As built: RB6".
RSpec.describe "scope, version and depends_on in reports" do
  before(:context) do
    NativeSupport.load!
    geo = Nmax.subject(about: "geo", real: -> { DependsOnGeo.new("ZERO_RESULTS") },
                       unreachable: -> { DependsOnDown.new })
    quota = Nmax.assumption(:quota, about: "geo", statement: "quota exhaustion returns OVER_QUERY_LIMIT",
                                    context: "seen in the toy's logs, toy API v3")
    retry_after = Nmax.assumption(:retry, about: "geo", statement: "a 429 carries Retry-After in seconds",
                                          context: "the toy's notes")
    cache = Nmax.assumption(:cache, about: "geo", statement: "the geocoder caches nothing between calls",
                                    context: "observed across two calls, 2026-11")
    faithful = Nmax.stand_in(geo, :faithful, depends_on: [cache]) { DependsOnGeo.new("ZERO_RESULTS") }
    always_ok = Nmax.stand_in(geo, :always_ok, depends_on: [retry_after, cache]) { DependsOnGeo.new("OK") }
    same = Nmax.stand_in(geo, :same) { DependsOnGeo.new("ZERO_RESULTS") }
    scope = "a toy geocoder in this process: no network"
    common = { statement: "an impossible address returns ZERO_RESULTS", scope: scope, control: :none }
    body = proc { |g, t| t.asserting { expect(g.answer("nowhere")).to eq("ZERO_RESULTS") } }
    @a = { quota: quota, retry: retry_after, cache: cache }
    @claims = {
      with_faithful: Nmax.claim(geo, :with_faithful, **common, version: :any, faithful: [faithful],
                                                               fails_if: [always_ok], &body),
      no_faithful: Nmax.claim(geo, :no_faithful, **common, version: :any, faithful: [], fails_if: [always_ok], &body),
      red_deps: Nmax.claim(geo, :red_deps, **common, version: ">=1.2, <2", depends_on: [quota, retry_after],
                                                     faithful: [faithful], fails_if: [same], &body),
      red_bare: Nmax.claim(geo, :red_bare, **common, version: :any, faithful: [faithful], fails_if: [same], &body)
    }
  end

  def run(name, tier) = Nmax.run_claim(@claims.fetch(name), tier, context: self)

  def line(assumption) = "depends on assumption #{assumption.name}: #{assumption.statement}"

  # Each assumption shown as "depends on assumption <id>: <statement>", and no word of evidence.
  def wording(report, assumptions)
    expect(assumptions).not_to be_empty
    assumptions.each { |a| expect(report).to include(line(a)) }
    expect(report).not_to match(/verified by|proven by/)
  end

  # The dependency lines right under the run line starting with `run` in `block`.
  def dependencies(block, run)
    expect(block).not_to be_nil, "no block: nothing ran"
    lines = block.lines(chomp: true)
    at = lines.index { |l| l.start_with?("  #{run}") }
    expect(at).not_to be_nil, "no run #{run.inspect} in:\n#{block}"
    lines.drop(at + 1).take_while { |l| l.start_with?("    depends on assumption ") }.map(&:lstrip)
  end

  describe "the header" do
    it "puts scope, version and each dependency under a red claim's statement" do
      report = run(:red_deps, :fast)
      expect(report.green?).to be(false)
      expect(report.message).to start_with(<<~TEXT)
        an impossible address returns ZERO_RESULTS
          scope: a toy geocoder in this process: no network
          version: >=1.2, <2
          depends on assumption quota: quota exhaustion returns OVER_QUERY_LIMIT
          depends on assumption retry: a 429 carries Retry-After in seconds
        the claim's evidence doesn't hold:
      TEXT
      wording(report.message, @a.values_at(:quota, :retry))
    end

    it "has scope and version only for a red claim with no dependency" do
      report = run(:red_bare, :fast)
      expect(report.green?).to be(false)
      expect(report.message).to start_with(<<~TEXT)
        an impossible address returns ZERO_RESULTS
          scope: a toy geocoder in this process: no network
          version: any
        the claim's evidence doesn't hold:
      TEXT
    end
  end

  describe "a stand-in's dependencies" do
    [
      [:with_faithful, :fast, "faithful stand-in faithful: a pass", %i[cache]],
      [:with_faithful, :fast, "wrong-world stand-in always_ok: ", %i[retry cache]],
      [:with_faithful, :fast, "unreachable stand-in of geo: ", []],
      [:with_faithful, :real, "the real system: a pass", []],
      [:no_faithful, :fast, "wrong-world stand-in always_ok: ", %i[retry cache]],
      [:no_faithful, :real, "the real system: a pass", []],
      [:no_faithful, :real, "wrong-world stand-in always_ok in the claim's process: ", %i[retry cache]]
    ].each do |name, tier, at, want|
      it "lists #{want.length} dependencies under '#{at}' in #{name}'s #{tier} block" do
        report = run(name, tier)
        expect(report.green?).to be(true), report.message
        expect(dependencies(report.block, at)).to eq(want.map { |k| line(@a.fetch(k)) })
      end
    end

    it "words them as assumptions, not evidence, in each block naming them" do
      reports = [run(:with_faithful, :fast), run(:no_faithful, :real)]
      expect(reports.length).to eq(2)
      reports.each { |r| wording(r.block.to_s, @a.values_at(:retry, :cache)) }
    end
  end
end
