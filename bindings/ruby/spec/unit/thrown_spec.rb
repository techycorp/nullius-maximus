# frozen_string_literal: true

require_relative "../../lib/nmax/thrown"
require_relative "../../lib/nmax/config"
require_relative "../support/child_rspec"

# The texts made in Ruby about a raised exception, and how the runner sorts
# it (writer's call 3): an assertion failure, an error, or something that
# propagates; its cause; its place (the first frame outside nmax and RSpec's
# own libraries); an assertion's site. No native code: :pure.
RSpec.describe Nmax::Thrown, :pure do
  def raised
    yield
    nil
  rescue Exception => e # rubocop:disable Lint/RescueException
    e
  end

  here = "spec/unit/thrown_spec.rb"

  describe ".assertion?" do
    it "is true for a failing expect and for aggregate_failures' failure" do
      failed = raised { expect(1).to eq(2) }
      aggregated = raised do
        aggregate_failures do
          expect(1).to eq(2)
          expect(3).to eq(4)
        end
      end
      expect([failed, aggregated].map { |e| described_class.assertion?(e) }).to eq([true, true])
    end

    it "is false for a StandardError, a ScriptError, an Interrupt and an RSpec::Mocks::MockExpectationError" do
      found = [RuntimeError.new("x"), NotImplementedError.new("x"), Interrupt.new,
               RSpec::Mocks::MockExpectationError.new("x")].map { |e| described_class.assertion?(e) }
      expect(found).to eq([false, false, false, false])
    end
  end

  describe ".propagates?" do
    it "is false for assertion failures and errors: StandardError, ScriptError, SystemStackError" do
      kept = [raised { expect(1).to eq(2) }, ArgumentError.new("x"), NotImplementedError.new("x"),
              LoadError.new("x"), SystemStackError.new("x")]
      expect(kept.map { |e| described_class.propagates?(e) }).to eq([false] * 5)
    end

    it "is true for everything else: Interrupt, SignalException, SystemExit, NoMemoryError, a mock's error" do
      passed_on = [Interrupt.new, SignalException.new("TERM"), SystemExit.new(1), NoMemoryError.new("x"),
                   RSpec::Mocks::MockExpectationError.new("x"), Class.new(Exception).new("x")] # rubocop:disable Lint/InheritException
      expect(passed_on.map { |e| described_class.propagates?(e) }).to eq([true] * 6)
    end
  end

  describe ".cause" do
    it "is the class's full name, then the message, stripped" do
      expect(described_class.cause(ArgumentError.new("bad address"))).to eq("ArgumentError: bad address")
      expect(described_class.cause(raised { expect(1).to eq(2) }))
        .to eq("RSpec::Expectations::ExpectationNotMetError: expected: 2\n     got: 1\n\n(compared using ==)")
    end

    it "is the class's name alone for an empty message" do
      expect(described_class.cause(RuntimeError.new(""))).to eq("RuntimeError")
    end

    it "says so when the message can't be shown" do
      unshowable = Class.new(StandardError) do
        def self.name = "Unshowable"
        def message = raise("no")
      end
      expect(described_class.cause(unshowable.new)).to eq("Unshowable (its message can't be shown)")
    end
  end

  describe ".place" do
    it "is the line that raised, relative to the working directory" do
      e = raised { raise ArgumentError, "bad" }
      expect(described_class.place(e)).to eq("#{here}:#{__LINE__ - 1}")
    end

    it "skips RSpec's own frames, so a failing expect is placed at its line" do
      e = raised { expect(1).to eq(2) }
      expect(described_class.place(e)).to eq("#{here}:#{__LINE__ - 1}")
    end

    it "skips nmax's own frames" do
      e = raised { Nmax::Config.real_tier?({ "NMAX_REAL" => "yes" }) }
      expect(described_class.place(e)).to eq("#{here}:#{__LINE__ - 1}")
    end

    it "is nil for an exception never raised" do
      expect(described_class.place(RuntimeError.new("x"))).to be_nil
    end
  end

  describe ".site" do
    it "is the caller's line outside nmax" do
      expect(described_class.site).to eq("#{here}:#{__LINE__}")
    end
  end

  describe ".shown" do
    it "gives a path inside the working directory relative to it, and leaves one outside as it is" do
      expect(described_class.shown(File.join(Dir.pwd, "spec", "x.rb"))).to eq("spec/x.rb")
      expect(described_class.shown("/nowhere/x.rb")).to eq("/nowhere/x.rb")
    end
  end
end

# Minitest's classes (writer's call 3: each checked only if defined), with
# the minitest this Ruby bundles, in a plain child Ruby: rspec's bundle has
# no minitest.
RSpec.describe "Nmax::Thrown under minitest" do
  it "reads Minitest::Assertion as an assertion failure, and Minitest::Skip, a subclass, not" do
    code = "require \"minitest\"\nrequire \"nmax/thrown\"\n" \
           "print [Minitest::Assertion.new(\"a\"), Minitest::Skip.new(\"s\")].map { |e| Nmax::Thrown.assertion?(e) }" \
           ".inspect\n"
    run = ChildRSpec.project("m.rb" => code) { |dir| ChildRSpec.ruby(dir, "m.rb") }
    expect([run.err, run.out]).to eq(["", "[true, false]"])
  end

  it "propagates Minitest::Skip, not a StandardError, and not Minitest::Assertion, a failure" do
    code = "require \"minitest\"\nrequire \"nmax/thrown\"\n" \
           "print [Minitest::Assertion.new(\"a\"), Minitest::Skip.new(\"s\")].map { |e| Nmax::Thrown.propagates?(e) }" \
           ".inspect\n"
    run = ChildRSpec.project("m.rb" => code) { |dir| ChildRSpec.ruby(dir, "m.rb") }
    expect([run.err, run.out]).to eq(["", "[false, true]"])
  end
end
