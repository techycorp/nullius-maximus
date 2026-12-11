# frozen_string_literal: true

require_relative "../support/native"

# A toy service: its id (counted across the file) and status; its close logs its id.
VersionProbeSvc = Struct.new(:id, :status, :log) do
  def close = log[:closed] << id
end

# The version probe in Ruby (Decision 43; TS's version-probe.test.ts and
# Python's test_version_probe.py): called once per real tier on the value
# `real` made, before any run, never on a perturbation's value nor in the
# fast tier; each red compared with its whole text up to the block, header
# included; after a red check every planned run still runs; without a
# probe, a declared version is noted as not checked. Reds:
# the archive's ruby-wrapper plan, "As built: RB5".
RSpec.describe "the version probe" do
  before(:context) { NativeSupport.load! }

  here = "spec/integration/version_probe_spec.rb"
  statement = "the status is 200"
  define_method(:here) { here }
  define_method(:statement) { statement }

  # A toy subject about `toy:<id>` whose probe answers what `probe` gives,
  # and the log of what its factories, probe and closes saw. Each
  # declaration here is made from one line, so each takes its own ID
  # ("Registration": one ID from one line declares one thing).
  def toy(id, probe, real_fails: false)
    log = { real: [], probed: [], perturbed: [], closed: [] }
    ids = [0]
    svc = lambda do |status|
      ids[0] += 1
      VersionProbeSvc.new(ids[0], status, log)
    end
    real = lambda do
      raise "no credentials" if real_fails

      svc[200].tap { |s| log[:real] << s.id }
    end
    probing = probe && lambda do |v|
      log[:probed] << (v.respond_to?(:id) ? v.id : 0)
      probe.call(v)
    end
    s = Nmax.subject(about: "toy:#{id}", real: real, unreachable: -> { svc[503] },
                     **(probing ? { version_probe: probing } : {}))
    [s, log, svc]
  end

  # A claim on a fresh toy subject, its perturbation breaking it (`server_error_<id>`) or not (`same_<id>`).
  def probed_claim(id, version, probe, same: false, real_fails: false)
    s, log, svc = toy(id, probe, real_fails: real_fails)
    ok = Nmax.stand_in(s, :"ok_#{id}") { svc[200] }
    p = Nmax.perturbation(s, :"#{same ? 'same' : 'server_error'}_#{id}") do |r|
      svc[same ? r.status : 500].tap { |x| log[:perturbed] << x.id }
    end
    c = Nmax.claim(s, id, statement: statement, scope: "a toy service in this process", version: version,
                          control: :none, faithful: [ok], fails_if: [p]) do |v, t|
      t.asserting { expect(v.status).to eq(200) }
    end
    [c, log]
  end

  def real(claim) = Nmax.run_claim(claim, :real, context: self)

  # What the real tier raised, or its report.
  def real_or_raised(claim)
    report = nil
    NativeSupport.raised { report = real(claim) } || report
  end

  def header(version) = "#{statement}\n  scope: a toy service in this process\n  version: #{version}"

  # A red report's message before its block, a place in this file written `L`.
  def red_text(message, id)
    message.to_s.split("\nnmax: #{id}: runs").first.to_s.gsub(/#{Regexp.escape(here)}:\d+/o, "#{here}:L")
  end

  def outside(id, answer, declared)
    "the version check failed:\n  toy:#{id} is #{answer}, the claim says #{declared}: read the changelog, then " \
      "update the claim's version"
  end

  pin = "=2.1.339"
  at_least = ">=2.1.339"
  define_method(:pin) { pin }
  define_method(:at_least) { at_least }

  describe "the version check's outcome" do
    [[:pin_met, pin, "2.1.339.4", "toy:pin_met is 2.1.339.4; the claim says =2.1.339"],
     [:at_least_met, at_least, "2.1.340", "toy:at_least_met is 2.1.340; the claim says >=2.1.339"],
     [:exact_met, -> { Nmax.exact("sha256:a", "sha256:b") }, "sha256:b",
      "toy:exact_met is \"sha256:b\"; the claim says exact(\"sha256:a\", \"sha256:b\")"],
     [:any_met, :any, "whatever",
      "toy:any_met is \"whatever\"; the claim says any"]].each do |id, version, answer, note|
      it "is green with the version found in its note: #{id}" do
        c, log = probed_claim(id, version.is_a?(Proc) ? version.call : version, ->(_v) { answer })
        r = real(c)
        expect([r.green?, r.version_note]).to eq([true, "nmax: #{id}: version: #{note}"])
        expect(log[:probed].length).to eq(1)
      end
    end

    it "is red with the annotated header when the answer is outside a range or every exact value" do
      pinned = real(probed_claim(:pin_outside, pin, ->(_v) { "2.1.340" }).first)
      expect(pinned.green?).to be(false)
      expect(red_text(pinned.message, :pin_outside))
        .to eq("#{header('=2.1.339 (toy:pin_outside is 2.1.340)')}\n#{outside('pin_outside', '2.1.340', '=2.1.339')}")
      expect(pinned.version_note).to eq("nmax: pin_outside: version: toy:pin_outside is 2.1.340, the claim says " \
                                        "=2.1.339: " \
                                        "read the changelog, then update the claim's version")
      low = real(probed_claim(:at_least_outside, at_least, ->(_v) { "2.1.338" }).first)
      expect(red_text(low.message, :at_least_outside))
        .to eq("#{header('>=2.1.339 (toy:at_least_outside is 2.1.338)')}\n" \
               "#{outside('at_least_outside', '2.1.338', '>=2.1.339')}")
      shas = real(probed_claim(:exact_outside, Nmax.exact("sha256:a", "sha256:b"), ->(_v) { "sha256:b\n" }).first)
      expect(red_text(shas.message, :exact_outside)).to eq(
        "#{header('exact("sha256:a", "sha256:b") (toy:exact_outside is "sha256:b\\n")')}\n" \
        "#{outside('exact_outside', '"sha256:b\\n"', 'exact("sha256:a", "sha256:b")')}"
      )
    end

    it "is red when the probe raises, answers something that isn't a String, or answers no version" do
      raised = real(probed_claim(:probe_raises, pin, ->(_v) { raise Errno::ENOENT, "claude" }).first)
      expect(red_text(raised.message, :probe_raises)).to eq(
        "#{header('=2.1.339 (its version probe failed)')}\nthe version check failed:\n  toy:probe_raises's version " \
        "probe failed (Errno::ENOENT: No such file or directory - claude) at #{here}:L"
      )
      float = real(probed_claim(:probe_float, pin, ->(_v) { 2.1 }).first)
      expect(red_text(float.message, :probe_float)).to eq(
        "#{header('=2.1.339 (its version probe failed)')}\nthe version check failed:\n  toy:probe_float's version " \
        "probe failed (answered the Float 2.1, not a string)"
      )
      nothing = real(probed_claim(:probe_nil, :any, ->(_v) {}).first)
      expect(red_text(nothing.message, :probe_nil)).to eq(
        "#{header('any (its version probe failed)')}\nthe version check failed:\n  toy:probe_nil's version probe " \
        "failed (answered nil, not a string)"
      )
      wordy = real(probed_claim(:not_a_version, pin, ->(_v) { "2.1.340 (Claude Code)" }).first)
      expect(red_text(wordy.message, :not_a_version)).to eq(
        "#{header('=2.1.339 (its version probe answered "2.1.340 (Claude Code)")')}\nthe version check failed:\n  " \
        "toy:not_a_version's version probe answered \"2.1.340 (Claude Code)\", which isn't a version: " \
        "`2.1.340 (Claude Code)`: " \
        "a space where none is allowed (only after `,` and between an operator and its version)"
      )
    end

    it "names an answer that isn't valid UTF-8 as such" do
      bad = real_or_raised(probed_claim(:probe_bytes, pin, lambda { |_v|
        String.new("2.1.\xFF", encoding: Encoding::UTF_8)
      }).first)
      expect([bad.class, bad.message]).to match([Nmax::Error, end_with("not a String that isn't valid UTF-8")])
    end

    it "states the version found when red on its evidence, and puts the version first when both are red" do
      evidence = lambda do |id|
        "the claim's evidence doesn't hold:\n  perturbation same_#{id} in the claim's process: needs an assertion " \
          "failure, got a pass"
      end
      red = real(probed_claim(:evidence_red, at_least, ->(_v) { "2.1.340" }, same: true).first)
      expect(red_text(red.message, :evidence_red))
        .to eq("#{header('>=2.1.339 (toy:evidence_red is 2.1.340)')}\n#{evidence[:evidence_red]}")
      both = real(probed_claim(:both_red, pin, ->(_v) { "2.1.340" }, same: true).first)
      expect(red_text(both.message, :both_red)).to eq("#{header('=2.1.339 (toy:both_red is 2.1.340)')}\n" \
                                                      "#{outside('both_red', '2.1.340', '=2.1.339')}\n" \
                                                      "#{evidence[:both_red]}")
    end
  end

  describe "when the probe runs" do
    it "runs once on the real value, never on a perturbation's value nor in the fast tier" do
      c, log = probed_claim(:counted, at_least, ->(_v) { "2.1.340" })
      expect(Nmax.run_claim(c, :fast, context: self).green?).to be(true)
      expect(log[:probed]).to eq([])
      expect(real(c).green?).to be(true)
      expect([log[:real].length, log[:perturbed].length]).to eq([1, 1])
      expect(log[:probed]).to eq(log[:real])
    end

    it "isn't called when real raises, and only the header says so" do
      c, log = probed_claim(:not_run, pin, ->(_v) { "2.1.339" }, real_fails: true)
      r = real(c)
      twin = real(probed_claim(:not_run_twin, pin, nil, real_fails: true).first)
      expect([log[:probed], r.version_note]).to eq([[], nil])
      expect(r.message).to start_with("#{header('=2.1.339 (not probed: real() failed)')}\nthe claim's evidence " \
                                      "doesn't hold:\n")
      expect(r.message.sub(" (not probed: real() failed)", "")).to eq(twin.message.gsub("not_run_twin", "not_run"))
    end

    it "still runs every planned run after a red check" do
      s, _log, svc = toy(:full, ->(_v) { "2.1.340" })
      ok = Nmax.stand_in(s, :ok) { svc[200] }
      broken = Nmax.stand_in(s, :broken) { svc[500] }
      common = { statement: statement, scope: "a toy service in this process" }
      control = Nmax.claim(s, :full_control, **common, version: :any, control: :none, faithful: [ok],
                                                       fails_if: [broken]) do |v, t|
        t.asserting { expect(v.status).to eq(200) }
      end
      full = Nmax.claim(s, :full, **common, version: pin, control: control, faithful: [],
                                            fails_if: [Nmax.perturbation(s, :server_error) do |_r|
                                              svc[500]
                                            end, broken]) do |v, t|
        t.asserting { expect(v.status).to eq(200) }
      end
      r = real(full)
      expect(r.green?).to be(false)
      expect(r.runs.map { |x| x[:run][:kind] }).to eq(%i[control real perturbation in_process])
      expect(r.runs.map { |x| x[:result][:kind] }).to eq(%i[rows rows rows rows])
      lines = r.block.to_s.lines(chomp: true).grep(/\A {2}\S/).map { |l| l.split(" at ").first }
      expect(lines).to eq(["  control full_control: a pass", "  the real system: a pass",
                           "  perturbation server_error in the claim's process: an assertion failure",
                           "  wrong-world stand-in broken in the claim's process: an assertion failure"])
    end

    it "is caught when it raises: red, and the real value closed once" do
      c, log = probed_claim(:raises_closed, pin, ->(_v) { raise "no such file" })
      r = nil
      caught = NativeSupport.raised { r = real(c) }
      expect([caught, r&.green?]).to eq([nil, false])
      expect(log[:real].length).to eq(1)
      expect(log[:closed].count(log[:real].first)).to eq(1)
    end
  end

  describe "without a probe" do
    it "notes a declared version isn't checked, says nothing for any, and keeps the texts as before" do
      pinned = real(probed_claim(:no_probe, pin, nil).first)
      expect([pinned.green?, pinned.version_note])
        .to eq([true,
                "nmax: no_probe: version not checked: toy:no_probe has no version probe; the claim says =2.1.339"])
      any = real(probed_claim(:no_probe_any, :any, nil).first)
      expect([any.green?, any.version_note]).to eq([true, nil])
      red = real(probed_claim(:no_probe_red, pin, nil, same: true).first)
      expect(red_text(red.message, :no_probe_red)).to eq(
        "#{header('=2.1.339')}\nthe claim's evidence doesn't hold:\n  perturbation same_no_probe_red in the " \
        "claim's process: needs an assertion failure, got a pass"
      )
      fast = Nmax.run_claim(probed_claim(:no_probe_fast, pin, nil).first, :fast, context: self)
      expect(fast.version_note).to be_nil
    end
  end
end
