# frozen_string_literal: true

# What RSpec raises for a failed assertion and a failed mock expectation, the
# classes nmax's runner sorts (the archive's ruby-wrapper plan, writer's
# call 3), in this rspec process: rspec-expectations 3.13.6, rspec-mocks
# 3.13.9, Ruby 3.3.5. Each block's `form` local is how a failure is made as a
# claim's body makes it; a clause's red is the block run with it set to its
# Fails-if world (a patch, reverted).

# Claim:    a failing `expect(…).to` raises RSpec::Expectations::ExpectationNotMetError (RAISES), which isn't a
#           StandardError (NOT_STANDARD); `aggregate_failures { … }` with two failing `expect`s raises
#           RSpec::Expectations::MultipleExpectationsNotMetError, an ExpectationNotMetError (AGGREGATE).
# Scope:    real use: `expect` and `aggregate_failures` inside an example, as a claim's body calls them in its
#           generated example.
# Relied on by: Nmax::Thrown.assertion? (an assertion failure is an ExpectationNotMetError, which covers
#           aggregate_failures'), checked before "a StandardError errors the run"; and Thrown.propagates?, which
#           must not let an ExpectationNotMetError through as "neither an assertion nor an error".
# Fails if: rspec-expectations raises another class, such as a RuntimeError (form :runtime: RAISES' class, and
#           NOT_STANDARD, since a RuntimeError is a StandardError); the aggregated failure isn't an
#           ExpectationNotMetError (form :runtime: AGGREGATE).
#           Considered, not modelled: rspec-expectations configured to warn instead of raise
#           (`RSpec::Expectations.configuration`'s failure notifier): nmax's claims run with the default.
# Control:  each form raised something: every example asserts the raised value non-nil first.
RSpec.describe "a failing expect" do
  form = :expect

  def raised
    yield
    nil
  rescue Exception => e # rubocop:disable Lint/RescueException
    e
  end

  define_method(:failing) do
    raised { form == :expect ? expect(1).to(eq(2)) : raise("expected: 2, got: 1") }
  end

  define_method(:aggregated) do
    raised do
      raise "2 failures" unless form == :expect

      aggregate_failures do
        expect(1).to eq(2)
        expect(3).to eq(4)
      end
    end
  end

  it "raises ExpectationNotMetError (RAISES)" do
    e = failing
    expect(e).not_to be_nil
    expect(e.class).to be(RSpec::Expectations::ExpectationNotMetError)
  end

  it "raises something that isn't a StandardError (NOT_STANDARD)" do
    e = failing
    expect(e).not_to be_nil
    expect(e.is_a?(StandardError)).to be(false)
  end

  it "aggregates into a MultipleExpectationsNotMetError, an ExpectationNotMetError (AGGREGATE)" do
    e = aggregated
    expect(e).not_to be_nil
    expect([e.class, e.is_a?(RSpec::Expectations::ExpectationNotMetError)])
      .to eq([RSpec::Expectations::MultipleExpectationsNotMetError, true])
  end
end

# Claim:    a double sent a message it doesn't allow raises RSpec::Mocks::MockExpectationError (CLASS), which
#           isn't a StandardError (NOT_STANDARD) nor an RSpec::Expectations::ExpectationNotMetError (NOT_ASSERTION).
# Scope:    real use: rspec-mocks' `double` in an example, as a claim's body would call one.
# Relied on by: Nmax::Thrown: a MockExpectationError is neither an assertion failure nor an error, so it
#           propagates out of the run and fails the generated example with RSpec's own report (fails closed;
#           writer's call 3, a §8 row).
# Fails if: rspec-mocks raises another class (CLASS); a StandardError subclass, which nmax would record as an
#           error (form :runtime, a RuntimeError: NOT_STANDARD); an ExpectationNotMetError, which nmax would read
#           as an assertion failure (form :expectation: NOT_ASSERTION).
#           Considered, not modelled: rspec-mocks' minitest integration, which replaces MockExpectationError
#           with minitest's assertion class; nmax runs under RSpec.
# Control:  the double's allowed message answers (`allow`), in the same example, and the unexpected one raised
#           something (asserted non-nil first).
RSpec.describe "a double's unexpected message" do
  form = :double

  define_method(:unexpected) do
    geo = double("geo")
    allow(geo).to receive(:answer).and_return("OK")
    expect(geo.answer).to eq("OK")
    case form
    when :double then geo.distance
    when :runtime then raise "received unexpected message :distance"
    else raise RSpec::Expectations::ExpectationNotMetError, "received unexpected message :distance"
    end
    nil
  rescue Exception => e # rubocop:disable Lint/RescueException
    e
  end

  it "raises MockExpectationError (CLASS)" do
    e = unexpected
    expect(e).not_to be_nil
    expect(e.class).to be(RSpec::Mocks::MockExpectationError)
  end

  it "raises something that isn't a StandardError (NOT_STANDARD)" do
    e = unexpected
    expect(e).not_to be_nil
    expect(e.is_a?(StandardError)).to be(false)
  end

  it "raises something that isn't an ExpectationNotMetError (NOT_ASSERTION)" do
    e = unexpected
    expect(e).not_to be_nil
    expect(e.is_a?(RSpec::Expectations::ExpectationNotMetError)).to be(false)
  end
end
