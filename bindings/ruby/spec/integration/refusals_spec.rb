# frozen_string_literal: true

require_relative "../support/native"

# The load-time refusals through plain Ruby (the plan's RB3): Ruby checks no
# types, so any value reaches every rule, and each declaration is refused
# where it is evaluated, with the core's message worded for Ruby
# (Vocabulary::RUBY) or, for the Ruby-only rules, nmax's own. Refused
# declarations are refused before registration's rules, so they can run
# inside examples; nmax/rspec isn't loaded here, so nothing defines a group.
# The rules that need RSpec (NMAX_REAL, while running, after loading,
# rspec-core's version) run in child rspec processes:
# spec/integration/registration_refusals_spec.rb.

# A value whose `==` says yes to anything: nmax compares `:any` and `:none` by identity, calling no method of it.
class NmaxSaysEqual
  def ==(_other)
    true
  end
end

# A callable service object, configured by `answer`.
class NmaxService
  def initialize(answer)
    @answer = answer
  end

  def call
    @answer
  end
end

# A callable service object that holds itself.
class NmaxLooped
  def initialize
    @me = self
  end

  def call
    @me
  end
end

RSpec.describe "load-time refusals" do
  scope_hint = "`scope: \"…\"`: where the test's setup differs from real use, or that it doesn't"
  version_hint = "`version: \">=1.2, <2\"`, `:any` for a subject with no version, or `Nmax.exact(\"…\")` " \
                 "for an opaque one"
  version_shape = "Nmax.claim: `version` is a range (`\">=1.2, <2\"`), `:any`, or `Nmax.exact(\"…\", …)`, not "
  claim_keys = "statement, clauses, scope, version, depends_on, needs, control, faithful or fails_if"
  source_keys = "about, statement, scope, version, depends_on or sources"
  blob = "https://github.com/tokio-rs/tokio/blob/#{'a' * 40}/README.md"

  # The accepted declarations the cases name, made once when the group
  # starts: the :pure runs under other Rubies load this file without the
  # extension.
  before(:context) do
    NativeSupport.load!
    @geo = Nmax.subject(about: "toy:geocoder", real: -> { "OK" }, unreachable: -> { "down" })
    @faithful_geo = Nmax.stand_in(@geo, :faithful_geo) { "OK" }
    @always_zero = Nmax.stand_in(@geo, :always_zero) { "ZERO_RESULTS" }
    @always_ok = Nmax.stand_in(@geo, :always_ok) { "OK" }
    @answers_ok = Nmax.perturbation(@geo, :answers_ok) { |real| real }
    @own_geo = Nmax.own_stand_in(:own_geo) { "OK" }
    @stateless = Nmax.assumption(:stateless, about: "toy:geocoder", statement: "answers don't change",
                                             context: "a toy")
    @known = Nmax.claim(@geo, :known_address, **statement_options) { |_g, _t| nil }
    @oneshot = Nmax.source(:oneshot, **source_options)
  end

  def statement_options
    { statement: "a known address returns OK", scope: "a toy subject in this spec process", version: :any,
      control: :none, faithful: [@faithful_geo], fails_if: [@always_zero] }
  end

  def clauses_options
    { clauses: { A: "a known address returns OK", B: "an impossible one returns ZERO_RESULTS" },
      scope: "a toy subject in this spec process", version: :any, control: :none,
      fails_if: { A: [@always_zero], B: [@always_ok] } }
  end

  def source_options
    { about: "tokio", statement: "tokio's runtime is multi-threaded by default", scope: "the README at that commit",
      version: Nmax.exact("a" * 40), sources: [{ url: blob, quote: "multi-threaded" }] }
  end

  define_method(:blob) { blob }

  def statement_claim(**over)
    Nmax.claim(@geo, :refused, **statement_options, **over) { |_g, _t| nil }
  end

  def clauses_claim(**over)
    Nmax.claim(@geo, :refused, **clauses_options, **over) { |_g, _t| nil }
  end

  def without(options, *keys)
    options.except(*keys)
  end

  def source_claim(**over)
    Nmax.source(:refused, **source_options, **over)
  end

  # What the block raised: any Exception, so a refusal of the wrong class,
  # or a crash after a check let a declaration through, fails on the
  # example's own class assertion.
  def raised(&)
    NativeSupport.raised(&)
  end

  def expect_refused(make, message)
    refused = raised { instance_exec(&make) }
    expect(refused.class).to equal(Nmax::DeclarationError)
    expect(refused.message).to eq(message)
  end

  it "accepts each declaration when every rule holds (control)" do
    made = [
      @known,
      Nmax.claim(@geo, :with_needs, **clauses_options, needs: { B: [:A] }) { |_g, _t| nil },
      Nmax.claim(@geo, :with_range, **statement_options, version: ">=1.2, <2", depends_on: [@stateless]) { nil },
      Nmax.claim(@geo, :with_exact, **statement_options, version: Nmax.exact("sha256:0a1b2c3d"),
                                                         fails_if: [@answers_ok]) { nil },
      Nmax.claim(@geo, :with_control, **statement_options, control: @known) { nil },
      Nmax.stand_in(@geo, :with_depends_on, depends_on: [@stateless]) { "OK" },
      Nmax.subject(about: "toy:probed", real: -> { "OK" }, unreachable: method(:raised),
                   version_probe: ->(_real) { "1.2.0" }),
      @own_geo,
      @oneshot
    ]
    expect(made.map { |m| m.class.name }).to eq(
      %w[Nmax::Claim Nmax::Claim Nmax::Claim Nmax::Claim Nmax::Claim Nmax::StandIn Nmax::Subject
         Nmax::OwnStandIn Nmax::SourceClaim]
    )
  end

  {
    "an empty statement" => [-> { statement_claim(statement: " ") }, "Nmax.claim: `statement` is empty"],
    "an empty scope" => [
      -> { statement_claim(scope: "") },
      "Nmax.claim: `scope` is empty: say where the test's setup differs from real use, or that it doesn't"
    ],
    "statement and clauses" => [
      -> { clauses_claim(statement: "s") },
      "Nmax.claim: `statement` and `clauses` are exclusive: one implicit clause, or named clauses"
    ],
    "neither statement nor clauses" => [
      -> { Nmax.claim(@geo, :refused, **without(statement_options, :statement)) { nil } },
      "Nmax.claim: `statement` is required (`statement: \"…\"`, or named clauses: `clauses: { K: \"…\", … }`)"
    ],
    "scope omitted" => [
      -> { Nmax.claim(@geo, :refused, **without(statement_options, :scope)) { nil } },
      "Nmax.claim: `scope` is required (#{scope_hint})"
    ],
    "version omitted" => [
      -> { Nmax.claim(@geo, :refused, **without(statement_options, :version)) { nil } },
      "Nmax.claim: `version` is required (#{version_hint})"
    ],
    "scope and version omitted" => [
      -> { Nmax.claim(@geo, :refused, **without(statement_options, :scope, :version)) { nil } },
      "Nmax.claim: `scope` and `version` are required: #{scope_hint}; #{version_hint}"
    ],
    "control omitted" => [
      -> { Nmax.claim(@geo, :refused, **without(statement_options, :control)) { nil } },
      "Nmax.claim: `control` is required (`control: :none` or a claim)"
    ],
    "fails_if omitted" => [
      -> { Nmax.claim(@geo, :refused, **without(statement_options, :fails_if)) { nil } },
      "Nmax.claim: `fails_if` is required (`fails_if: [wrong worlds]`, each a stand-in or a perturbation)"
    ],
    "no options at all" => [
      -> { Nmax.claim(@geo, :refused) { nil } },
      "Nmax.claim: `statement`, `scope`, `version`, `control` and `fails_if` are required: `statement: \"…\"`, " \
      "or named clauses: `clauses: { K: \"…\", … }`; #{scope_hint}; #{version_hint}; `control: :none` or a " \
      "claim; `fails_if: [wrong worlds]`, each a stand-in or a perturbation"
    ],
    "needs with statement" => [
      -> { statement_claim(needs: { A: [] }) },
      "Nmax.claim: `needs` names clauses: declare them with `clauses: { K: \"…\", … }`"
    ],
    "a keyed fails_if with statement" => [
      -> { statement_claim(fails_if: { A: [@always_zero] }) },
      "Nmax.claim: `fails_if` keyed by clause needs `clauses`; with `statement`, `fails_if: [wrong worlds]` " \
      "(stand-ins or perturbations)"
    ],
    "a flat fails_if with clauses" => [
      -> { clauses_claim(fails_if: [@always_zero]) },
      "Nmax.claim: with `clauses`, `fails_if` lists each clause's wrong worlds: `fails_if: { K: [wrong worlds], " \
      "… }` (stand-ins or perturbations)"
    ],
    "empty clauses" => [-> { clauses_claim(clauses: {}, fails_if: {}) }, "Nmax.claim: `clauses` is empty"],
    "a reserved clause name" => [
      -> { clauses_claim(clauses: { CLAIM: "c" }, fails_if: { CLAIM: [@always_zero] }) },
      "Nmax.claim: `CLAIM` is reserved; name the clause otherwise"
    ],
    "a lowercase clause name" => [
      -> { clauses_claim(clauses: { known: "k" }, fails_if: { known: [@always_zero] }) },
      "Nmax.claim: clause name `known` isn't an uppercase identifier (e.g. `RETURNS_OK`)"
    ],
    "an empty clause text" => [
      -> { clauses_claim(clauses: { A: "a", B: "" }) }, "Nmax.claim: clause `B`'s text is empty"
    ],
    "a fails_if key not declared" => [
      -> { clauses_claim(fails_if: { A: [@always_zero], B: [@always_ok], X: [@answers_ok] }) },
      "Nmax.claim: no clause `X` in `clauses`"
    ],
    "a wrong world under two clauses" => [
      -> { clauses_claim(fails_if: { A: [@always_zero], B: [@always_ok, @always_zero] }) },
      "Nmax.claim: `always_zero` is listed under clauses A and B: a wrong world serves one clause"
    ],
    "a needs key not declared" => [
      -> { clauses_claim(needs: { X: [:A] }) }, "Nmax.claim: no clause `X` in `clauses`"
    ],
    "a needed clause not declared" => [
      -> { clauses_claim(needs: { B: [:X] }) }, "Nmax.claim: no clause `X` in `clauses`"
    ],
    "a clause needing itself" => [
      -> { clauses_claim(needs: { A: [:A] }) }, "Nmax.claim: clause A needs itself: `needs` is acyclic"
    ],
    "a cycle" => [
      -> { clauses_claim(needs: { A: [:B], B: [:A] }) },
      "Nmax.claim: clause A needs B, which needs A (directly or through other clauses): `needs` is acyclic"
    ],
    "a clause with no wrong world" => [
      -> { clauses_claim(fails_if: { A: [@always_zero], B: [] }) },
      "Nmax.claim: clause `B` has no wrong world: list a stand-in or a perturbation under it in " \
      "`fails_if: { B: [wrong worlds], … }`"
    ],
    "a clause missing from a keyed fails_if" => [
      -> { clauses_claim(fails_if: { A: [@always_zero] }) },
      "Nmax.claim: clause `B` has no wrong world: list a stand-in or a perturbation under it in " \
      "`fails_if: { B: [wrong worlds], … }`"
    ],
    "a Float version" => [-> { statement_claim(version: 1.2) }, "#{version_shape}the Float 1.2"],
    "the String \"any\" as a version" => [
      -> { statement_claim(version: "any") },
      "Nmax.claim: `version`: `any` doesn't start with an operator: >=, >, <, <= or ="
    ],
    "an exact version with an Integer" => [
      -> { statement_claim(version: Nmax.exact("a", 2)) },
      "#{version_shape}Nmax.exact(…) with the Integer 2"
    ],
    "a version whose == says :any" => [
      -> { statement_claim(version: NmaxSaysEqual.new) },
      "#{version_shape}a NmaxSaysEqual"
    ],
    "a control whose == says :none" => [
      -> { statement_claim(control: NmaxSaysEqual.new) },
      "Nmax.claim: `control` is :none or a claim, not a NmaxSaysEqual"
    ],
    "a stand-in as control" => [
      -> { statement_claim(control: @always_zero) },
      "Nmax.claim: `control` is :none or a claim, not the stand-in `always_zero`"
    ],
    "a perturbation as control" => [
      -> { statement_claim(control: @answers_ok) },
      "Nmax.claim: `control` is :none or a claim, not the perturbation `answers_ok`"
    ],
    "an assumption as control" => [
      -> { statement_claim(control: @stateless) },
      "Nmax.claim: `control` is :none or a claim, not the assumption `stateless`"
    ],
    "an own-code stand-in as control" => [
      -> { statement_claim(control: @own_geo) },
      "Nmax.claim: `control` is :none or a claim, not the own-code stand-in `own_geo`"
    ],
    "a source claim as control" => [
      -> { statement_claim(control: @oneshot) },
      "Nmax.claim: `control` is :none or a claim, not the source claim `oneshot`"
    ],
    "the String \"none\" as control" => [
      -> { statement_claim(control: "none") },
      "Nmax.claim: `control` is :none or a claim, not the String \"none\""
    ],
    "nil as control" => [
      -> { statement_claim(control: nil) }, "Nmax.claim: `control` is :none or a claim, not nil"
    ],
    "a claim as faithful" => [
      -> { statement_claim(faithful: [@known]) },
      "Nmax.claim: `faithful` lists stand-ins (made by `Nmax.stand_in`), not the claim `known_address`"
    ],
    "a perturbation as faithful" => [
      -> { statement_claim(faithful: [@answers_ok]) },
      "Nmax.claim: `faithful` lists stand-ins (made by `Nmax.stand_in`), not the perturbation `answers_ok`"
    ],
    "an own-code stand-in as faithful" => [
      -> { statement_claim(faithful: [@own_geo]) },
      "Nmax.claim: `faithful` lists stand-ins (made by `Nmax.stand_in`), not the own-code stand-in `own_geo`"
    ],
    "a claim as wrong world" => [
      -> { statement_claim(fails_if: [@known]) },
      "Nmax.claim: `fails_if` lists wrong worlds, each a stand-in or a perturbation, not the claim `known_address`"
    ],
    "an assumption as keyed wrong world" => [
      -> { clauses_claim(fails_if: { A: [@always_zero], B: [@stateless] }) },
      "Nmax.claim: `fails_if` lists wrong worlds, each a stand-in or a perturbation, not the assumption `stateless`"
    ],
    "an own-code stand-in as wrong world" => [
      -> { statement_claim(fails_if: [@own_geo]) },
      "Nmax.claim: `fails_if` lists wrong worlds, each a stand-in or a perturbation, not the own-code stand-in " \
      "`own_geo`"
    ],
    "a String as wrong world" => [
      -> { statement_claim(fails_if: ["always_zero"]) },
      "Nmax.claim: `fails_if` lists wrong worlds, each a stand-in or a perturbation, not the String \"always_zero\""
    ],
    "a claim as dependency" => [
      -> { statement_claim(depends_on: [@known]) },
      "Nmax.claim: `depends_on` lists assumptions, not the claim `known_address`"
    ],
    "a stand-in as dependency" => [
      -> { statement_claim(depends_on: [@always_ok]) },
      "Nmax.claim: `depends_on` lists assumptions, not the stand-in `always_ok`"
    ],
    "a perturbation as dependency" => [
      -> { statement_claim(depends_on: [@answers_ok]) },
      "Nmax.claim: `depends_on` lists assumptions, not the perturbation `answers_ok`"
    ],
    "an unknown key" => [
      -> { statement_claim(failsIf: [@always_zero]) },
      "Nmax.claim: unknown key `failsIf`; expected #{claim_keys}"
    ],
    "timeout, which isn't Ruby's" => [
      -> { statement_claim(timeout: 30) }, "Nmax.claim: unknown key `timeout`; expected #{claim_keys}"
    ],
    "a String key" => [
      -> { statement_claim(**{ "scope" => "s" }) }, "Nmax.claim: unknown key `\"scope\"`; expected #{claim_keys}"
    ],
    "a stand-in as subject" => [
      -> { Nmax.claim(@always_zero, :refused, **statement_options) { nil } },
      "Nmax.claim: the first argument is a subject (made by `Nmax.subject`), not the stand-in `always_zero`"
    ],
    "an Integer as subject" => [
      -> { Nmax.claim(7, :refused, **statement_options) { nil } },
      "Nmax.claim: the first argument is a subject (made by `Nmax.subject`), not the Integer 7"
    ],
    "a String name" => [
      -> { Nmax.claim(@geo, "refused", **statement_options) { nil } },
      "Nmax.claim: the name is a Symbol, not the String \"refused\""
    ],
    "nil as name" => [
      -> { Nmax.claim(@geo, nil, **statement_options) { nil } }, "Nmax.claim: the name is a Symbol, not nil"
    ],
    "an empty name" => [
      -> { Nmax.claim(@geo, :" ", **statement_options) { nil } }, "Nmax.claim: the name is empty"
    ],
    "no body" => [
      -> { Nmax.claim(@geo, :refused, **statement_options) },
      "Nmax.claim: the body is a block, and none was given"
    ],
    "an Integer statement" => [
      -> { statement_claim(statement: 3) }, "Nmax.claim: `statement` is a String, not the Integer 3"
    ],
    "a Symbol scope" => [
      -> { statement_claim(scope: :here) }, "Nmax.claim: `scope` is a String, not the Symbol :here"
    ],
    "a nil clause text" => [
      -> { clauses_claim(clauses: { A: "a", B: nil }) }, "Nmax.claim: clause `B`'s text is a String, not nil"
    ],
    "clauses as an Array" => [
      -> { clauses_claim(clauses: [:A]) },
      "Nmax.claim: `clauses` is a Hash of clause names to texts, not an Array"
    ],
    "needs of another shape" => [
      -> { clauses_claim(needs: { B: :A }) },
      "Nmax.claim: `needs` is a Hash of clause names to Arrays of clause names, not a Hash whose `B` is " \
      "the Symbol :A"
    ],
    "a keyed fails_if of another shape" => [
      -> { clauses_claim(fails_if: { A: @always_zero, B: [@always_ok] }) },
      "Nmax.claim: `fails_if` is an Array of wrong worlds or a Hash of clause names to Arrays of them, not a " \
      "Hash whose `A` is a Nmax::StandIn"
    ],
    "faithful not an Array" => [
      -> { statement_claim(faithful: @faithful_geo) }, "Nmax.claim: `faithful` is an Array, not a Nmax::StandIn"
    ],
    "depends_on not an Array" => [
      -> { statement_claim(depends_on: @stateless) },
      "Nmax.claim: `depends_on` is an Array, not a Nmax::Assumption"
    ],
    "a String clause name" => [
      -> { clauses_claim(clauses: { "A" => "a", B: "b" }) },
      "Nmax.claim: `clauses` names clauses by Symbol, not the String \"A\""
    ],
    "an Integer clause name" => [
      -> { clauses_claim(clauses: { 1 => "a", B: "b" }) },
      "Nmax.claim: `clauses` names clauses by Symbol, not the Integer 1"
    ],
    "a String needs key" => [
      -> { clauses_claim(needs: { "B" => [:A] }) }, "Nmax.claim: `needs` names clauses by Symbol, not the String \"B\""
    ],
    "a String needed clause" => [
      -> { clauses_claim(needs: { B: ["A"] }) }, "Nmax.claim: `needs` names clauses by Symbol, not the String \"A\""
    ],
    "a String fails_if key" => [
      -> { clauses_claim(fails_if: { "A" => [@always_zero], B: [@always_ok] }) },
      "Nmax.claim: `fails_if` names clauses by Symbol, not the String \"A\""
    ]
  }.each do |name, (make, message)|
    it "refuses a claim with #{name}" do
      expect_refused(make, message)
    end
  end

  {
    "empty" => ["", "the range is empty"],
    "a blank comparison" => [">=1,", "comparison 2 is blank"],
    "a space" => [">=1 ,<2", "`>=1 `: a space where none is allowed"],
    "no operator" => ["1.2", "`1.2` has no operator"],
    "a tilde" => ["~1.2", "`~` isn't supported"],
    "a star" => ["=1.*", "`*` isn't supported"],
    "an or" => [">=1 || <0.5", "`||` isn't supported"],
    "not equal" => ["!=1", "`!=1` doesn't start with an operator"],
    "no version" => [">=", "`>=` has no version after its operator"],
    "an empty part" => ["=1..2", "`1..2` has an empty part"],
    "a trailing dot" => ["=1.2.", "`1.2.` ends with `.`"],
    "a prefix" => ["=V1.2", "`V1.2`: the only prefix a version may have is one lowercase `v`"],
    "a pre-release" => ["=1.2.0-rc1", "`1.2.0-rc1`: pre-releases and build suffixes aren't supported"],
    "a non-digit" => ["=1.2.x", "`1.2.x`: each part of a version is digits only"],
    "no version meeting both" => [">=2, <1", "no version meets every comparison of `>=2, <1`"],
    "an empty exact" => [[], "`exact()` lists no value"],
    "an empty exact value" => [["sha256:0a1b2c3d", ""], "`exact` has an empty value"],
    "an exact version" => [["sha256:0a1b2c3d", "1.2.0"], "`1.2.0` is a version: write `=1.2.0`"]
  }.each do |name, (version, message)|
    it "refuses a claim whose version has #{name}" do
      given = -> { version.is_a?(Array) ? Nmax.exact(*version) : version }
      refused = raised { statement_claim(version: given.call) }
      expect(refused.class).to equal(Nmax::DeclarationError)
      # The version grammar's texts are the core's, shared by every language, each with a hint after its
      # rule: matched by the rule, as the TS and Python suites match them.
      expect(refused.message).to start_with("Nmax.claim: `version`: #{message}")
    end
  end

  {
    "a stand-in with an unknown key" => [
      -> { Nmax.stand_in(@geo, :refused, dependsOn: []) { "OK" } },
      "Nmax.stand_in: unknown key `dependsOn`; expected depends_on"
    ],
    "a stand-in with no factory" => [
      -> { Nmax.stand_in(@geo, :refused) }, "Nmax.stand_in: the factory is a block, and none was given"
    ],
    "a stand-in with a String name" => [
      -> { Nmax.stand_in(@geo, "refused") { "OK" } }, "Nmax.stand_in: the name is a Symbol, not the String \"refused\""
    ],
    "a stand-in depending on a claim" => [
      -> { Nmax.stand_in(@geo, :refused, depends_on: [@known]) { "OK" } },
      "Nmax.stand_in: `depends_on` lists assumptions, not the claim `known_address`"
    ],
    "a stand-in of an assumption" => [
      -> { Nmax.stand_in(@stateless, :refused) { "OK" } },
      "Nmax.stand_in: the first argument is a subject (made by `Nmax.subject`), not the assumption `stateless`"
    ],
    "a perturbation with depends_on" => [
      -> { Nmax.perturbation(@geo, :refused, depends_on: [@stateless]) { |r| r } },
      "Nmax.perturbation: a perturbation has no `depends_on`: it is the real subject set up differently; the " \
      "claims listing it can declare their own"
    ],
    "a perturbation with other options" => [
      -> { Nmax.perturbation(@geo, :refused, scope: "s") { |r| r } },
      "Nmax.perturbation: a perturbation takes no options"
    ],
    "a perturbation with no factory" => [
      -> { Nmax.perturbation(@geo, :refused) }, "Nmax.perturbation: the factory is a block, and none was given"
    ],
    "a perturbation of an Integer" => [
      -> { Nmax.perturbation(7, :refused) { |r| r } },
      "Nmax.perturbation: the first argument is a subject (made by `Nmax.subject`), not the Integer 7"
    ],
    "an own-code stand-in with a String name" => [
      -> { Nmax.own_stand_in("refused") { "OK" } },
      "Nmax.own_stand_in: the name is a Symbol, not the String \"refused\""
    ],
    "an own-code stand-in with an empty name" => [
      -> { Nmax.own_stand_in(:"") { "OK" } }, "Nmax.own_stand_in: the name is empty"
    ],
    "an own-code stand-in with no factory" => [
      -> { Nmax.own_stand_in(:refused) }, "Nmax.own_stand_in: the factory is a block, and none was given"
    ],
    "a subject without about" => [
      -> { Nmax.subject(real: -> { "OK" }, unreachable: -> { "down" }) }, "Nmax.subject: `about` is required"
    ],
    "a subject whose about is a Symbol" => [
      -> { Nmax.subject(about: :geo, real: -> { "OK" }, unreachable: -> { "down" }) },
      "Nmax.subject: `about` is a String, not the Symbol :geo"
    ],
    "a subject whose real is a String" => [
      -> { Nmax.subject(about: "a", real: "OK", unreachable: -> { "down" }) },
      "Nmax.subject: `real` is a callable, not the String \"OK\""
    ],
    "a subject without unreachable" => [
      -> { Nmax.subject(about: "a", real: -> { "OK" }) }, "Nmax.subject: `unreachable` is a callable, not nil"
    ],
    "a subject with an unknown key" => [
      -> { Nmax.subject(about: "a", real: -> { "OK" }, unreachable: -> { "down" }, block_on: 1) },
      "Nmax.subject: unknown key `block_on`; expected about, real, unreachable or version_probe"
    ],
    "a subject whose version_probe is a String" => [
      -> { Nmax.subject(about: "a", real: -> { "OK" }, unreachable: -> { "down" }, version_probe: "x") },
      "Nmax.subject: `version_probe` is a callable, not the String \"x\""
    ],
    "a subject with a Class for real" => [
      -> { Nmax.subject(about: "a", real: String, unreachable: -> { "down" }) },
      "Nmax.subject: `real` is a callable, not the Class String"
    ],
    "an assumption with an empty about" => [
      -> { Nmax.assumption(:refused, about: "", statement: "s", context: "c") },
      "Nmax.assumption: an assumption's `about` is empty"
    ],
    "an assumption with an empty statement" => [
      -> { Nmax.assumption(:refused, about: "x", statement: "\n", context: "c") },
      "Nmax.assumption: an assumption's `statement` is empty"
    ],
    "an assumption with an empty context" => [
      -> { Nmax.assumption(:refused, about: "x", statement: "s", context: " ") },
      "Nmax.assumption: an assumption's `context` is empty: say how the belief was formed (where it was seen, the " \
      "date and version)"
    ],
    "an assumption without context" => [
      -> { Nmax.assumption(:refused, about: "x", statement: "s") },
      "Nmax.assumption: `context` is required (`context: \"…\"`)"
    ],
    "an assumption with an unknown key" => [
      -> { Nmax.assumption(:refused, about: "x", statement: "s", context: "c", scope: "y") },
      "Nmax.assumption: unknown key `scope`; expected about, statement or context"
    ],
    "an assumption whose statement is an Array" => [
      -> { Nmax.assumption(:refused, about: "x", statement: ["s"], context: "c") },
      "Nmax.assumption: `statement` is a String, not an Array"
    ],
    "an assumption with an Integer name" => [
      -> { Nmax.assumption(7, about: "x", statement: "s", context: "c") },
      "Nmax.assumption: the name is a Symbol, not the Integer 7"
    ],
    "an assumption with an empty name" => [
      -> { Nmax.assumption(:" ", about: "x", statement: "s", context: "c") }, "Nmax.assumption: the name is empty"
    ]
  }.each do |name, (make, message)|
    it "refuses #{name}" do
      expect_refused(make, message)
    end
  end

  {
    "a branch URL" => [
      -> { source_claim(sources: [{ url: blob.sub("a" * 40, "main"), quote: "q" }]) },
      "Nmax.source: source 1: a code URL must be pinned to a full 40-hex commit SHA"
    ],
    "clauses" => [
      -> { source_claim(clauses: { A: "a" }) },
      "Nmax.source: a source claim has one clause, its `statement`; `clauses` is for tested claims"
    ],
    "an http URL" => [
      -> { source_claim(sources: [{ url: "http://docs.rs/tokio", quote: "q" }]) },
      "Nmax.source: source 1: a source URL must be https"
    ],
    "no sources" => [-> { source_claim(sources: []) }, "Nmax.source: a source claim needs at least one source"],
    "about omitted" => [
      -> { Nmax.source(:refused, **without(source_options, :about)) },
      "Nmax.source: `about` is required (`about: \"…\"`)"
    ],
    "sources omitted" => [
      -> { Nmax.source(:refused, **without(source_options, :sources)) },
      "Nmax.source: `sources` is required (`sources: [{ url: \"…\", quote: \"…\" }]`)"
    ],
    "a source without its quote" => [
      -> { source_claim(sources: [{ url: blob }]) }, "Nmax.source: source 1: a source needs `quote`"
    ],
    "a source with an unknown key" => [
      -> { source_claim(sources: [{ url: blob, quote: "q", lines: "1-2" }]) },
      "Nmax.source: source 1: unknown key `lines`; expected url and quote"
    ],
    "a source with String keys" => [
      -> { source_claim(sources: [{ "url" => blob, "quote" => "q" }]) },
      "Nmax.source: source 1: unknown key `\"url\"`; expected url and quote\n" \
      "Nmax.source: source 1: unknown key `\"quote\"`; expected url and quote\n" \
      "Nmax.source: source 1: a source needs `url`\n" \
      "Nmax.source: source 1: a source needs `quote`"
    ],
    "an unknown key" => [
      -> { source_claim(url: blob) }, "Nmax.source: unknown key `url`; expected #{source_keys}"
    ],
    "sources as a Hash" => [
      -> { source_claim(sources: { url: blob, quote: "q" }) },
      "Nmax.source: `sources` is an Array of { url: …, quote: … }, not a Hash"
    ],
    "a source as a String" => [
      -> { source_claim(sources: [blob]) },
      "Nmax.source: source 1 is a Hash { url: …, quote: … }, not the String #{blob.inspect}"
    ],
    "an Integer url" => [
      -> { source_claim(sources: [{ url: 7, quote: "q" }]) },
      "Nmax.source: source 1: `url` is a String, not the Integer 7"
    ],
    "a dependency on a claim" => [
      -> { source_claim(depends_on: [@known]) },
      "Nmax.source: `depends_on` lists assumptions, not the claim `known_address`"
    ],
    "a dependency on a source claim" => [
      -> { source_claim(depends_on: [@oneshot]) },
      "Nmax.source: `depends_on` lists assumptions, not the source claim `oneshot`"
    ]
  }.each do |name, (make, message)|
    it "refuses a source claim with #{name}" do
      expect_refused(make, message)
    end
  end

  describe "the sites and keys of declarations" do
    it "refuses a declaration evaluated from a string, which has no file" do
      line = __LINE__ + 1
      refused = raised { eval('Nmax.assumption(:evald, about: "x", statement: "s", context: "c")', binding, __FILE__) } # rubocop:disable Style/EvalWithLocation
      expect(refused).to be_nil # control: eval given a real file is that file's
      refused = raised { eval('Nmax.assumption(:evald_too, about: "x", statement: "s", context: "c")') } # rubocop:disable Style/EvalWithLocation
      expect(refused.class).to equal(Nmax::DeclarationError)
      expect(refused.message).to eq(
        "Nmax.assumption `evald_too`: declared at (eval at #{__FILE__}:#{line + 2}):1, which isn't a file; " \
        "declare it in a file"
      )
    end

    it "refuses one ID declared twice from one line with other options" do
      refused = raised do
        %w[one two].each { |s| Nmax.assumption(:twice, about: "x", statement: s, context: "c") }
      end
      expect(refused.class).to equal(Nmax::DeclarationError)
      expect(refused.message).to eq(
        "Nmax.assumption `twice`: #{__FILE__}:#{__LINE__ - 4} declared it before with other options or blocks; " \
        "one ID from one line declares one thing (give each its own ID)"
      )
    end

    it "refuses one ID declared twice from one line with blocks from other places" do
      factories = [
        -> { "a" },
        -> { "b" }
      ]
      refused = raised { factories.each { |f| Nmax.stand_in(@geo, :twice_made, &f) } }
      expect(refused.class).to equal(Nmax::DeclarationError)
      expect(refused.message).to start_with("Nmax.stand_in `twice_made`: #{__FILE__}:#{__LINE__ - 2} declared it")
    end

    it "refuses one ID twice from one line with callables of one class configured differently" do
      refused = raised do
        %w[a b].map { |a| NmaxService.new(a) }.each { |s| Nmax.subject(about: "toy:svc", real: s, unreachable: s) }
      end
      expect(refused.class).to equal(Nmax::DeclarationError)
      expect(refused.message).to start_with("Nmax.subject `toy:svc`: #{__FILE__}:#{__LINE__ - 3} declared it before")
    end

    it "gives the first object back for callables of one class configured alike" do
      made = [NmaxService.new("a"), NmaxService.new("a")].map do |s|
        Nmax.subject(about: "toy:svc_alike", real: s, unreachable: s)
      end
      expect(made[0]).to be_a(Nmax::Subject)
      expect(made[1]).to equal(made[0])
    end

    it "gives the first object back for callables that hold themselves" do
      made = nil
      expect do
        made = [NmaxLooped.new, NmaxLooped.new].map { |s| Nmax.subject(about: "toy:looped", real: s, unreachable: s) }
      end.not_to raise_error
      expect(made[1]).to equal(made[0])
    end

    it "accepts distinct IDs from one line, each its own object" do
      made = %i[first_id second_id].map { |id| Nmax.assumption(id, about: "x", statement: "s", context: "c") }
      expect(made.map(&:name)).to eq(%i[first_id second_id])
      expect(made[0]).not_to equal(made[1])
    end

    it "gives the first object back when one line declares one thing again" do
      made = Array.new(2) { Nmax.stand_in(@geo, :again) { "OK" } }
      expect(made[0]).to be_a(Nmax::StandIn)
      expect(made[1]).to equal(made[0])
    end
  end
end
