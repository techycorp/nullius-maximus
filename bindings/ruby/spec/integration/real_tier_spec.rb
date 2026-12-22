# frozen_string_literal: true

require_relative "../support/native"

# A toy service's answer.
RealTierSvc = Struct.new(:status, :reply, :name)

# A toy service whose close logs `close <name>` into `log`, and raises when `boom` (an Exception class to raise
# instead of RuntimeError, or true).
class RealTierClosing
  attr_reader :status, :reply, :name

  def initialize(status, reply, name, log, boom: nil)
    @status = status
    @reply = reply
    @name = name
    @log = log
    @boom = boom
  end

  def close
    @log << "close #{name}"
    raise(@boom == true ? RuntimeError : @boom, "boom on close of #{name}") if @boom
  end
end

# The real tier in process (`Nmax.run_claim(c, :real)`, the counterpart of
# TS's real-tier.test.ts and Python's test_real_tier.py): one real value;
# the control, the real run, each perturbation (its factory on the real
# value, the body, its own close), the in-process stand-ins; `real`
# failing; the real value's close spoiling only the runs that used it; a
# perturbation's value its own unless nothing can mutate it (Decision 37,
# PY6's review fix); what ends the session closing the real value first and
# winning over its close's error. Reds: the archive's ruby-wrapper plan,
# "As built: RB5".
RSpec.describe "Nmax.run_claim's real tier" do
  before(:context) { NativeSupport.load! }

  here = "spec/integration/real_tier_spec.rb"
  define_method(:here) { here }
  common = { scope: "a toy service in this process", version: :any }.freeze
  clauses = { A: "the status is 200", B: "the reply is hi" }.freeze
  define_method(:common) { common }
  define_method(:clauses) { clauses }

  def svc(status, reply, name = "svc") = RealTierSvc.new(status, reply, name)

  # A subject about `about` whose real value `real` makes. Each declaration
  # in these helpers is made from one line, so each takes its own ID
  # ("Registration": one ID from one line declares one thing).
  def subject_of(about, real)
    Nmax.subject(about: about, real: real, unreachable: -> { svc(503, "") })
  end

  def plain = subject_of("toy:svc", -> { svc(200, "hi", "real") })

  # A claim of two clauses over `s`: A's wrong worlds as given, B's a stand-in replying "no".
  def two_clauses(id, a_worlds, subj = plain)
    ok = Nmax.stand_in(subj, :"ok_#{id}") { svc(200, "hi") }
    reply_no = Nmax.stand_in(subj, :"reply_no_#{id}") { svc(200, "no") }
    Nmax.claim(subj, id, **common, clauses: clauses, control: :none, faithful: [ok],
                                   fails_if: { A: a_worlds, B: [reply_no] }) do |v, t|
      t.clause(:A) { expect(v.status).to eq(200) }
      t.clause(:B) { expect(v.reply).to eq("hi") }
    end
  end

  # A claim with a statement over `s` ("the status is 200").
  def status_claim(subj, id, fails_if:, control: :none, faithful: [], &body)
    body ||= proc { |v, t| t.asserting { expect(v.status).to eq(200) } }
    Nmax.claim(subj, id, **common, statement: "the status is 200", control: control, faithful: faithful,
                                   fails_if: fails_if, &body)
  end

  def real(claim, **options) = Nmax.run_claim(claim, :real, context: self, **options)

  # The reasons of a red claim's message: the lines after "the claim's
  # evidence doesn't hold:", up to the block, each reason's first line (a
  # cause of several lines follows it, indented further).
  def reasons(message)
    lines = message.to_s.lines(chomp: true)
    at = lines.index("the claim's evidence doesn't hold:")
    return [] unless at

    lines.drop(at + 1).take_while { |l| l.empty? || l.start_with?(" ") }.grep(/\A {2}\S/)
  end

  describe "perturbations" do
    it "is real-green with a perturbation breaking only its clause, and fast-green without it" do
      c = two_clauses(:isolated, [Nmax.perturbation(plain, :server_error) { |r| svc(500, r.reply) }])
      expect(Nmax.run_claim(c, :fast, context: self).green?).to be(true)
      r = real(c)
      expect([r.message, r.green?]).to eq([nil, true])
      expect(r.runs.map { |x| x[:run] }).to eq([{ kind: :real }, { kind: :perturbation, perturbation: "server_error" }])
    end

    it "is red with a perturbation that changes nothing, naming it, and closes the real value once" do
      log = []
      s = subject_of("toy:no_op", -> { RealTierClosing.new(200, "hi", "real", log) })
      c = two_clauses(:no_op, [Nmax.perturbation(s, :same) { |r| svc(r.status, r.reply, "same") }], s)
      r = real(c)
      expect(r.green?).to be(false)
      expect(reasons(r.message)).to eq(["  perturbation same in the claim's process, clause A: needs an assertion " \
                                        "failure, got a pass"])
      expect(log).to eq(["close real"])
    end

    it "refuses a perturbation that returns the real value itself, its mutation still reaching the next perturbation" do
      log = []
      session = Struct.new(:token, :log) do
        def close = log << "close #{token}"
      end
      s = Nmax.subject(about: "toy:session", real: -> { session.new("valid", log) },
                       unreachable: -> { session.new("", log) })
      expired = Nmax.perturbation(s, :expired) do |r|
        r.token = "expired"
        r
      end
      copied = Nmax.perturbation(s, :noop_copy) { |r| session.new(r.token, []) }
      c = Nmax.claim(s, :token, **common, statement: "the token is valid", control: :none,
                                          faithful: [Nmax.stand_in(s, :ok) { session.new("valid", []) }],
                                          fails_if: [expired, copied]) do |v, t|
        t.asserting { expect(v.token).to eq("valid") }
      end
      r = real(c)
      expect(r.green?).to be(false)
      # The refusal comes after the factory has mutated the real value, so
      # noop_copy copies the expired token and fails, as a wrong world should:
      # `expired` is the only reason.
      expect(reasons(r.message)).to eq(["  perturbation expired in the claim's process: needs an assertion failure, " \
                                        "didn't run (factory failed: perturbation expired returned the real value " \
                                        "itself; a perturbation must return a new value)"])
      # The refused value is the real value: closed once, as the real value, never as the perturbation's.
      expect(log).to eq(["close expired"])
    end

    # Nothing can mutate these, and Ruby gives the same object back for
    # them (a frozen literal, an immediate), so a perturbation that changes
    # the environment and passes on the value it was given must run.
    [["a frozen String", "https://geo.test/v1"], ["nil", nil], ["true", true], ["false", false],
     ["an Integer", 42], ["a Float", 2.5], ["a Symbol", :geo]].each do |what, value|
      it "lets a perturbation pass on #{what} it was given unchanged, when nothing can mutate it" do
        down = [false]
        id = :"passes_on_#{what.split.last.downcase}"
        s = Nmax.subject(about: "toy:#{id}", real: -> { value }, unreachable: -> { value })
        moved = Nmax.perturbation(s, :"down_#{id}") do |given|
          down[0] = true
          given
        end
        c = Nmax.claim(s, id, **common, statement: "the service is up", control: :none, faithful: [],
                                        fails_if: [moved]) do |v, t|
          t.asserting { expect([v, down[0]]).to eq([value, false]) }
        end
        r = real(c)
        expect(r.message).to be_nil
        expect(r.green?).to be(true)
      end
    end

    # The control: what can be mutated is still refused when passed on unchanged.
    [["an unfrozen String", -> { String.new("https://geo.test/v1") }], ["an Array", -> { [1] }],
     ["a frozen String subclass's instance", -> { Class.new(String).new("https://geo.test/v1").freeze }],
     ["a Struct", -> { RealTierSvc.new(200, "hi", "real") }],
     # A frozen String can still hold mutable state (the review's S2).
     ["a frozen String holding an instance variable",
      -> { String.new("https://geo.test/v1").tap { |s| s.instance_variable_set(:@state, []) }.freeze }],
     ["a frozen String with a singleton method",
      -> { String.new("https://geo.test/v1").tap { |s| s.define_singleton_method(:hits) { 1 } }.freeze }],
     # Identity is read without the value's own equal? (the review's N1).
     ["a value whose class overrides equal?", -> { Class.new { def equal?(_other) = false }.new }]]
      .each_with_index do |(what, made), i|
      it "still refuses #{what} passed on unchanged" do
        s = Nmax.subject(about: "toy:refused_#{i}", real: made, unreachable: made)
        same = Nmax.perturbation(s, :"same_#{i}") { |given| given }
        c = Nmax.claim(s, :"refused_#{i}", **common, statement: "s", control: :none, faithful: [],
                                                     fails_if: [same]) do |_v, t|
          t.asserting { expect(1).to eq(1) }
        end
        expect(reasons(real(c).message)).to eq(
          ["  perturbation same_#{i} in the claim's process: needs an assertion failure, didn't run (factory " \
           "failed: perturbation same_#{i} returned the real value itself; a perturbation must return a new value)"]
        )
      end
    end

    it "is red with a perturbation breaking both clauses, naming the other clause" do
      r = real(two_clauses(:careless, [Nmax.perturbation(plain, :all_down) { |_r| svc(500, "no") }]))
      expect(r.green?).to be(false)
      got = reasons(r.message)
      expect(got.length).to eq(1)
      expect(got.first).to match(/\A {2}perturbation all_down in the claim's process \(for clause A\), clause B: (?#
        )needs a pass, got an assertion failure at #{Regexp.escape(here)}:\d+:\z/o)
      expect(r.message).to include("#{got.first}\n    RSpec::Expectations::ExpectationNotMetError: expected: \"hi\"")
    end

    it "leaves no row when a perturbation's factory raises, red with its cause, placed where it raised" do
      raising = Nmax.perturbation(plain, :refused) { |_r| raise "no second instance" }
      r = real(two_clauses(:factory_raises, [raising]))
      expect(r.green?).to be(false)
      expect(reasons(r.message)).to match(
        [/\A {2}perturbation refused in the claim's process: needs an assertion failure, didn't run \((?#
        )factory failed: RuntimeError: no second instance\) at #{Regexp.escape(here)}:\d+\z/o]
      )
    end

    it "leaves no row when a perturbed value's close raises, its cause after the run's" do
      log = []
      armed = Nmax.perturbation(plain, :armed) { |_r| RealTierClosing.new(500, "hi", "armed", log, boom: true) }
      r = real(status_claim(plain, :perturbed_close, faithful: [Nmax.stand_in(plain, :ok) { svc(200, "hi") }],
                                                     fails_if: [armed]))
      expect(r.green?).to be(false)
      got = reasons(r.message)
      expect(got.length).to eq(1)
      expect(got.first).to match(/\A {2}perturbation armed in the claim's process: needs an assertion failure, (?#
        )didn't run at #{Regexp.escape(here)}:\d+:\z/o)
      expect(r.message).to include("#{got.first}\n    RSpec::Expectations::ExpectationNotMetError: expected: 200")
        .and include("(compared using ==); then close raised: RuntimeError: boom on close of armed\n")
      expect(log).to eq(["close armed"])
    end

    it "spoils only the control's and the real run's rows when the real value's close raises" do
      log = []
      s = subject_of("toy:real_close", -> { RealTierClosing.new(200, "hi", "real", log, boom: true) })
      ok = Nmax.stand_in(s, :ok) { svc(200, "hi") }
      control = status_claim(s, :status_known, faithful: [ok], fails_if: [Nmax.stand_in(s, :down) { svc(500, "hi") }])
      c = status_claim(s, :real_close, control: control, faithful: [ok],
                                       fails_if: [Nmax.perturbation(s, :server_error) { |r| svc(500, r.reply) }])
      r = real(c)
      expect(r.green?).to be(false)
      got = reasons(r.message)
      expect(got.length).to eq(2)
      expect(got).to match([/\A {2}control status_known: needs a pass, didn't run \(close raised: RuntimeError: (?#
        )boom on close of real\) at #{Regexp.escape(here)}:\d+\z/o,
                            /\A {2}the real system: needs a pass, didn't run \(close raised: RuntimeError: (?#
        )boom on close of real\) at #{Regexp.escape(here)}:\d+\z/o])
      expect(r.block).to include("  perturbation server_error in the claim's process: an assertion failure")
      expect(log).to eq(["close real"])
    end

    it "never makes a perturbation's value in the fast tier, and makes it once in the real tier" do
      made = [0]
      counted = Nmax.perturbation(plain, :counted) do |r|
        made[0] += 1
        svc(500, r.reply)
      end
      c = two_clauses(:count, [counted])
      expect(Nmax.run_claim(c, :fast, context: self).green?).to be(true)
      expect(made).to eq([0])
      expect(real(c).green?).to be(true)
      expect(made).to eq([1])
    end
  end

  describe "the real value" do
    it "gives the real run real's cause when it raises, and skips every perturbation and in-process run" do
      made = [0]
      s = subject_of("toy:no_real", -> { raise "offline" })
      p = Nmax.perturbation(s, :server_error) { |r| (made[0] += 1) && svc(500, r.reply) }
      down = Nmax.stand_in(s, :down) { (made[0] += 1) && svc(500, "hi") }
      announced = []
      r = real(status_claim(s, :no_real, fails_if: [p, down]), announce: announced.method(:<<))
      expect(r.green?).to be(false)
      got = reasons(r.message)
      expect(got.length).to eq(3)
      expect(got[0]).to match(/\A {2}the real system: needs a pass, didn't run \(real\(\) failed: RuntimeError: (?#
        )offline\) at #{Regexp.escape(here)}:\d+\z/o)
      expect(got.drop(1)).to eq(
        ["  perturbation server_error in the claim's process: needs an assertion failure, didn't run (skipped: " \
         "real() made no value)",
         "  wrong-world stand-in down in the claim's process: needs an assertion failure, didn't run (skipped: " \
         "real() made no value)"]
      )
      expect([made, announced]).to eq([[0], []])
    end

    it "probes, then runs the control, the real run, each perturbation and each in-process run on one real value, " \
       "each own value closed before the next" do
      log = []
      s = Nmax.subject(about: "toy:svc", real: lambda {
        log << "make real"
        RealTierClosing.new(200, "hi", "real", log)
      }, unreachable: -> { svc(503, "") }, version_probe: lambda { |v|
        log << "probe #{v.name}"
        "1.0"
      })
      made = lambda do |name, status|
        lambda do |r = nil|
          log << (r ? "make #{name} from #{r.name}" : "make #{name}")
          RealTierClosing.new(status, "hi", name, log)
        end
      end
      control = status_claim(s, :ordered_control, faithful: [Nmax.stand_in(s, :kok) { svc(200, "hi") }],
                                                  fails_if: [Nmax.stand_in(s, :kdown) { svc(500, "hi") }]) do |v, t|
        log << "control on #{v.name}"
        t.asserting { expect(v.status).to eq(200) }
      end
      first = Nmax.perturbation(s, :first, &made["first", 500])
      second = Nmax.perturbation(s, :second, &made["second", 501])
      wrong = Nmax.stand_in(s, :wrong, &made["wrong", 502])
      c = status_claim(s, :ordered, control: control, fails_if: [first, wrong, second, first]) do |v, t|
        log << "claim on #{v.name}"
        t.asserting { expect(v.status).to eq(200) }
      end
      r = real(c)
      expect([r.message, r.green?]).to eq([nil, true])
      expect(log).to eq(["make real", "probe real", "control on real", "claim on real", "make first from real",
                         "claim on first", "close first", "make second from real", "claim on second",
                         "close second", "make wrong", "claim on wrong", "close wrong", "close real"])
    end

    it "skips the real run when the control fails, and still runs the perturbations and in-process runs" do
      log = []
      s = subject_of("toy:controlled", -> { svc(500, "hi", "real") })
      control = status_claim(s, :k, faithful: [Nmax.stand_in(s, :kok) { svc(200, "hi") }],
                                    fails_if: [Nmax.stand_in(s, :kdown) { svc(500, "hi") }])
      c = Nmax.claim(s, :controlled, **common, statement: "the reply is hi", control: control, faithful: [],
                                               fails_if: [Nmax.perturbation(s, :reply_no) do |r|
                                                 svc(r.status, "no", "reply_no")
                                               end,
                                                          Nmax.stand_in(s, :silent) do
                                                            svc(200, "", "silent")
                                                          end]) do |v, t|
        log << "claim on #{v.name}"
        t.asserting { expect(v.reply).to eq("hi") }
      end
      r = real(c)
      expect(r.green?).to be(false)
      got = reasons(r.message)
      expect(got.length).to eq(2)
      expect(got[0])
        .to match(/\A {2}control k: needs a pass, got an assertion failure at #{Regexp.escape(here)}:\d+:\z/o)
      expect(r.message).to include("#{got[0]}\n    RSpec::Expectations::ExpectationNotMetError: expected: 200")
      expect(got[1]).to eq("  the real system: needs a pass, didn't run (skipped: the control failed)")
      expect(log).to eq(["claim on reply_no", "claim on silent"])
    end
  end

  # PY6's teardown rule: what ends the session closes the real value first,
  # and wins over an error its close raises.
  describe "what ends the session" do
    it "lets an Interrupt from the real run's body through after closing the real value, over its close's error" do
      log = []
      s = subject_of("toy:body_interrupt", -> { RealTierClosing.new(200, "hi", "real", log, boom: true) })
      c = status_claim(s, :body_interrupt, fails_if: [Nmax.stand_in(s, :down) { svc(500, "hi") }]) do
        raise Interrupt
      end
      caught = NativeSupport.raised { real(c) }
      expect([caught.class, log]).to eq([Interrupt, ["close real"]])
    end

    it "lets a SystemExit from the version probe through after closing the real value, over its close's error" do
      log = []
      s = Nmax.subject(about: "toy:svc", real: -> { RealTierClosing.new(200, "hi", "real", log, boom: true) },
                       unreachable: -> { svc(503, "") }, version_probe: ->(_v) { exit(3) })
      c = status_claim(s, :probe_exit, fails_if: [Nmax.stand_in(s, :down) { svc(500, "hi") }])
      caught = NativeSupport.raised { real(c) }
      expect([caught.class, caught.respond_to?(:status) && caught.status, log]).to eq([SystemExit, 3, ["close real"]])
    end

    it "lets an Interrupt from a perturbation's body through over its value's close raising, then closes the " \
       "real value" do
      log = []
      s = subject_of("toy:perturbed_interrupt", -> { RealTierClosing.new(200, "hi", "real", log, boom: Exception) })
      p = Nmax.perturbation(s, :stuck) { |_r| RealTierClosing.new(500, "hi", "stuck", log, boom: Exception) }
      c = status_claim(s, :perturbed_interrupt, fails_if: [p]) do |v, t|
        raise Interrupt if v.name == "stuck"

        t.asserting { expect(v.status).to eq(200) }
      end
      caught = NativeSupport.raised { real(c) }
      expect([caught.class, log]).to eq([Interrupt, ["close stuck", "close real"]])
    end
  end
end
