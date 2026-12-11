# frozen_string_literal: true

# crates/nmax-negative/src/red.rs in Ruby (bindings/node/ts/red/red.test.ts's
# counterpart): claims whose evidence doesn't hold. scripts/red-check.rb
# runs each example named below alone and requires it to fail with a report
# containing these lines (`expect: <example> | <line>`) and none of the
# `never:` lines, and the green one to pass. The lines are red.rs's, with
# Ruby's IDs (a claim's name, no module path), places in red/ (no column),
# and Ruby's own words where its vocabulary differs: a raised exception's
# cause is "raised: <Class>: <message>" (Rust: "panicked: <message>", TS:
# "threw: Error: <message>"); real()'s failure and a version probe's are the
# raised exception's cause ("RuntimeError: no credentials"), the probe's at
# its place; and an assertion failure's cause, several lines in Ruby
# (rspec-expectations' message), follows its place, as Rust's assert_eq!
# message does.
#
# expect: wrong_passes nmax_fast | an impossible address returns ZERO_RESULTS
# expect: wrong_passes nmax_fast | wrong-world stand-in faithful_too: needs an assertion failure, got a pass
# expect: control_fails nmax_real | a claim whose control fails on the real system
# expect: control_fails nmax_real | control bad_control: needs a pass, got an assertion failure
# expect: control_fails nmax_real | the real system: needs a pass, didn't run (skipped: the control failed)
# expect: bad_control nmax_fast | a control that fails on the real system
# expect: bad_control nmax_fast | faithful stand-in faithful: needs a pass, got an assertion failure at red/red_spec.rb:
# expect: bad_control nmax_fast | wrong-world stand-in always_ok: needs an assertion failure, got a pass
# expect: real_errs nmax_real | a claim whose real system can't be reached
# expect: real_errs nmax_real | the real system: needs a pass, didn't run (real() failed: RuntimeError: no credentials)
# expect: version_outside nmax_real | a claim whose subject's version moved on
# expect: version_outside nmax_real |   version: =2.1.339 (toy:probed is 2.1.340)
# expect: version_outside nmax_real | the version check failed:
# expect: version_outside nmax_real |   toy:probed is 2.1.340, the claim says =2.1.339: read the changelog, then update the claim's version
# never: version_outside nmax_real | the claim's evidence doesn't hold
# expect: version_probe_fails nmax_real | a claim whose subject's version probe fails
# expect: version_probe_fails nmax_real |   version: >=1 (its version probe failed)
# expect: version_probe_fails nmax_real | the version check failed:
# expect: version_probe_fails nmax_real |   toy:probe-fails's version probe failed (RuntimeError: no such file) at red/red_spec.rb:
# never: version_probe_fails nmax_real | the claim's evidence doesn't hold
# expect: cross nmax_fast | a claim naming a stand-in of another interface
# expect: cross nmax_fast | about_via_faithful: stand-in faithful_unreached in claim cross's faithful has another about
# expect: noisy nmax_fast | faithful stand-in down: needs a pass, got an error (raised: RuntimeError: connection refused) at red/toy.rb:
# expect: noisy nmax_fast |   faithful stand-in down: an error at red/toy.rb:
# never: noisy nmax_fast | rescued inside the body
# expect: careless nmax_fast | ZERO: an impossible address returns ZERO_RESULTS
# expect: careless nmax_fast | KNOWN: a known address returns OK
# expect: careless nmax_fast | wrong-world stand-in denied (for clause ZERO), clause KNOWN: needs a pass, got an assertion failure at red/red_spec.rb:
# expect: careless nmax_fast |     RSpec::Expectations::ExpectationNotMetError: expected: "OK"
# expect: careless nmax_fast |   wrong-world stand-in denied: an assertion failure
# expect: careless nmax_fast |     clause ZERO: failed at red/red_spec.rb:
# expect: careless nmax_fast |     clause KNOWN: failed at red/red_spec.rb:
# expect: unreached nmax_fast | faithful stand-in faithful, clause KNOWN: needs a pass, got not reached
# expect: unreached nmax_fast |     clause ZERO: passed
# expect: unreached nmax_fast |     clause KNOWN: not reached
# expect: unreached nmax_fast |   faithful stand-in faithful: a clause not reached
# never: unreached nmax_fast | got an error
# expect: lively_unreachable nmax_fast | unreachable stand-in of toy:lively: needs an assertion failure or an error, got a pass
# expect: cross_perturbed nmax_fast | a claim naming a perturbation of another interface
# expect: cross_perturbed nmax_fast | about_via_perturb: perturbation other_about in claim cross_perturbed's perturbs has another about
# expect: depends nmax_fast | a red claim that depends on an assumption
# expect: depends nmax_fast |   scope: the toy geocoder in this process: no real subject
# expect: depends nmax_fast |   version: >=1.2, <2
# expect: depends nmax_fast |   depends on assumption quota_error: quota exhaustion returns OVER_QUERY_LIMIT
# expect: depends nmax_fast |   wrong-world stand-in faithful_too: needs an assertion failure, got a pass
# expect: depends nmax_fast |     depends on assumption retry_after: a 429 carries Retry-After in seconds
# never: depends nmax_fast | verified by
# never: depends nmax_fast | proven by
# green: green nmax_fast

module Red
  SCOPE = "a toy subject in this test process: no real subject"
  GEO = Toy::GEO

  FAITHFUL = Nmax.stand_in(GEO, :faithful) { Toy.geo(:faithful) }
  # Answers like the real one: as a wrong-world stand-in it passes.
  FAITHFUL_TOO = Nmax.stand_in(GEO, :faithful_too) { Toy.geo(:faithful) }
  DENIED = Nmax.stand_in(GEO, :denied) { Toy.geo(:denied) }
  ALWAYS_OK = Nmax.stand_in(GEO, :always_ok) { Toy.geo(:always_ok) }
  ALWAYS_ZERO = Nmax.stand_in(GEO, :always_zero) { Toy.geo(:always_zero) }
  # A stand-in that depends on an assumption: every claim using it prints the dependency on its runs.
  DENIED_ASSUMED = Nmax.stand_in(GEO, :denied_assumed, depends_on: [Toy::RETRY_AFTER]) { Toy.geo(:denied) }
  # Unreachable: the probe raises, an error inside the run.
  DOWN = Nmax.stand_in(GEO, :down) { Toy.geo(:down) }

  ZERO_RESULTS = proc do |g, t|
    status = g.geocode("nowhere")
    t.asserting { expect(status).to eq("ZERO_RESULTS") }
  end

  # ZERO: the impossible address; KNOWN: a known one.
  BOTH_BODY = proc do |g, t|
    nowhere = g.geocode("nowhere")
    known = g.geocode("1600 Amphitheatre Parkway")
    t.clause(:ZERO) { expect(nowhere).to eq("ZERO_RESULTS") }
    t.clause(:KNOWN) { expect(known).to eq("OK") }
  end
  BOTH = { ZERO: "an impossible address returns ZERO_RESULTS", KNOWN: "a known address returns OK" }.freeze

  Nmax.claim(GEO, :wrong_passes, statement: "an impossible address returns ZERO_RESULTS", scope: SCOPE,
                                 version: :any, control: :none, faithful: [FAITHFUL],
                                 fails_if: [DENIED, FAITHFUL_TOO], &ZERO_RESULTS)

  # The green control: `depends_on` on a claim and on a stand-in changes no verdict.
  Nmax.claim(GEO, :green, statement: "the same claim, with honest stand-ins", scope: SCOPE, version: :any,
                          depends_on: [Toy::QUOTA_ERROR], control: :none, faithful: [FAITHFUL],
                          fails_if: [DENIED_ASSUMED, ALWAYS_OK], &ZERO_RESULTS)

  # Red: a wrong-world stand-in passes. Its report shows its scope, version and dependency under the statement.
  Nmax.claim(GEO, :depends, statement: "a red claim that depends on an assumption",
                            scope: "the toy geocoder in this process: no real subject", version: ">=1.2, <2",
                            depends_on: [Toy::QUOTA_ERROR], control: :none, faithful: [FAITHFUL],
                            fails_if: [DENIED_ASSUMED, FAITHFUL_TOO], &ZERO_RESULTS)

  # Each run raises twice: once rescued by the body itself, then the faithful stand-in's error.
  Nmax.claim(GEO, :noisy, statement: "a claim whose faithful stand-in errors", scope: SCOPE, version: :any,
                          control: :none, faithful: [DOWN], fails_if: [DENIED]) do |g, t|
    begin
      raise "rescued inside the body"
    rescue RuntimeError
      nil # the body's own error, handled: no part of the run's outcome
    end
    instance_exec(g, t, &ZERO_RESULTS)
  end

  BAD_CONTROL = Nmax.claim(GEO, :bad_control, statement: "a control that fails on the real system", scope: SCOPE,
                                              version: :any, control: :none, faithful: [FAITHFUL],
                                              fails_if: [ALWAYS_OK]) do |g, t|
    status = g.geocode("nowhere")
    t.asserting { expect(status).to eq("OK") }
  end

  Nmax.claim(GEO, :control_fails, statement: "a claim whose control fails on the real system", scope: SCOPE,
                                  version: :any, control: BAD_CONTROL, faithful: [FAITHFUL],
                                  fails_if: [ALWAYS_OK], &ZERO_RESULTS)

  NO_CREDS = Nmax.subject(about: "toy:no-credentials", real: -> { raise "no credentials" },
                          unreachable: -> { Toy.geo(:down) })
  FAITHFUL_UNREACHED = Nmax.stand_in(NO_CREDS, :faithful_unreached) { Toy.geo(:faithful) }
  ALWAYS_OK_UNREACHED = Nmax.stand_in(NO_CREDS, :always_ok_unreached) { Toy.geo(:always_ok) }

  Nmax.claim(NO_CREDS, :real_errs, statement: "a claim whose real system can't be reached", scope: SCOPE,
                                   version: :any, control: :none, faithful: [FAITHFUL_UNREACHED],
                                   fails_if: [ALWAYS_OK_UNREACHED], &ZERO_RESULTS)

  PROBED = Nmax.subject(about: "toy:probed", real: -> { Toy.geo(:faithful) }, unreachable: -> { Toy.geo(:down) },
                        version_probe: ->(_geo) { "2.1.340" })

  # The evidence holds; the probe answers a version outside the claim's.
  Nmax.claim(PROBED, :version_outside, statement: "a claim whose subject's version moved on", scope: SCOPE,
                                       version: "=2.1.339", control: :none,
                                       faithful: [Nmax.stand_in(PROBED, :probed_faithful) { Toy.geo(:faithful) }],
                                       fails_if: [Nmax.stand_in(PROBED, :probed_always_ok) { Toy.geo(:always_ok) }],
             &ZERO_RESULTS)

  PROBE_FAILS = Nmax.subject(about: "toy:probe-fails", real: -> { Toy.geo(:faithful) },
                             unreachable: -> { Toy.geo(:down) }, version_probe: ->(_geo) { raise "no such file" })

  # The evidence holds; the probe fails.
  Nmax.claim(PROBE_FAILS, :version_probe_fails,
             statement: "a claim whose subject's version probe fails", scope: SCOPE, version: ">=1", control: :none,
             faithful: [Nmax.stand_in(PROBE_FAILS, :probe_fails_faithful) { Toy.geo(:faithful) }],
             fails_if: [Nmax.stand_in(PROBE_FAILS, :probe_fails_always_ok) { Toy.geo(:always_ok) }],
             &ZERO_RESULTS)

  Nmax.claim(GEO, :cross, statement: "a claim naming a stand-in of another interface", scope: SCOPE,
                          version: :any, control: :none, faithful: [FAITHFUL_UNREACHED],
                          fails_if: [ALWAYS_OK], &ZERO_RESULTS)

  # Of the same kind of value as GEO's, but another subject's `about`.
  OTHER_ABOUT = Nmax.perturbation(NO_CREDS, :other_about) { |_real| Toy.geo(:always_ok) }

  Nmax.claim(GEO, :cross_perturbed, statement: "a claim naming a perturbation of another interface", scope: SCOPE,
                                    version: :any, control: :none, faithful: [FAITHFUL],
                                    fails_if: [DENIED, OTHER_ABOUT], &ZERO_RESULTS)

  # `denied` breaks both clauses, filed under ZERO: isolation names KNOWN.
  Nmax.claim(GEO, :careless, clauses: BOTH, scope: SCOPE, version: :any, control: :none, faithful: [FAITHFUL],
                             fails_if: { ZERO: [DENIED], KNOWN: [ALWAYS_ZERO] }, &BOTH_BODY)

  # KNOWN is never asserted.
  Nmax.claim(GEO, :unreached, clauses: BOTH, scope: SCOPE, version: :any, control: :none, faithful: [FAITHFUL],
                              fails_if: { ZERO: [ALWAYS_OK], KNOWN: [ALWAYS_ZERO] }) do |g, t|
    nowhere = g.geocode("nowhere")
    t.clause(:ZERO) { expect(nowhere).to eq("ZERO_RESULTS") }
  end

  LIVELY = Nmax.subject(about: "toy:lively", real: -> { Toy.geo(:faithful) }, unreachable: -> { Toy.geo(:faithful) })

  # The unreachable stand-in passes every clause.
  Nmax.claim(LIVELY, :lively_unreachable,
             clauses: BOTH, scope: SCOPE, version: :any, control: :none,
             faithful: [Nmax.stand_in(LIVELY, :lively_faithful) { Toy.geo(:faithful) }],
             fails_if: { ZERO: [Nmax.stand_in(LIVELY, :lively_always_ok) { Toy.geo(:always_ok) }],
                         KNOWN: [Nmax.stand_in(LIVELY, :lively_always_zero) { Toy.geo(:always_zero) }] },
             &BOTH_BODY)
end
