# frozen_string_literal: true

require "json"

require_relative "../support/native"

# Each of the binding's calls through Nmax::Native: its arguments read field
# for field into the core's types and its result given back as plain data,
# worded in Ruby's vocabulary (Vocabulary::RUBY), as nmax-py's
# test_calls.py. Texts are those of the core's `bind` tests
# (crates/nmax-core/src/bind/*/tests.rs).
RSpec.describe "Nmax::Native's calls" do
  before(:context) { NativeSupport.load! }

  geo = { key: 1, about: "geo" }.freeze
  define_method(:geo) { geo }

  def world(key, id)
    { key: key, id: id, interface: geo, depends_on: [] }
  end

  # real-judge.test.ts's control and claim: the claim has no faithful
  # stand-in, a perturbation, and the control.
  def control
    {
      key: 3, id: "ctl_k", interface: geo, control: { kind: :none }, faithful: [world(10, "f")],
      form: { kind: :statement, fails_if: [{ kind: :stand_in, world: world(11, "w") }] }
    }
  end

  def claim
    {
      key: 2, id: "geo_c", interface: geo, control: { kind: :claim, key: 3, id: "ctl_k" }, faithful: [],
      form: {
        kind: :statement,
        fails_if: [{ kind: :perturbation, world: world(12, "p") }, { kind: :stand_in, world: world(11, "w") }]
      }
    }
  end

  def neighbourhood
    { claim: claim, control: control }
  end

  def ok
    { kind: :ok }
  end

  def ctl
    { kind: :control, control: "ctl_k" }
  end

  def real
    { kind: :real }
  end

  def pert
    { kind: :perturbation, perturbation: "p" }
  end

  def in_process
    { kind: :in_process, world: "w" }
  end

  def no_probe
    { declared: { kind: :any }, probe: { kind: :no_probe } }
  end

  def made
    { kind: :made, dispose: ok, at: nil, backtrace: nil }
  end

  def ran(run, passed)
    outcome = passed ? { kind: :passed } : { kind: :failed, cause: "no", at: nil }
    {
      run: run, result: { kind: :rows, events: [{ clause: "statement", site: nil, outcome: outcome }], errors: [] },
      dispose: ok, at: nil, backtrace: nil
    }
  end

  def green_runs
    [ran(ctl, true), ran(real, true), ran(pert, false), ran(in_process, false)]
  end

  def reasons(failure)
    expect(failure).not_to be_nil
    failure.lines(chomp: true)[1..]
  end

  it "gives the version and commit build.json records" do
    build = JSON.parse(File.read(File.expand_path("../../lib/nmax/build.json", __dir__)))
    expect(Nmax::Native.version).to eq(version: build["version"], commit: build["commit"])
  end

  it "plans the claim's runs in running order" do
    expect(Nmax::Native.plan(claim, :real)).to eq(
      [
        { run: ctl, name: "control ctl_k" },
        { run: real, name: "the real system" },
        { run: pert, name: "perturbation p in the claim's process" },
        { run: in_process, name: "wrong-world stand-in w in the claim's process" }
      ]
    )
    expect(Nmax::Native.plan(control, :fast).map { |p| p[:name] })
      .to eq(["faithful stand-in f", "wrong-world stand-in w", "unreachable stand-in of geo"])
  end

  it "judges good runs green and bad ones red with reasons" do
    runs = [
      ran({ kind: :faithful, world: "f" }, true),
      ran({ kind: :wrong_world, world: "w" }, true),
      {
        run: { kind: :unreachable, about: "geo" },
        result: { kind: :rows, events: [], errors: [{ kind: :threw, message: "x" }] },
        dispose: ok, at: nil, backtrace: nil
      }
    ]
    judged = Nmax::Native.judge({ claim: control, control: nil }, :fast, runs)
    expect(judged[:green]).to be(false)
    expect(reasons(judged[:failure])).to eq(["  wrong-world stand-in w: needs an assertion failure, got a pass"])
    expect(judged[:block]).to start_with("nmax: ctl_k: runs")
    expect(judged[:version_field]).to eq(kind: :declared)
  end

  it "skips the real run after a control that failed" do
    expect(Nmax::Native.real_skip(neighbourhood, real, [ran(ctl, false)]))
      .to eq(kind: :skip, reason: { kind: :skipped_control_failed })
    expect(Nmax::Native.real_skip(neighbourhood, real, [ran(ctl, true)])).to eq(kind: :run)
  end

  it "words a raising close in Ruby's vocabulary in the real tier" do
    expect(Nmax::Native.judge_real(neighbourhood, made, green_runs, no_probe)[:green]).to be(true)
    threw = Nmax::Native.judge_real(
      neighbourhood, { kind: :made, dispose: { kind: :threw, message: "d" }, at: "a.rb:7", backtrace: nil },
      green_runs, no_probe
    )
    expect(reasons(threw[:failure])).to eq(
      [
        "  control ctl_k: needs a pass, didn't run (close raised: d) at a.rb:7",
        "  the real system: needs a pass, didn't run (close raised: d) at a.rb:7"
      ]
    )
  end

  it "joins the version check in the real tier" do
    judged = Nmax::Native.judge_real(
      neighbourhood, made, green_runs,
      { declared: { kind: :range, text: "=2.1.339" }, probe: { kind: :answered, answer: "2.1.340" } }
    )
    check = "geo is 2.1.340, the claim says =2.1.339: read the changelog, then update the claim's version"
    expect(judged[:green]).to be(false)
    expect(judged[:failure]).to eq("the version check failed:\n  #{check}")
    expect(judged[:version_note]).to eq("nmax: geo_c: version: #{check}")
    expect(judged[:version_field]).to eq(kind: :observed, text: "=2.1.339 (geo is 2.1.340)")
  end

  it "records the runs' rows" do
    expect(Nmax::Native.table_of_runs(neighbourhood, green_runs)).to eq(
      stand_in: [],
      unreachable: [],
      real: [{ claim: "geo_c", clause: "statement", outcome: :pass }],
      ctl: [{ claim: "geo_c", control: "ctl_k", outcome: :pass }],
      proc: [
        { claim: "geo_c", clause: "statement", world: "p", outcome: :assert_fail },
        { claim: "geo_c", clause: "statement", world: "w", outcome: :assert_fail }
      ]
    )
  end

  it "gives a verdict on a run table, or refuses a row given twice" do
    row = { claim: "c0", clause: "k0", outcome: :pass }
    raw = { kind: :raw, claim: { id: "c0", about: "a0", clauses: ["k0"], needs: [], evidence: { kind: :source } } }
    table = { stand_in: [], unreachable: [], real: [row], ctl: [], proc: [] }
    expect(Nmax::Native.verdict_table(table, raw, :real)).to eq(green: true, reasons: [])
    refused = NativeSupport.raised { Nmax::Native.verdict_table(table.merge(real: [row, row]), raw, :real) }
    expect([refused.class, refused&.message])
      .to eq([Nmax::Error, "nmax: run table: real row claim c0, clause k0 given twice"])
  end

  it "names the run it announces" do
    expect(Nmax::Native.announce("geo_c", pert)).to eq("nmax: geo_c: perturbation p in the claim's process")
  end

  describe "red_text" do
    header = {
      stated: { kind: :statement, statement: "geocoding a known address returns OK" },
      scope: "a toy geocoder in this process: no network", version: { kind: :any }, depends_on: []
    }.freeze

    it "gives the header, the failure, then the block" do
      expect(Nmax::Native.red_text(header, { text: "the neighbourhood is invalid", version_field: { kind: :declared } },
                                   "nmax: geo_c: runs")).to eq(
                                     "geocoding a known address returns OK\n  " \
                                     "scope: a toy geocoder in this process: no network\n  " \
                                     "version: any\n" \
                                     "the neighbourhood is invalid\n" \
                                     "nmax: geo_c: runs"
                                   )
      observed = { text: "f", version_field: { kind: :observed, text: "=2 (geo is 3)" } }
      expect(Nmax::Native.red_text(header, observed, nil).lines(chomp: true)[2..])
        .to eq(["  version: =2 (geo is 3)", "f"])
    end

    it "states a claim's clauses and its dependencies" do
      clauses = header.merge(
        stated: { kind: :clauses, clauses: [{ name: "A", text: "a" }, { name: "B", text: "b" }] },
        depends_on: [{ id: "stateless", statement: "it is stateless" }]
      )
      text = Nmax::Native.red_text(clauses, { text: "f", version_field: { kind: :declared } }, nil)
      expect(text).to start_with("A: a\nB: b\n")
      expect(text.lines(chomp: true)).to include("  depends on assumption stateless: it is stateless")
    end
  end

  it "gives the core's assumption report" do
    expect(Nmax::Native.assumption_report("geo", "it is stateless", "seen in its docs")).to eq(
      "nmax: assumption (a report, not a check)\n  " \
      "about:     geo\n  " \
      "statement: it is stateless\n  " \
      "context:   seen in its docs"
    )
  end

  it "gives the core's strict-mode refusal, in Ruby's declarations" do
    expect(Nmax::Native.strict_refusal("webmock", "spec/geo_spec.rb:7")).to eq(
      "nmax: strict mode refused a webmock stub registered at spec/geo_spec.rb:7, outside a stand-in's factory: " \
      "install it in a stand-in's factory (`Nmax.stand_in`), or an own-code stand-in's (`Nmax.own_stand_in`) for " \
      "our own code"
    )
    refused = NativeSupport.raised { Nmax::Native.strict_refusal("webmock", 7) }
    expect([refused.class, refused&.message])
      .to eq([Nmax::Error, "nmax: strict_refusal: site must be a String, not the Integer 7"])
  end

  it "counts and judges the ratchet in Ruby's vocabulary" do
    expect(Nmax::Native.ratchet_count(["stateless nmax_assumption", "known_address nmax_fast"]))
      .to eq(kind: :counted, count: 1)
    expect(Nmax::Native.ratchet_count([])).to eq(kind: :refused, message: "rspec listed no test at all")
    expect(Nmax::Native.ratchet_judge(1, "nmax-assumptions", "1\n")[:kind]).to eq(:ok)
    expect(Nmax::Native.ratchet_judge(2, "nmax-assumptions", "1\n")[:kind]).to eq(:refused)
    expect(Nmax::Native.ratchet_judge(1, "nmax-assumptions", nil)[:kind]).to eq(:refused)
  end

  it "refuses a count that isn't a non-negative Integer" do
    expect(Nmax::Native.ratchet_judge(0, "nmax-assumptions", "0\n")[:kind]).to eq(:ok)
    [[true, "true"], [-1, "the Integer -1"], [1.0, "the Float 1.0"]].each do |count, shown|
      refused = NativeSupport.raised { Nmax::Native.ratchet_judge(count, "nmax-assumptions", "1\n") }
      expect([refused.class, refused&.message])
        .to eq([Nmax::Error, "nmax: ratchet_judge: declared must be a non-negative Integer, not #{shown}"])
    end
  end

  describe "Nmax::Error" do
    def refusal
      NativeSupport.raised { Nmax::Native.validate(nil) }
    end

    it "is named Nmax::Error, under Nmax" do
      expect(refusal.class.name).to eq("Nmax::Error")
    end

    it "survives Marshal" do
      copied = begin
        Marshal.load(Marshal.dump(refusal))
      rescue TypeError => e
        e
      end
      expect([copied.class, copied.message]).to eq([refusal.class, refusal.message])
    end
  end

  describe "the declaration checks" do
    def given(text)
      { kind: :given, text: text }
    end

    def ref(kind, label)
      { kind: kind, label: label }
    end

    def subject_ref
      ref(:subject, "geo")
    end

    def subject_decl
      {
        options: { kind: :given, keys: %w[about real unreachable version_probe] }, about: given("geo"),
        real: { kind: :function }, unreachable: { kind: :function }, version_probe: { kind: :function }
      }
    end

    def stand_in_decl
      {
        subject: subject_ref, name: given("faithful_geo"), factory: { kind: :function }, options: { kind: :absent },
        depends_on: { kind: :absent }
      }
    end

    def claim_decl
      {
        subject: subject_ref, name: given("known_address"),
        options: { kind: :given, keys: %w[statement scope version control faithful fails_if] },
        statement: given("a known address returns OK"), clauses: { kind: :absent }, needs: { kind: :absent },
        scope: given("a toy subject in this test process"), version: { kind: :any }, depends_on: { kind: :absent },
        control: { kind: :none }, faithful: { kind: :given, refs: [ref(:stand_in, "faithful_geo")] },
        fails_if: { kind: :flat, refs: [ref(:stand_in, "always_zero")] }, body: { kind: :function }
      }
    end

    it "checks a subject in Ruby's words" do
      expect(Nmax::Native.check_subject(subject_decl)).to eq([])
      expect(Nmax::Native.check_subject(subject_decl.merge(version_probe: { kind: :other, found: "a String" })))
        .to eq(["Nmax.subject: `version_probe` is a callable, not a String"])
    end

    it "checks a stand-in in Ruby's words" do
      expect(Nmax::Native.check_stand_in(stand_in_decl)).to eq([])
      expect(Nmax::Native.check_stand_in(stand_in_decl.merge(options: { kind: :given, keys: ["dependsOn"] })))
        .to eq(["Nmax.stand_in: unknown key `dependsOn`; expected depends_on"])
    end

    it "checks a perturbation in Ruby's words" do
      decl = { subject: subject_ref, name: given("answers_ok"), factory: { kind: :function },
               options: { kind: :absent } }
      expect(Nmax::Native.check_perturbation(decl)).to eq([])
      expect(Nmax::Native.check_perturbation(decl.merge(options: { kind: :given, keys: ["depends_on"] }))).to eq(
        ["Nmax.perturbation: a perturbation has no `depends_on`: it is the real subject set up differently; " \
         "the claims listing it can declare their own"]
      )
    end

    it "refuses an own-code stand-in as a claim's control" do
      expect(Nmax::Native.check_claim(claim_decl)).to eq([])
      bad = claim_decl.merge(control: { kind: :given, control: ref(:own_code_stand_in, "own_geo") })
      expect(Nmax::Native.check_claim(bad))
        .to eq(["Nmax.claim: `control` is :none or a claim, not the own-code stand-in `own_geo`"])
    end

    it "checks a claim with clauses, needs and keyed wrong worlds" do
      decl = claim_decl.merge(
        options: { kind: :given, keys: %w[clauses needs scope version control fails_if] },
        statement: { kind: :absent },
        clauses: { kind: :given, clauses: [{ name: "A", text: given("a") }, { name: "B", text: given("b") }] },
        needs: { kind: :given, entries: [{ clause: "B", needs: ["A"] }] },
        faithful: { kind: :absent },
        fails_if: { kind: :keyed, entries: [{ clause: "A", refs: [ref(:stand_in, "z")] },
                                            { clause: "B", refs: [ref(:perturbation, "p")] }] }
      )
      expect(Nmax::Native.check_claim(decl)).to eq([])
      bad = decl.merge(clauses: { kind: :given, clauses: [{ name: "A", text: { kind: :other, found: "nil" } },
                                                          { name: "B", text: given("b") }] })
      expect(Nmax::Native.check_claim(bad)).to eq(["Nmax.claim: clause `A`'s text is a String, not nil"])
    end

    it "checks an assumption in Ruby's words" do
      ok = {
        name: given("stateless"), options: { kind: :given, keys: %w[about statement context] }, about: given("geo"),
        statement: given("it is stateless"), context: given("seen in its docs")
      }
      expect(Nmax::Native.check_assumption(ok)).to eq([])
      bad = ok.merge(options: { kind: :given, keys: %w[about statement] }, context: { kind: :absent })
      expect(Nmax::Native.check_assumption(bad)).to eq(['Nmax.assumption: `context` is required (`context: "…"`)'])
    end

    it "checks a source claim in Ruby's words" do
      sha = "d64421a1fcd56d17b6a6347935246fbd22052b74"
      ok = {
        name: given("oneshot"), options: { kind: :given, keys: %w[about statement scope version sources] },
        about: given("github:tokio-rs/tokio"), statement: given("a oneshot Sender sends at most once"),
        scope: given("tokio's source at one commit"), version: { kind: :exact, values: [sha] },
        depends_on: { kind: :absent },
        sources: {
          kind: :given,
          sources: [{
            kind: :given, keys: %w[url quote],
            url: given("https://github.com/tokio-rs/tokio/blob/#{sha}/tokio/src/sync/oneshot.rs"),
            quote: given("pub fn send(mut self, t: T) -> Result<(), T> {")
          }]
        }
      }
      expect(Nmax::Native.check_source(ok)).to eq([])
      expect(Nmax::Native.check_source(ok.merge(sources: { kind: :other, found: "a Hash" })))
        .to eq(["Nmax.source: `sources` is an Array of { url: …, quote: … }, not a Hash"])
    end
  end
end
