# frozen_string_literal: true

require_relative "../support/native"

# A toy geocoder: `known` for any address but "nowhere", `nowhere` for it.
RunnerSpecGeo = Struct.new(:known, :nowhere) do
  def answer(address)
    address == "nowhere" ? nowhere : known
  end
end

# The unreachable geocoder: every call raises, as a connection refused would.
class RunnerSpecDown
  def answer(_address)
    raise "connection refused"
  end
end

# The runner in process (`Nmax.run_claim`, the counterpart of TS's
# runner.test.ts and Rust's run_claim.rs and clauses.rs): the run handle, its
# events and sealing, assertion failure, error or propagation (writer's
# call 3), `close`, factories, judged by the core. Reds were staged under
# named stubs (the archive's ruby-wrapper plan, "As built: RB4"): R,
# the handle records nothing; S, the record never seals; C, every raise in a
# clause is an assertion failure; B, nothing marked; L, a clause's last
# event wins; P, the runner rescuing every Exception; E, close's raise
# ignored. Tests whose verdict R can't tell apart assert the recorded errors.
RSpec.describe "Nmax.run_claim" do
  before(:context) { NativeSupport.load! }

  here = "spec/integration/runner_spec.rb"
  site = /\A#{Regexp.escape(here)}:\d+\z/

  common = { scope: "a toy geocoder in this process: no network", version: :any, control: :none }.freeze
  both = { KNOWN: "a known address returns OK", IMPOSSIBLE: "an impossible address returns ZERO_RESULTS" }.freeze
  define_method(:common) { common }
  define_method(:both) { both }

  def geo
    Nmax.subject(about: "toy:geo", real: -> { RunnerSpecGeo.new("OK", "ZERO_RESULTS") },
                 unreachable: -> { RunnerSpecDown.new })
  end

  # A stand-in answering `known` and `nowhere`; each name declared with one pair.
  def toy(name, known, nowhere)
    Nmax.stand_in(geo, name) { RunnerSpecGeo.new(known, nowhere) }
  end

  def faithful = toy(:faithful_geo, "OK", "ZERO_RESULTS")
  def always_zero = toy(:always_zero, "ZERO_RESULTS", "ZERO_RESULTS")
  def always_ok = toy(:always_ok, "OK", "OK")
  def swapped = toy(:swapped, "ZERO_RESULTS", "OK")

  # The claim with both clauses, named `id`, its wrong worlds as given.
  def both_addresses(id, fails_if)
    Nmax.claim(geo, id, **common, clauses: both, faithful: [faithful], fails_if: fails_if) do |g, t|
      t.clause(:KNOWN) { expect(g.answer("1600 Amphitheatre Parkway")).to eq("OK") }
      t.clause(:IMPOSSIBLE) { expect(g.answer("nowhere")).to eq("ZERO_RESULTS") }
    end
  end

  # A claim with clauses K and J, `body` its body.
  def k_and_j(id, &body)
    Nmax.claim(geo, id, **common, clauses: { K: "k", J: "j" }, faithful: [faithful],
                                  fails_if: { K: [always_zero], J: [always_ok] }, &body)
  end

  # A claim with a statement, `body` its body.
  def stated(id, fails_if: [always_zero], &body)
    Nmax.claim(geo, id, **common, statement: "a known address returns OK", faithful: [faithful],
                                  fails_if: fails_if, &body)
  end

  def run(claim, **options)
    Nmax.run_claim(claim, :fast, context: self, **options)
  end

  def run_of(report, id)
    found = report.runs.find { |r| r[:run] == id }
    raise "no run #{id} among #{report.runs.map { |r| r[:run] }}" unless found

    found
  end

  def rows(run)
    raise "run #{run[:run]} left no row: #{run[:result]}" unless run[:result][:kind] == :rows

    run[:result]
  end

  def faithful_run = { kind: :faithful, world: "faithful_geo" }
  def unreachable_run = { kind: :unreachable, about: "toy:geo" }
  def wrong(world) = { kind: :wrong_world, world: world }

  def outcomes(run)
    rows(run)[:events].map { |e| [e[:clause], e[:outcome][:kind]] }
  end

  describe "clauses" do
    it "is green with two clauses, each broken only by its own stand-in" do
      r = run(both_addresses(:both_green, { KNOWN: [always_zero], IMPOSSIBLE: [always_ok] }))
      expect(r.message).to be_nil
      expect(r.green?).to be(true)
      expect(outcomes(run_of(r, faithful_run))).to eq([%w[KNOWN passed], %w[IMPOSSIBLE passed]].map do |k, o|
        [k, o.to_sym]
      end)
    end

    it "is red with a careless stand-in breaking both clauses, naming the other clause" do
      r = run(both_addresses(:both_careless, { KNOWN: [swapped], IMPOSSIBLE: [always_ok] }))
      expect(r.green?).to be(false)
      expect(r.message).to include("wrong-world stand-in swapped (for clause KNOWN), clause IMPOSSIBLE: needs a " \
                                   "pass, got an assertion failure")
    end

    it "keeps a clause failing then passing failed, with its first failure's cause and place and both sites" do
      c = k_and_j(:twice) do |_g, t|
        t.clause(:K) { expect("first").to eq("the first assertion of K") }
        t.clause(:K) { expect(1).to eq(1) }
        t.clause(:K) { expect("second").to eq("the second failing assertion of K") }
        t.clause(:J) { expect(1).to eq(1) }
      end
      r = run(c)
      events = rows(run_of(r, faithful_run))[:events]
      expect(events.map { |e| [e[:clause], e[:outcome][:kind]] })
        .to eq([["K", :failed], ["K", :passed], ["K", :failed], ["J", :passed]])
      first, _, second = events
      expect([first[:site], second[:site]]).to all(match(site))
      expect(first[:site]).not_to eq(second[:site])
      at = first[:outcome][:at]
      expect(at).to eq(first[:site])
      expect(r.block).to include("  faithful stand-in faithful_geo: an assertion failure\n    clause K: failed at " \
                                 "#{at}\n      RSpec::Expectations::ExpectationNotMetError: expected: \"the first " \
                                 "assertion of K\"")
      expect(r.block).not_to include("the second failing assertion of K")
    end

    it "gives t.clause's result: passed? and the block's value, or nil when it failed" do
      seen = []
      c = k_and_j(:results) do |_g, t|
        seen << t.clause(:K) { 42 }
        seen << t.clause(:J) { expect(1).to eq(2) }
      end
      run(c)
      expect(seen.first(2).map { |x| [x.passed?, x.value] }).to eq([[true, 42], [false, nil]])
    end
  end

  describe "needs and the dependent pattern" do
    def dependent(id, needs)
      shape = toy(:no_value, "", "")
      wrong_x = toy(:wrong_x, "y", "y")
      x = toy(:x, "x", "x")
      Nmax.claim(geo, id, **common, clauses: { A: "an answer comes back", B: "the answer is x" },
                                    **(needs ? { needs: { B: [:A] } } : {}), faithful: [x],
                                    fails_if: { A: [shape], B: [wrong_x] }) do |g, t|
        answer = g.answer("q")
        r = t.clause(:A) do
          expect(answer).not_to eq("")
          answer
        end
        next unless r.passed?

        t.clause(:B) { expect(r.value).to eq("x") }
      end
    end

    it "exempts the dependent clause in its premise's world" do
      r = run(dependent(:dependent_needs, true))
      expect([r.green?, r.message]).to eq([true, nil])
    end

    it "is red without needs: the dependent clause isn't reached in the premise's world" do
      r = run(dependent(:dependent_alone, false))
      expect(r.green?).to be(false)
      expect(r.message).to include("wrong-world stand-in no_value (for clause A), clause B: needs a pass, " \
                                   "got not reached")
    end
  end

  describe "an assertion failure or an error (writer's call 3)" do
    it "errors the run when a probe raises inside clause B after A failed, naming B" do
      c = Nmax.claim(geo, :probe_in_b, **common, clauses: { A: "a", B: "b" }, faithful: [faithful],
                                                 fails_if: { A: [always_zero], B: [always_ok] }) do |g, t|
        r = t.clause(:A) do
          expect(g.answer("q")).to eq("OK")
          { x: 1 }
        end
        t.clause(:B) { expect(r.value.fetch(:x)).to eq(1) }
      end
      errors = rows(run_of(run(c), wrong("always_zero")))[:errors]
      expect(errors.length).to eq(1)
      expect(errors.first[:kind]).to eq(:cause)
      expect(errors.first[:text]).to start_with("clause B: the assertion raised NoMethodError: undefined method " \
                                                "`fetch' for nil").and end_with(", not an assertion failure")
    end

    it "reads an ExpectationNotMetError and aggregate_failures' failure inside a clause as assertion failures" do
      c = k_and_j(:both_assertion_kinds) do |_g, t|
        t.clause(:K) { expect(1).to eq(2) }
        t.clause(:J) do
          aggregate_failures do
            expect(1).to eq(2)
            expect(3).to eq(4)
          end
        end
      end
      run_ = run_of(run(c), faithful_run)
      expect([outcomes(run_), rows(run_)[:errors]]).to eq([[["K", :failed], ["J", :failed]], []])
    end

    it "errors the run on a StandardError, a ScriptError or a SystemStackError inside a clause" do
      raised = [TypeError.new("no implicit conversion"), NotImplementedError.new("not here"),
                SystemStackError.new("stack level too deep")]
      seen = []
      c = stated(:errors_in_clause) do |_g, t|
        e = raised[seen.length % raised.length]
        seen << e
        t.asserting { raise e }
      end
      r = run(c)
      texts = r.runs.flat_map { |x| rows(x)[:errors] }.map { |x| x[:text] }
      expect(texts).to eq(["t.asserting: the assertion raised TypeError: no implicit conversion, not an assertion " \
                           "failure", "t.asserting: the assertion raised NotImplementedError: not here, not an " \
                                      "assertion failure", "t.asserting: the assertion raised SystemStackError: " \
                                                           "stack level too deep, not an assertion failure"])
    end

    it "errors the run on anything raised outside a clause, an assertion failure included, with its cause" do
      raised = [ArgumentError.new("bad address"), RSpec::Expectations::ExpectationNotMetError.new("outside")]
      seen = []
      c = stated(:outside_a_clause) do |_g, _t|
        e = raised[seen.length % raised.length]
        seen << e
        raise e
      end
      r = run(c)
      expect(r.runs.first(2).map { |x| rows(x)[:errors] }).to eq(
        [[{ kind: :threw, message: "ArgumentError: bad address" }],
         [{ kind: :threw, message: "RSpec::Expectations::ExpectationNotMetError: outside" }]]
      )
      expect(r.runs.first[:at]).to match(site)
    end

    [Interrupt.new, SystemExit.new(3)].each do |e|
      it "lets #{e.class} propagate, closing the value first" do
        closed = []
        value = Class.new { define_method(:close) { closed << :closed } }
        stand = Nmax.stand_in(geo, :"closing_#{e.class.name.downcase}") { value.new }
        id = :"propagates_#{e.class.name.downcase}"
        c = Nmax.claim(geo, id, **common, statement: "s", faithful: [stand], fails_if: [always_zero]) do |_g, _t|
          raise e
        end
        caught = NativeSupport.raised { run(c) }
        expect([caught, closed]).to eq([e, [:closed]])
      end
    end

    it "lets a double's MockExpectationError propagate" do
      c = stated(:propagates_mock) { |_g, _t| double("geo").distance }
      caught = NativeSupport.raised { run(c) }
      expect(caught.class).to be(RSpec::Mocks::MockExpectationError)
    end
  end

  describe "the run handle's own refusals" do
    it "errors the run for a nested clause, an unnamed asserting and an undeclared clause" do
      refused = []
      c = k_and_j(:refusals) do |_g, t|
        t.clause(:K) { t.clause(:J) { expect(1).to eq(1) } }
        t.asserting { expect(1).to eq(1) }
        begin
          t.clause(:TYPO) { nil }
        rescue Nmax::Error => e
          refused << e.message
          raise
        end
      end
      errors = rows(run_of(run(c), faithful_run))[:errors]
      expect(errors).to eq([{ kind: :nested_clause, clause: "J" }, { kind: :unnamed_asserting },
                            { kind: :undeclared_clause, claim: "refusals", clause: "TYPO" }])
      expect(refused.first).to eq("nmax: t.clause(TYPO): the run is errored (its cause is in the claim's report)")
    end

    it "errors the run for t.clause in a claim with a statement" do
      c = stated(:clause_in_statement) { |_g, t| t.clause(:K) { nil } }
      expect(rows(run_of(run(c), faithful_run))[:errors])
        .to eq([{ kind: :undeclared_clause, claim: "clause_in_statement", clause: "K" }])
    end
  end

  describe "t.asserting and the implicit clause" do
    it "records the implicit clause passed, and failed when its assertion fails" do
      c = stated(:implicit) { |g, t| t.asserting { expect(g.answer("1600 Amphitheatre Parkway")).to eq("OK") } }
      r = run(c)
      expect([outcomes(run_of(r, faithful_run)), outcomes(run_of(r, wrong("always_zero")))])
        .to eq([[["statement", :passed]], [["statement", :failed]]])
      expect(r.green?).to be(true)
    end

    it "keeps t.asserting's failure the body rescues and raises again a failure, not an error" do
      c = stated(:rethrown) do |g, t|
        t.asserting { expect(g.answer("x")).to eq("OK") }
      rescue RSpec::Expectations::ExpectationNotMetError # rubocop:disable Lint/UselessRescue
        raise
      end
      zero = run_of(run(c), wrong("always_zero"))
      expect([outcomes(zero), rows(zero)[:errors]]).to eq([[["statement", :failed]], []])
    end

    it "keeps t.asserting's failure the body rescues and swallows failed" do
      c = stated(:swallowed) do |g, t|
        t.asserting { expect(g.answer("x")).to eq("OK") }
      rescue RSpec::Expectations::ExpectationNotMetError
        nil
      end
      zero = run_of(run(c), wrong("always_zero"))
      expect([outcomes(zero), rows(zero)[:errors]]).to eq([[["statement", :failed]], []])
    end
  end

  describe "not reached" do
    it "is red when a clause is never asserted, and when a statement's body never calls t.asserting" do
      named = run(k_and_j(:never_j) { |_g, t| t.clause(:K) { expect(1).to eq(1) } })
      implicit = run(stated(:never_asserted) { |_g, _t| nil })
      expect(named.message).to include("faithful stand-in faithful_geo, clause J: needs a pass, got not reached")
      expect(implicit.message).to include("faithful stand-in faithful_geo: needs a pass, got not reached")
    end
  end

  describe "sealing" do
    it "refuses t.clause after its run ended, recording nothing" do
      said = []
      handles = []
      later = Class.new do
        define_method(:close) do
          handles.last.clause(:K) { nil }
        rescue Nmax::Error => e
          said << e.message
        end
      end
      stand = Nmax.stand_in(geo, :asserts_at_close) { later.new }
      c = Nmax.claim(geo, :sealed, **common, clauses: { K: "k" }, faithful: [stand], fails_if: { K: [always_zero] }) do
        |_g, t|
        handles << t
      end
      r = run(c)
      expect(outcomes(run_of(r, { kind: :faithful, world: "asserts_at_close" }))).to eq([])
      expect(said.first).to eq("nmax: clause K asserted after its run ended")
    end

    it "refuses t.asserting after its run ended" do
      handles = []
      run(stated(:sealed_asserting) { |_g, t| handles << t })
      caught = NativeSupport.raised { handles.first.asserting { nil } }
      expect([caught.class, caught&.message]).to eq([Nmax::Error, "nmax: t.asserting asserted after its run ended"])
    end
  end

  describe "factories and close" do
    it "leaves no row when a stand-in's factory raises, placed where it raised" do
      broken = Nmax.stand_in(geo, :broken_factory) { raise "no geocoder here" }
      r = run(stated(:factory_raises, fails_if: [broken]) { |g, t| t.asserting { expect(g.answer("x")).to eq("OK") } })
      run_ = run_of(r, wrong("broken_factory"))
      expect(run_[:result])
        .to eq(kind: :no_row, reason: { kind: :factory_failed, message: "RuntimeError: no geocoder here" })
      expect(run_[:at]).to match(site)
    end

    it "leaves no row when the value's close raises, its cause after the run's" do
      value = Class.new(RunnerSpecGeo) { define_method(:close) { raise "close failed" } }
      closing = Nmax.stand_in(geo, :close_raises) { value.new("OK", "ZERO_RESULTS") }
      r = run(Nmax.claim(geo, :close_raises, **common, statement: "s", faithful: [closing], fails_if: [always_zero]) do
        |g, t|
        t.asserting { expect(g.answer("x")).to eq("OK") }
      end)
      faithful_close = run_of(r, { kind: :faithful, world: "close_raises" })
      expect(faithful_close[:dispose]).to eq(kind: :threw, message: "RuntimeError: close failed")
      expect(faithful_close[:at]).to match(site)
      expect(r.message).to include("close raised: RuntimeError: close failed")
      expect(r.green?).to be(false)
    end

    it "closes each run's value once, after its body" do
      log = []
      value = Class.new { define_method(:close) { log << :close } }
      logged = Nmax.stand_in(geo, :logged) { (log << :make) && value.new }
      run(Nmax.claim(geo, :closes_each, **common, statement: "s", faithful: [logged], fails_if: [always_zero]) do
        |_g, t|
        log << :body
        t.asserting { nil }
      end)
      expect(log).to eq(%i[make body close body body])
    end

    it "runs the subject's unreachable factory for the unreachable run" do
      seen = []
      r = run(stated(:unreachable_value) do |g, t|
        (seen << g.class) && t.asserting do
          expect(g.answer("x")).to eq("OK")
        end
      end)
      expect(seen).to include(RunnerSpecDown)
      expect(rows(run_of(r, unreachable_run))[:errors]).to eq(
        [{ kind: :cause, text: "t.asserting: the assertion raised RuntimeError: connection refused, not an assertion " \
                               "failure" }]
      )
      expect(r.green?).to be(true)
    end
  end

  describe "the body's receiver" do
    it "is the context given, so its helpers work inside the body" do
      context = Object.new
      def context.helper = "from the context"
      seen = []
      Nmax.run_claim(stated(:in_context) { |_g, _t| seen << helper }, :fast, context: context)
      expect(seen.uniq).to eq(["from the context"])
    end
  end

  describe "the report" do
    it "announces each run's name before it starts, in order" do
      lines = []
      run(stated(:announced) { |g, t| t.asserting { expect(g.answer("x")).to eq("OK") } }, announce: lines.method(:<<))
      expect(lines).to eq(["nmax: announced: faithful stand-in faithful_geo", "nmax: announced: wrong-world " \
                                                                              "stand-in always_zero",
                           "nmax: announced: unreachable stand-in of toy:geo"])
    end

    it "gives a red claim's text: its header, the reasons, then the block" do
      r = run(stated(:red_text) { |_g, t| t.asserting { nil } })
      expect(r.message).to start_with("a known address returns OK\n  scope: a toy geocoder in this process: no " \
                                      "network\n  version: any\n")
      expect(r.message).to end_with(r.block)
      expect(r.block).to start_with("nmax: red_text: runs")
    end

    it "shows an errored run's backtrace: the body's frames, none of nmax's" do
      r = run(stated(:backtrace) { |_g, _t| Integer("x") })
      lines = r.runs.first[:backtrace].to_s.lines(chomp: true)
      expect(lines.last).to match(/\Aat block .+ \(#{Regexp.escape(here)}:\d+\)\z/)
      expect(lines.grep(%r{lib/nmax/})).to eq([])
      expect(lines.first).to match(/\Aat Integer \(<internal:kernel>:\d+\)\z/)
      expect(r.message).to include("ArgumentError: invalid value for Integer(): \"x\"")
    end

    it "is red with the header when the neighbourhood is invalid, and runs nothing" do
      made = []
      first = Nmax.stand_in(geo, :dup) { (made << 1) && RunnerSpecGeo.new("OK", "ZERO_RESULTS") }
      second = Nmax.stand_in(geo, :dup) { (made << 2) && RunnerSpecGeo.new("OK", "OK") }
      r = run(Nmax.claim(geo, :invalid_neighbourhood, **common, statement: "s", faithful: [first],
                                                                fails_if: [second]) { |_g, t| t.asserting { nil } })
      expect([r.green?, r.block, r.runs, made]).to eq([false, nil, [], []])
      expect(r.message).to start_with("s\n  scope: ")
    end
  end
end
