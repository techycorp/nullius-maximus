# frozen_string_literal: true

# The texts made in Ruby (the archive's ruby-wrapper plan, writer's
# call 3 and RB7): one red claim per text that reaches a claim's report,
# run alone by scripts/red-check.rb like red_spec.rb's. Places are this
# file's own lines: moving a body moves its expected place.
#
# A raised exception's cause, `<Class>: <message>`: the class alone for an
# empty message, "<Class> (its message can't be shown)" when `message`
# raises; its place (`<file>:<line>`) and backtrace frames (`at <label>
# (<file>:<line>)`).
# expect: raised_error nmax_fast | faithful stand-in answers: needs a pass, got an error (raised: TypeError: not a number: x) at red/ruby_texts_spec.rb:70
# expect: raised_error nmax_fast |   faithful stand-in answers: an error at red/ruby_texts_spec.rb:70
# expect: raised_error nmax_fast |       at probe (red/ruby_texts_spec.rb:70)
# expect: raised_no_message nmax_fast | faithful stand-in answers: needs a pass, got an error (raised: RangeError) at red/ruby_texts_spec.rb:
# never: raised_no_message nmax_fast | raised: RangeError:
# expect: raised_unshowable nmax_fast | faithful stand-in answers: needs a pass, got an error (raised: RubyTexts::Unshowable (its message can't be shown)) at red/ruby_texts_spec.rb:
#
# An exception outside StandardError, ScriptError and SystemStackError
# isn't an error of the run: it propagates, and the example fails with it,
# not with a report.
# expect: propagated nmax_fast | halted in the body
# never: propagated nmax_fast | the claim's evidence doesn't hold
# never: propagated nmax_fast | raised: RubyTexts::Halt
# never: propagated nmax_fast | nmax: propagated: runs
#
# A clause key nmax shows by `inspect`, when its `inspect` raises: named by
# its class, the run refused as for any undeclared clause.
# expect: clause_uninspectable nmax_fast | claim clause_uninspectable declares no clause a RubyTexts::Uninspectable
# never: clause_uninspectable nmax_fast | no inspect here
#
# What inside `t.clause` or `t.asserting` isn't an assertion failure.
# expect: clause_not_assertion nmax_fast | clause KNOWN: the assertion raised TypeError: probe crashed, not an assertion failure
# expect: asserting_not_assertion nmax_fast | t.asserting: the assertion raised ArgumentError: garbled output, not an assertion failure
#
# A site note (`<file>:<line>`) and a clause's failed place (`<file>:<line>`).
# expect: sites nmax_fast | nmax: sites: clause KNOWN: the assertion at red/ruby_texts_spec.rb:102 failed in no wrong world of this tier
# expect: sites nmax_fast |     clause KNOWN: failed at red/ruby_texts_spec.rb:101
#
# A perturbation returning the real value itself (RB5's refusal), as
# `factory failed` in the real tier.
# expect: returns_real nmax_real | perturbation returns_real in the claim's process: needs an assertion failure, didn't run (factory failed: perturbation returns_real returned the real value itself; a perturbation must return a new value)

module RubyTexts
  SCOPE = "a toy subject in this test process: no real subject"
  GEO = Toy::GEO

  ANSWERS = Nmax.stand_in(GEO, :answers) { Toy.geo(:faithful) }
  ALWAYS_OK = Nmax.stand_in(GEO, :always_ok) { Toy.geo(:always_ok) }
  ALWAYS_ZERO = Nmax.stand_in(GEO, :always_zero) { Toy.geo(:always_zero) }
  STATEMENT = { statement: "an impossible address returns ZERO_RESULTS", scope: SCOPE, version: :any,
                control: :none, faithful: [ANSWERS], fails_if: [ALWAYS_OK] }.freeze
  CLAUSES = { clauses: { ZERO: "an impossible address returns ZERO_RESULTS", KNOWN: "a known address returns OK" },
              scope: SCOPE, version: :any, control: :none, faithful: [ANSWERS],
              fails_if: { ZERO: [ALWAYS_OK], KNOWN: [ALWAYS_ZERO] } }.freeze

  # An exception outside StandardError, ScriptError and SystemStackError: no run records it.
  class Halt < Exception; end # rubocop:disable Lint/InheritException

  # An exception whose message raises.
  class Unshowable < StandardError
    def message = raise("no message here")
  end

  # An object whose inspect raises.
  class Uninspectable
    def inspect = raise("no inspect here")
  end

  def self.probe = raise(TypeError, "not a number: x")

  Nmax.claim(GEO, :raised_error, **STATEMENT) { |_g, _t| RubyTexts.probe }

  Nmax.claim(GEO, :raised_no_message, **STATEMENT) { |_g, _t| raise RangeError, "" }

  Nmax.claim(GEO, :raised_unshowable, **STATEMENT) { |_g, _t| raise Unshowable }

  Nmax.claim(GEO, :propagated, **STATEMENT) { |_g, _t| raise Halt, "halted in the body" }

  Nmax.claim(GEO, :clause_uninspectable, **CLAUSES) do |g, t|
    t.clause(:ZERO) { expect(g.geocode("nowhere")).to eq("ZERO_RESULTS") }
    t.clause(Uninspectable.new) { expect(g.geocode("1600 Amphitheatre Parkway")).to eq("OK") }
  end

  Nmax.claim(GEO, :clause_not_assertion, **CLAUSES) do |g, t|
    t.clause(:ZERO) { expect(g.geocode("nowhere")).to eq("ZERO_RESULTS") }
    t.clause(:KNOWN) { raise TypeError, "probe crashed" }
  end

  Nmax.claim(GEO, :asserting_not_assertion, **STATEMENT) do |_g, t|
    t.asserting { raise ArgumentError, "garbled output" }
  end

  # KNOWN's second site fails in no wrong world (the site note); ZERO's
  # wrong world answers like the real one, so the claim is red.
  Nmax.claim(GEO, :sites, **CLAUSES, fails_if: { ZERO: [Nmax.stand_in(GEO, :answers_too) { Toy.geo(:faithful) }],
                                                 KNOWN: [ALWAYS_ZERO] }) do |g, t|
    nowhere = g.geocode("nowhere")
    known = g.geocode("1600 Amphitheatre Parkway")
    t.clause(:ZERO) { expect(nowhere).to eq("ZERO_RESULTS") }
    t.clause(:KNOWN) { expect(known).to eq("OK") }
    t.clause(:KNOWN) { expect(known).to be_a(String) }
  end

  Nmax.claim(GEO, :returns_real, **STATEMENT,
                                 fails_if: [ALWAYS_OK, Nmax.perturbation(GEO, :returns_real) { |real| real }]) do |g, t|
    status = g.geocode("nowhere")
    t.asserting { expect(status).to eq("ZERO_RESULTS") }
  end
end
