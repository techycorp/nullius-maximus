# frozen_string_literal: true

require_relative "../support/native"

# The binding reads Ruby values by hand and fails closed (writer's call 8):
# every key is required, nil included, so a missing, misspelt or unknown
# key, a key that isn't a Symbol, a value of the wrong type and an unknown
# tag are each refused with an exact Nmax::Error, never read as absent or
# ignored, as bindings/node/ts/tests/integration/misspelt-keys.test.ts and nmax-py's
# test_misspelt_keys.py. Each case's correct spelling is accepted and
# judged as it says (the control).
RSpec.describe "the binding's reading of keys" do
  before(:context) { NativeSupport.load! }

  def world(key, id)
    { key: key, id: id, interface: { key: 1, about: "geo" }, depends_on: [] }
  end

  def claim
    {
      key: 2, id: "c", interface: { key: 1, about: "geo" }, control: { kind: :none },
      faithful: [world(10, "f")], form: { kind: :statement, fails_if: [{ kind: :stand_in, world: world(11, "w") }] }
    }
  end

  def with_control
    claim.merge(control: { kind: :claim, key: 3, id: "k" })
  end

  def control
    claim.merge(key: 3, id: "k")
  end

  def run(run, result, dispose = { kind: :ok })
    { run: run, result: result, dispose: dispose, at: nil, backtrace: nil }
  end

  def rows(outcome)
    { kind: :rows, events: [{ clause: "statement", site: nil, outcome: outcome }], errors: [] }
  end

  def faithful(result, dispose = { kind: :ok })
    run({ kind: :faithful, world: "f" }, result, dispose)
  end

  def no_row
    faithful({ kind: :no_row, reason: { kind: :real_failed, message: "m" } })
  end

  def failed_event
    faithful(rows({ kind: :failed, cause: "no", at: nil }))
  end

  def dispose_threw
    faithful(rows({ kind: :passed }), { kind: :threw, message: "d" })
  end

  # Judges the claim's faithful run `faithful_run` beside a wrong world that
  # failed and an unreachable stand-in that errored.
  def judge_faithful(faithful_run)
    Nmax::Native.judge({ claim: claim, control: nil }, :fast, [
                         faithful_run,
                         run({ kind: :wrong_world, world: "w" }, rows({ kind: :failed, cause: "no", at: nil })),
                         run({ kind: :unreachable, about: "geo" },
                             { kind: :rows, events: [], errors: [{ kind: :threw, message: "x" }] })
                       ])
  end

  # "returned", or the raised exception's class and message.
  def refusal(&)
    e = NativeSupport.raised(&)
    e.nil? ? "returned" : "#{e.class}: #{e.message}"
  end

  def without(hash, key)
    hash.except(key)
  end

  def misspelt(hash, before, after)
    hash.to_h { |k, v| [k == before ? after : k, v] }
  end

  describe "a run's keys" do
    it "accepts a run that left no row, judged red (control)" do
      expect(judge_faithful(no_row)[:green]).to be(false)
    end

    it "refuses :result missing" do
      expect(refusal { judge_faithful(without(no_row, :result)) }).to eq("Nmax::Error: nmax: run: missing key :result")
    end

    it "refuses :result misspelt" do
      expect(refusal { judge_faithful(misspelt(no_row, :result, :reslt)) })
        .to eq("Nmax::Error: nmax: run: unknown key :reslt")
    end

    it "refuses an unknown key beside the right ones" do
      expect(refusal { judge_faithful(no_row.merge(resul: nil)) }).to eq("Nmax::Error: nmax: run: unknown key :resul")
    end

    it "refuses :dispose missing, the correct spelling judged red" do
      expect(judge_faithful(dispose_threw)[:green]).to be(false)
      expect(refusal { judge_faithful(without(dispose_threw, :dispose)) })
        .to eq("Nmax::Error: nmax: run: missing key :dispose")
    end

    it "refuses :at missing, never reading it as nil" do
      expect(refusal { judge_faithful(without(no_row, :at)) }).to eq("Nmax::Error: nmax: run: missing key :at")
    end

    it "refuses a String key where a Symbol belongs" do
      expect(refusal { judge_faithful(misspelt(no_row, :result, "result")) })
        .to eq('Nmax::Error: nmax: run: a key must be a Symbol, not the String "result"')
    end

    it "refuses :at of the wrong type" do
      expect(refusal { judge_faithful(no_row.merge(at: 1)) })
        .to eq("Nmax::Error: nmax: run: :at must be a String or nil, not the Integer 1")
    end

    it "refuses a run that isn't a Hash" do
      expect(refusal { judge_faithful([]) }).to eq("Nmax::Error: nmax: judge: runs[0] must be a Hash, not an Array")
    end
  end

  describe "an event's keys" do
    it "accepts a failed event, judged red (control)" do
      expect(judge_faithful(failed_event)[:green]).to be(false)
    end

    it "refuses :outcome missing" do
      expect(refusal do
        judge_faithful(faithful({ kind: :rows, events: [{ clause: "statement", site: nil }], errors: [] }))
      end)
        .to eq("Nmax::Error: nmax: event: missing key :outcome")
    end

    it "refuses an unknown outcome kind" do
      expect(refusal { judge_faithful(faithful(rows({ kind: :pased }))) })
        .to eq("Nmax::Error: nmax: event_outcome: unknown kind :pased, expected one of :passed, :failed")
    end

    it "refuses an outcome kind that isn't a Symbol" do
      expect(refusal { judge_faithful(faithful(rows({ kind: "passed" }))) })
        .to eq('Nmax::Error: nmax: event_outcome: :kind must be a Symbol, not the String "passed"')
    end

    it "refuses an outcome with no kind" do
      expect(refusal do
        judge_faithful(faithful(rows({})))
      end).to eq("Nmax::Error: nmax: event_outcome: missing key :kind")
    end

    it "refuses a failed outcome's :at missing" do
      expect(refusal { judge_faithful(faithful(rows({ kind: :failed, cause: "no" }))) })
        .to eq("Nmax::Error: nmax: event_outcome: missing key :at")
    end

    it "refuses a key the outcome's kind doesn't have" do
      expect(refusal { judge_faithful(faithful(rows({ kind: :passed, cause: "no" }))) })
        .to eq("Nmax::Error: nmax: event_outcome: unknown key :cause")
    end

    it "refuses events that aren't an Array" do
      expect(refusal { judge_faithful(faithful({ kind: :rows, events: {}, errors: [] })) })
        .to eq("Nmax::Error: nmax: run_result: :events must be an Array, not a Hash")
    end

    it "refuses an event that isn't a Hash, naming its index" do
      expect(refusal { judge_faithful(faithful({ kind: :rows, events: [nil], errors: [] })) })
        .to eq("Nmax::Error: nmax: run_result: :events[0] must be a Hash, not nil")
    end
  end

  describe "a claim's and a neighbourhood's control" do
    it "refuses a claim's :control missing, the claim with it planned (control)" do
      expect(Nmax::Native.plan(with_control, :real).first).to eq(run: { kind: :control, control: "k" },
                                                                 name: "control k")
      expect(refusal { Nmax::Native.plan(without(with_control, :control), :real) })
        .to eq("Nmax::Error: nmax: claim: missing key :control")
    end

    it "refuses a neighbourhood's :control missing, the whole one valid (control)" do
      whole = { claim: with_control, control: control }
      expect(Nmax::Native.validate(whole)[:violations]).to eq([])
      expect(refusal { Nmax::Native.validate(without(whole, :control)) })
        .to eq("Nmax::Error: nmax: neighbourhood: missing key :control")
    end

    it "refuses an argument of the wrong type, naming the call and the argument" do
      expect(refusal { Nmax::Native.validate(nil) })
        .to eq("Nmax::Error: nmax: validate: neighbourhood must be a Hash, not nil")
      expect(refusal { Nmax::Native.plan(claim, "fast") })
        .to eq('Nmax::Error: nmax: plan: tier must be one of :fast, :real, not the String "fast"')
    end

    {
      "missing" => [:with_control, nil,
                    "nmax: claim c names control k (key 3), but the neighbourhood has no control"],
      "another" => [:with_control, 4,
                    "nmax: claim c names control k (key 3), but the neighbourhood's control is k (key 4)"],
      "unnamed" => [:claim, 3, "nmax: claim c has no control, but the neighbourhood gives control k (key 3)"]
    }.each do |name, (which, key, text)|
      it "refuses a neighbourhood whose control isn't the one the claim names (#{name})" do
        given = key.nil? ? nil : control.merge(key: key)
        expect(refusal { Nmax::Native.validate({ claim: send(which), control: given }) }).to eq("Nmax::Error: #{text}")
      end
    end
  end

  describe "the version check's inputs (Decision 43)" do
    made = { kind: :made, dispose: { kind: :ok }, at: nil, backtrace: nil }.freeze
    declared = { kind: :range, text: "=2" }.freeze
    answered = { kind: :answered, answer: "2" }.freeze
    failed_probe = { kind: :failed, message: "m", at: nil }.freeze
    in_version = "Nmax::Error: "

    define_method(:judge_real_with) do |version|
      Nmax::Native.judge_real({ claim: claim, control: nil }, made,
                              [run({ kind: :real }, rows({ kind: :passed }))], version)
    end

    {
      "declared" => [{ declared: declared, probe: answered }, { declard: declared, probe: answered },
                     "nmax: version_input: unknown key :declard"],
      "probe" => [{ declared: declared, probe: answered }, { declared: declared, prob: answered },
                  "nmax: version_input: unknown key :prob"],
      "answer" => [{ declared: declared, probe: answered }, { declared: declared, probe: { kind: :answered } },
                   "nmax: probed: missing key :answer"],
      "message" => [{ declared: declared, probe: failed_probe },
                    { declared: declared, probe: { kind: :failed, mesage: "m", at: nil } },
                    "nmax: probed: unknown key :mesage"],
      "probe kind" => [{ declared: declared, probe: answered },
                       { declared: declared, probe: answered.merge(kind: :answred) },
                       "nmax: probed: unknown kind :answred, expected one of :no_probe, :not_run, :answered, :failed"],
      "declared kind" => [{ declared: declared, probe: answered },
                          { declared: declared.merge(kind: :rang), probe: answered },
                          "nmax: declared_version: unknown kind :rang, expected one of :any, :range, :exact"]
    }.each do |name, (accept, refuse, text)|
      it "refuses #{name} misspelt or missing, accepting it spelt right" do
        note = accept[:probe] == failed_probe ? "geo's version probe failed (m)" : "geo is 2; the claim says =2"
        expect(judge_real_with(accept)[:version_note]).to eq("nmax: c: version: #{note}")
        expect(refusal { judge_real_with(refuse) }).to eq("#{in_version}#{text}")
      end
    end
  end

  describe "a failure text's keys" do
    header = { stated: { kind: :statement, statement: "s" }, scope: "x", version: { kind: :any },
               depends_on: [] }.freeze
    observed = { kind: :observed, text: "=2 (geo is 3)" }.freeze

    define_method(:red_text_with) { |failure| Nmax::Native.red_text(header, failure, nil) }

    it "accepts the failure spelt right (control)" do
      expect(red_text_with({ text: "t", version_field: observed }).lines(chomp: true)[2..])
        .to eq(["  version: =2 (geo is 3)", "t"])
    end

    {
      "text" => [{ txt: "t", version_field: observed }, "nmax: failure_text: unknown key :txt"],
      "version_field" => [{ text: "t" }, "nmax: failure_text: missing key :version_field"],
      "observed text" => [{ text: "t", version_field: { kind: :observed } }, "nmax: version_field: missing key :text"],
      "version field kind" => [{ text: "t", version_field: observed.merge(kind: :observd) },
                               "nmax: version_field: unknown kind :observd, expected one of :declared, :observed"]
    }.each do |name, (refuse, text)|
      it "refuses #{name} misspelt or missing" do
        expect(refusal { red_text_with(refuse) }).to eq("Nmax::Error: #{text}")
      end
    end
  end
end
