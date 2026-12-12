# frozen_string_literal: true

require_relative "../support/child_rspec"
require_relative "../support/panic_probe"

# Claim:    a panic raised by magnus with `rb_exc_fatal` inside the generated `nmax_real` example, in the real run's
#           body or in the subject's version probe, fails that example with class `fatal` and the panic's message,
#           with webmock loaded or not (REAL_FAILS); with webmock not loaded, nmax's own `rescue Exception` frames
#           don't see it, so the real value isn't closed (REAL_UNCLOSED); with webmock loaded, strict mode's
#           `ensure` frames lie between the panic and nmax's rescue, which then sees it and closes the real value
#           (WEBMOCK_CLOSES); and rspec goes on, with webmock loaded or not: the next example runs and passes, and
#           rspec exits 1, killed by no signal (REAL_GOES_ON).
# Scope:    the panic probe (spec/fixtures/panic_probe; see panic_claim_spec.rb for how it differs from the
#           extension), called from the real run's body and from the version probe; the runner and `nmax/rspec` as
#           shipped, under NMAX_REAL=1; two setups: spec_helper requiring nmax/rspec alone, and requiring
#           `webmock/rspec` (webmock 3.42.0) before nmax/rspec; rspec-core 3.13.7, Ruby 3.3.5, darwin-arm64
#           (macOS 15), and linux-x64 and linux-arm64 (ubuntu-24.04, glibc 2.39), each world's red below seen on each
#           (Linux in CI run 48912661476, 2026-12-12; the abort world (SIGABRT) there, and in the 2026-12-11 macOS
#           re-run, was the probe built with panic=abort (CARGO_PROFILE_RELEASE_PANIC=abort), not the stand-in named
#           below).
# Relied on by: Nmax::RealTier, which closes the real value in a `rescue Exception` frame when something
#           propagates from the probe or the runs, and the plan's statement (RB4's panic claim, for the real value)
#           that a panic leaves the real value unclosed: a panic in the binding or the core (a bug) must fail that
#           claim's example, never pass it nor end the run, and a real value holding an outside resource is then
#           left open until the process ends.
# Fails if: magnus doesn't guard the export, so the process aborts (probe perturbed to call
#           `std::process::abort`, the SIGABRT an unguarded panic gives: REAL_GOES_ON's assertion); magnus
#           swallows the panic (probe perturbed to return: the body and the probe return, REAL_FAILS' assertion);
#           magnus raises an ordinary RuntimeError, which nmax's frames rescue (probe perturbed: the run errors and
#           the probe fails, so each example fails with Nmax::Red, REAL_FAILS' assertion, and the real values are
#           closed, REAL_UNCLOSED's assertion). REAL_FAILS and REAL_GOES_ON assert each setup.
#           WEBMOCK_CLOSES: `fatal` skips rescue frames even past an `ensure` (strict mode's state and net-connect
#           frames perturbed to restore without `ensure`, the frames that world leaves: the values stay open,
#           WEBMOCK_CLOSES' assertion).
#           Considered, not modelled: a panic in `judge_real`, which nmax calls after the real value's close (that
#           value is closed, by nmax's order, not by magnus); one in `real_skip` between runs, on the same frames as
#           the body's (no input makes the binding panic).
# Control:  REAL_GOES_ON: the next examples passed in the same run; REAL_UNCLOSED: an ordinary claim's real value
#           closed in the same run; WEBMOCK_CLOSES: the webmock run's strict mode hook was installed (asserted).
RSpec.describe "a binding panic inside the generated nmax_real example" do
  before(:context) do
    probe = PanicProbe.build!
    plain = "require \"nmax/rspec\"\nrequire ENV.fetch(\"NMAX_PANIC_PROBE\")\n"
    webmock = "require \"webmock/rspec\"\n#{plain}" \
              "RSpec.configure { |c| c.before(:suite) { File.write(\"hooked\", " \
              "WebMock::StubRegistry.ancestors.include?(Nmax::Strict::Hook).to_s) } }\n"
    spec = <<~RUBY
      module Toy
        Closer = Struct.new(:value, :mark) do
          def close = File.write(mark, "")
        end
        COMMON = { statement: "s", scope: "a toy", version: :any, control: :none }.freeze

        def self.claim(name, probe: nil, &body)
          s = Nmax.subject(about: "toy:\#{name}", real: -> { Closer.new(1, "\#{name}.closed") },
                           unreachable: -> { Closer.new(0, "u") }, **(probe ? { version_probe: probe } : {}))
          Nmax.claim(s, name, **COMMON, faithful: [Nmax.stand_in(s, :"\#{name}_ok") { Closer.new(1, "f") }],
                              fails_if: [Nmax.perturbation(s, :"\#{name}_zero") { |_r| Closer.new(0, "p") }], &body)
        end
      end
      Toy.claim(:body_panics) do |g, t|
        NmaxPanicProbe.panic_with("body boom") if RSpec.current_example.metadata[:nmax] == :real && g.mark != "p"
        t.asserting { expect(g.value).to eq(1) }
      end
      Toy.claim(:probe_panics, probe: ->(_v) { NmaxPanicProbe.panic_with("probe boom") }) do |g, t|
        t.asserting { expect(g.value).to eq(1) }
      end
      Toy.claim(:ordinary) { |g, t| t.asserting { expect(g.value).to eq(1) } }
      RSpec.describe("g") { it("runs after") { nil } }
    RUBY
    vars = { "NMAX_PANIC_PROBE" => probe, "RUST_BACKTRACE" => "0", "NMAX_REAL" => "1" }
    @runs = { plain: plain, webmock: webmock }.transform_values do |helper|
      files = { ".rspec" => "--require spec_helper\n", "spec/spec_helper.rb" => helper, "spec/a_spec.rb" => spec }
      ChildRSpec.project(files) do |dir|
        run = ChildRSpec.rspec(dir, "--order", "defined", "--example", "nmax_real", "--example", "runs after",
                               listing: true, env: vars)
        closed = %w[body_panics probe_panics ordinary].to_h { |n| [n, File.exist?(File.join(dir, "#{n}.closed"))] }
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
    it "fails the claim's example with fatal and the panic's message, from the body or the probe, #{setup} " \
       "(REAL_FAILS)" do
      expect(outcomes(setup)&.first(2)).to eq([["body_panics nmax_real", "failed", "fatal", "body boom"],
                                               ["probe_panics nmax_real", "failed", "fatal", "probe boom"]]),
                                           stderr(setup)
    end

    it "runs the next examples, and exits 1, #{setup} (REAL_GOES_ON)" do
      status = @runs[setup][:run].status
      expect([status.termsig, status.exitstatus]).to eq([nil, 1]), stderr(setup)
      expect(outcomes(setup)&.last(2)).to eq([["ordinary nmax_real", "passed", nil, nil],
                                              ["g runs after", "passed", nil, nil]])
    end
  end

  it "skips nmax's rescue frames without webmock, so the real value isn't closed, though an ordinary claim's is " \
     "(REAL_UNCLOSED)" do
    expect(@runs[:plain][:closed]).to eq("body_panics" => false, "probe_panics" => false, "ordinary" => true)
  end

  it "reaches nmax's rescue past strict mode's ensure frames with webmock loaded, so the real value is closed " \
     "(WEBMOCK_CLOSES)" do
    expect(@runs[:webmock][:hooked]).to eq("true"), stderr(:webmock)
    expect(@runs[:webmock][:closed]).to eq("body_panics" => true, "probe_panics" => true, "ordinary" => true)
  end
end
