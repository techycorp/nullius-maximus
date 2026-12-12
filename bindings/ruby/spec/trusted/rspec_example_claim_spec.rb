# frozen_string_literal: true

require "json"

require_relative "../support/child_rspec"
require_relative "../support/panic_probe"

# What RSpec does around an example that nmax's generated `nmax_fast`
# example relies on (the archive's ruby-wrapper plan, RB4's trusted
# base), each through a spawned child rspec on a fixture project, with this
# bundle's rspec-core 3.13.7 and rspec-expectations 3.13.6 under Ruby 3.3.5.
# Each block's `form` or `mode` local is the setup as nmax meets it; a
# clause's red is the block run with it set to its Fails-if world (a patch,
# reverted).

# Claim:    in an example carrying `aggregate_failures: true` metadata, given by
#           `config.define_derived_metadata`, a failing `expect` doesn't raise, so the example's code after it runs
#           (CONTINUES), and the example still fails, its failure naming the expectation (FAILS).
# Scope:    real use: rspec-core's built-in `around(:example, aggregate_failures: true)` hook, the metadata set
#           config-wide as a consumer would set it for every example, generated ones included.
# Relied on by: Nmax::RSpecIntegration's generated example refuses to start when it carries `:aggregate_failures`
#           (writer's call 3): under it, a failing `expect` inside `t.clause` wouldn't raise, so the clause would
#           read as passed.
# Fails if: the metadata leaves `expect` raising (mode "": no metadata, the code after the expect never runs:
#           CONTINUES' marker is missing).
# Control:  FAILS: the example failed with the expectation's text, so the expectation was evaluated.
RSpec.describe "aggregate_failures metadata" do
  mode = "c.define_derived_metadata { |m| m[:aggregate_failures] = true }"

  before(:context) do
    files = {
      ".rspec" => "--require spec_helper\n",
      "spec/spec_helper.rb" => "RSpec.configure { |c| #{mode} }\n",
      "spec/a_spec.rb" => "RSpec.describe(\"g\") do\n  it(\"x\") do\n    expect(1).to eq(2)\n    " \
                          "File.write(\"continued\", \"\")\n  end\nend\n"
    }
    ChildRSpec.project(files) do |dir|
      @run = ChildRSpec.rspec(dir, listing: true)
      @continued = File.exist?(File.join(dir, "continued"))
    end
    @example = @run.examples&.first
  end

  it "runs the code after a failing expect (CONTINUES)" do
    expect(@continued).to be(true)
  end

  it "still fails the example, naming the expectation (FAILS)" do
    expect(@example).not_to be_nil
    expect([@example["status"], @example.dig("exception", "message").to_s]).to match(["failed", /expected: 2/])
  end
end

# Claim:    what a passing example writes to `$stderr` reaches rspec's own stderr under the default (progress)
#           formatter (SHOWN).
# Scope:    real use: rspec-core 3.13.7 run with no formatter option and no output capture, as a consumer runs it.
# Relied on by: the generated nmax_fast example prints a passing claim's fast tier's notes and site notes to
#           stderr (RB4's "report"); a runner that hid passing examples' output would hide them.
# Fails if: the runner captures a passing example's output, as pytest does (form: an `around` hook swapping
#           `$stderr` for a StringIO while the example runs, a stand-in for that capture: the note is missing).
# Control:  the example passed, in the same run (its status in the listing).
RSpec.describe "a passing example's stderr" do
  form = ""

  before(:context) do
    files = {
      ".rspec" => "--require spec_helper\n",
      "spec/spec_helper.rb" => "RSpec.configure { |c| #{form} }\n",
      "spec/a_spec.rb" => "RSpec.describe(\"g\") { it(\"x\") { $stderr.puts(\"nmax-note-7f3\") } }\n"
    }
    ChildRSpec.project(files) { |dir| @run = ChildRSpec.rspec(dir, listing: true) }
  end

  it "passes the example (control)" do
    expect(@run.examples&.map { |e| e["status"] }).to eq(["passed"])
  end

  it "shows its stderr (SHOWN)" do
    expect(@run.err.lines.map(&:chomp)).to include("nmax-note-7f3")
  end
end

# Claim:    a panic in an export made as bindings/ruby/ext/nmax's are, raised by magnus with `rb_exc_fatal` while an
#           example runs, fails that example with class `fatal` and the panic's message (FAILS), and rspec goes on:
#           the next example runs and passes, and rspec exits 1, killed by no signal (GOES_ON).
# Scope:    the panic probe (spec/fixtures/panic_probe; see panic_claim_spec.rb for how it differs from the
#           extension), called from the example's body; rspec-core 3.13.7, Ruby 3.3.5, darwin-arm64 (macOS 15), and
#           linux-x64 and linux-arm64 (ubuntu-24.04, glibc 2.39), each world's red below seen on each (Linux in CI
#           run 48912661476, 2026-12-12; the abort world (SIGABRT) there, and in the 2026-12-11 macOS re-run, was the
#           probe built with panic=abort (CARGO_PROFILE_RELEASE_PANIC=abort), not the stand-in named below).
# Relied on by: the generated example, which calls the binding through the runner (its `rescue` frames, which
#           `rb_exc_fatal` skips, are covered by the next claim, on that path); a panic in the binding or the core
#           (a bug) must fail that claim's example, never pass it nor end the whole run silently.
# Fails if: magnus doesn't guard the export, so the process aborts (probe perturbed: an `extern "C"` function
#           panicking unguarded; SIGABRT: GOES_ON's assertion); magnus swallows the panic and the example passes
#           (probe perturbed: the panic caught and the call returning: FAILS' assertion).
#           Considered, not modelled: RSpec catching the panic only because its example runs inside `ensure`
#           frames (after an `ensure`, CRuby raises the pending `fatal` again as an ordinary exception: observed
#           in RB2, undocumented); rspec-core 3.13.7 has no example path without one, so that world isn't
#           reachable here.
# Control:  GOES_ON: the next example passed in the same run.
RSpec.describe "a binding panic inside an example" do
  before(:context) do
    probe = PanicProbe.build!
    spec = "require ENV.fetch(\"NMAX_PANIC_PROBE\")\nRSpec.describe(\"g\") do\n  " \
           "it(\"panics\") { NmaxPanicProbe.panic_with(\"boom\") }\n  it(\"runs after\") { nil }\nend\n"
    ChildRSpec.project("spec/a_spec.rb" => spec) do |dir|
      @run = ChildRSpec.rspec(dir, "--order", "defined", listing: true,
                                                         env: { "NMAX_PANIC_PROBE" => probe, "RUST_BACKTRACE" => "0" })
    end
  end

  it "fails the example with fatal and the panic's message (FAILS)" do
    panicked = @run.examples&.first
    expect(panicked).not_to be_nil
    expect([panicked["status"], panicked.dig("exception", "class"), panicked.dig("exception", "message")])
      .to eq(%w[failed fatal boom])
  end

  it "runs the next example, and exits 1 (GOES_ON)" do
    expect([@run.status.termsig, @run.status.exitstatus]).to eq([nil, 1])
    expect(@run.examples&.map { |e| [e["description"], e["status"]] }&.last).to eq(["runs after", "passed"])
  end
end

# Claim:    a panic raised by magnus with `rb_exc_fatal` inside the generated `nmax_fast` example, in a stand-in's
#           factory, in a `t.asserting` block or in the binding's `judge`, fails that example with class `fatal`
#           and the panic's message (PATH_FAILS); nmax's own `rescue Exception` frames don't see it, so the
#           panicking run's value isn't closed (SKIPS_RESCUE); and rspec goes on: the next example runs and
#           passes, and rspec exits 1, killed by no signal (PATH_GOES_ON); each with webmock loaded or not (strict
#           mode's `ensure` frame around each run lies outside the rescue that closes the run's value).
# Scope:    the panic probe (as above), called from the factory and the clause, and from a wrapper prepended to
#           `Nmax::Native.judge` that panics before the real call (the binding has no input that panics); the
#           runner and `nmax/rspec` as shipped; two setups: spec_helper requiring nmax/rspec alone, and requiring
#           `webmock/rspec` (webmock 3.42.0) before nmax/rspec; rspec-core 3.13.7, Ruby 3.3.5, darwin-arm64
#           (macOS 15), and linux-x64 and linux-arm64 (ubuntu-24.04, glibc 2.39), each world's red below seen on each
#           (Linux in CI run 48912661476, 2026-12-12; the abort world (SIGABRT) there, and in the 2026-12-11 macOS
#           re-run, was the probe built with panic=abort (CARGO_PROFILE_RELEASE_PANIC=abort), not the stand-in named
#           below).
# Relied on by: Nmax::Runner and Nmax::RSpecExample.fast, which call the factory, the body and the binding
#           inside `rescue Exception` frames (to close the value, print the run names, raise again); a panic in
#           the binding or the core (a bug) must fail that claim's example, never pass it nor end the run.
# Fails if: magnus doesn't guard the export, so the process aborts (probe perturbed unguarded, as t06:
#           PATH_GOES_ON's assertion); magnus swallows the panic (probe perturbed, as t07: the factory and the
#           clause return, PATH_FAILS' assertion); magnus raises an ordinary RuntimeError, which nmax's frames
#           rescue (probe perturbed: the clause's run errors, so the example fails with Nmax::Red, PATH_FAILS'
#           assertion, and its value is closed, SKIPS_RESCUE's assertion).
#           Each clause asserts each setup.
#           Seen, not a world: perturbing nmax's rescue frames (reading `fatal` as a run error; swallowing it in
#           `fast`) changes nothing here, since those frames never see it.
# Control:  PATH_GOES_ON: the next example passed in the same run; SKIPS_RESCUE: the judge claim's runs closed
#           their value in the same run; the webmock run's strict mode hook was installed (asserted).
RSpec.describe "a binding panic inside the generated nmax_fast example" do
  before(:context) do
    probe = PanicProbe.build!
    plain = <<~RUBY
      require "nmax/rspec"
      require ENV.fetch("NMAX_PANIC_PROBE")
      PANIC_JUDGE = [false]
      Nmax::Native.singleton_class.prepend(Module.new do
        def judge(*args)
          if PANIC_JUDGE[0]
            PANIC_JUDGE[0] = false
            NmaxPanicProbe.panic_with("judge boom")
          end
          super
        end
      end)
    RUBY
    spec = <<~RUBY
      module Toy
        Closer = Struct.new(:value, :mark) do
          def close = File.write(mark, "")
        end
        GEO = Nmax.subject(about: "toy:geo", real: -> { Closer.new(1, "r") }, unreachable: -> { Closer.new(0, "u") })
        CLAUSE = Nmax.stand_in(GEO, :clause) { Closer.new(1, "clause.closed") }
        JUDGE = Nmax.stand_in(GEO, :judge) { Closer.new(1, "judge.closed") }
        ZERO = Nmax.stand_in(GEO, :zero) { Closer.new(0, "zero.closed") }
        BOOM = Nmax.stand_in(GEO, :boom) { NmaxPanicProbe.panic_with("factory boom") }
        COMMON = { statement: "s", scope: "a toy", version: :any, control: :none, fails_if: [ZERO] }.freeze
      end
      Nmax.claim(Toy::GEO, :factory_panics, **Toy::COMMON, faithful: [Toy::BOOM]) do |g, t|
        t.asserting { expect(g.value).to eq(1) }
      end
      Nmax.claim(Toy::GEO, :clause_panics, **Toy::COMMON, faithful: [Toy::CLAUSE]) do |g, t|
        t.asserting do
          NmaxPanicProbe.panic_with("clause boom") if g.value == 1
          expect(g.value).to eq(1)
        end
      end
      Nmax.claim(Toy::GEO, :judge_panics, **Toy::COMMON, faithful: [Toy::JUDGE]) do |g, t|
        PANIC_JUDGE[0] = true
        t.asserting { expect(g.value).to eq(1) }
      end
      RSpec.describe("g") { it("runs after") { nil } }
    RUBY
    webmock = "require \"webmock/rspec\"\n#{plain}" \
              "RSpec.configure { |c| c.before(:suite) { File.write(\"hooked\", " \
              "WebMock::StubRegistry.ancestors.include?(Nmax::Strict::Hook).to_s) } }\n"
    vars = { "NMAX_PANIC_PROBE" => probe, "RUST_BACKTRACE" => "0" }
    @runs = { plain: plain, webmock: webmock }.transform_values do |helper|
      files = { ".rspec" => "--require spec_helper\n", "spec/spec_helper.rb" => helper, "spec/a_spec.rb" => spec }
      ChildRSpec.project(files) do |dir|
        run = ChildRSpec.rspec(dir, "--order", "defined", listing: true, env: vars)
        closed = %w[clause judge].to_h { |mark| [mark, File.exist?(File.join(dir, "#{mark}.closed"))] }
        hooked = File.join(dir, "hooked")
        { run: run, closed: closed, hooked: File.exist?(hooked) ? File.read(hooked) : nil }
      end
    end
  end

  def outcomes(setup)
    @runs[setup][:run].examples&.map do |e|
      [e["full_description"], e["status"], e.dig("exception", "class"), e.dig("exception", "message")]
    end
  end

  def stderr(setup)
    "#{setup} stderr: #{@runs[setup][:run].err}"
  end

  %i[plain webmock].each do |setup|
    it "fails the claim's example with fatal and the panic's message, from a factory, a clause or judge, #{setup} " \
       "(PATH_FAILS)" do
      expect(outcomes(setup)&.first(3)).to eq([["factory_panics nmax_fast", "failed", "fatal", "factory boom"],
                                               ["clause_panics nmax_fast", "failed", "fatal", "clause boom"],
                                               ["judge_panics nmax_fast", "failed", "fatal", "judge boom"]]),
                                           stderr(setup)
    end

    it "runs the next example, and exits 1, #{setup} (PATH_GOES_ON)" do
      status = @runs[setup][:run].status
      expect([status.termsig, status.exitstatus]).to eq([nil, 1]), stderr(setup)
      expect(outcomes(setup)&.last).to eq(["g runs after", "passed", nil, nil])
    end

    it "skips nmax's rescue frames, so the panicking run's value isn't closed, though others are, #{setup} " \
       "(SKIPS_RESCUE)" do
      expect(@runs[setup][:closed]).to eq("clause" => false, "judge" => true)
    end
  end

  it "installs strict mode in the webmock setup" do
    expect(@runs[:webmock][:hooked]).to eq("true"), stderr(:webmock)
  end
end
