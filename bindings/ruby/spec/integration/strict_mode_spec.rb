# frozen_string_literal: true

require_relative "../support/child_rspec"
require_relative "../support/local_http"

# Strict mode on webmock (the archive's ruby-wrapper plan, "Strict
# mode", RB8), through spawned child rspec runs on fixture projects whose
# spec_helper requires webmock/rspec and nmax/rspec, as a consumer's does.
# Each refusal is asserted with the core's exact text and the fixture's
# `file:line` (the line marked `# site: <name>`); the positive controls run
# in the same child.
RSpec.describe "strict mode on webmock" do
  helper = "require \"webmock/rspec\"\nrequire \"nmax/rspec\"\nrequire_relative \"geo\"\n"

  geo = <<~RUBY
    require "net/http"

    module Geo
      URL = "http://geo.test/v1"
      SUBJECT = Nmax.subject(about: "geo:test", real: -> { ENV.fetch("LOCAL_URL") },
                             unreachable: -> { "http://geo.invalid/" })
      STUBBED = Nmax.stand_in(SUBJECT, :stubbed) do
        WebMock::API.stub_request(:get, URL).to_return(body: "stubbed")
        URL
      end
      SILENT = Nmax.stand_in(SUBJECT, :silent) { URL }
      OWN = Nmax.own_stand_in(:own) do
        WebMock::API.stub_request(:get, URL).to_return(body: "own")
        URL
      end
      THREADED = Nmax.stand_in(SUBJECT, :threaded) do
        Thread.new do
          Thread.current.report_on_exception = false
          WebMock::API.stub_request(:get, URL) # site: thread
        end.join
        URL
      end
      Closer = Struct.new(:closed) do
        def close = self.closed = true
      end
      CLOSER = Nmax.own_stand_in(:closer) { Closer.new(false) }
      FIBERED = Nmax.stand_in(SUBJECT, :fibered) do
        Fiber.new { WebMock::API.stub_request(:get, URL) }.resume # site: fiber
        URL
      end

      def self.get(url)
        Net::HTTP.get(URI(url))
      rescue WebMock::NetConnectNotAllowedError
        :refused
      end
    end
  RUBY

  ordinary = <<~RUBY
    RSpec.describe "strict" do
      it("stray stub_request") { stub_request(:get, Geo::URL) } # site: stray
      it("WebMock::API.stub_request") { WebMock::API.stub_request(:get, Geo::URL) } # site: api
      it("globally_stub_request") { WebMock.globally_stub_request { |_r| nil } } # site: global
      it("a thread the factory starts") { Geo::THREADED.make }
      it("a fiber the factory starts") { Geo::FIBERED.make }

      it("a stub right after make") do
        Geo::STUBBED.make
        stub_request(:get, "http://geo.test/other") # site: after_make
      end

      it("a rescued refusal") do
        stub_request(:get, Geo::URL) # site: rescued
      rescue Nmax::StrictModeError
        nil
      end

      it("a rescued refusal, then skip") do
        begin
          stub_request(:get, Geo::URL) # site: then_skip
        rescue Nmax::StrictModeError
          nil
        end
        skip("later")
      end

      it("pending, then a refusal") do
        pending("expected to fail")
        stub_request(:get, Geo::URL) # site: pending
      end

      context("with a stub in a before hook") do
        before { stub_request(:get, Geo::URL) } # site: before_hook

        it("runs after it") { nil }
      end

      it("a stand-in's make") { expect(Geo.get(Geo::STUBBED.make)).to eq("stubbed") }
      it("an own-code stand-in's make") { expect(Geo.get(Geo::OWN.make)).to eq("own") }
      it("make's block form") { Geo::STUBBED.make { |url| expect(Geo.get(url)).to eq("stubbed") } }

      it("make's block form closes the value after the block") do
        value = Geo::CLOSER.make { |v| v.tap { expect(v.closed).to be(false) } }
        expect(value.closed).to be(true)
      end
    end
  RUBY

  claims = <<~RUBY
    module Claims
      BODY = proc do |url, t|
        got = Geo.get(url)
        t.asserting { expect(got).not_to eq(:refused) }
      end
      SCOPE = "a fixture"

      Nmax.claim(Geo::SUBJECT, :answered, statement: "a GET is answered", scope: SCOPE, version: :any,
                                          control: :none, faithful: [Geo::STUBBED], fails_if: [Geo::SILENT], &BODY)

      STUBBING = Nmax.perturbation(Geo::SUBJECT, :stubbing) do |_real|
        WebMock::API.stub_request(:get, Geo::URL) # site: perturbation
        Geo::URL
      end
      Nmax.claim(Geo::SUBJECT, :perturbed, statement: "a GET is answered", scope: SCOPE, version: :any,
                                           control: :none, faithful: [Geo::STUBBED],
                                           fails_if: [Geo::SILENT, STUBBING], &BODY)

      TIMING_OUT = Nmax.subject(about: "geo:times-out", real: -> { ENV.fetch("LOCAL_URL") },
                                unreachable: lambda {
                                  WebMock::API.stub_request(:get, Geo::URL).to_timeout
                                  Geo::URL
                                })
      ANSWERS = Nmax.stand_in(TIMING_OUT, :answers) do
        WebMock::API.stub_request(:get, Geo::URL).to_return(body: "ok")
        Geo::URL
      end
      UNANSWERED = Nmax.stand_in(TIMING_OUT, :unanswered) { Geo::URL }
      Nmax.claim(TIMING_OUT, :unreachable_stubs, statement: "a GET is answered", scope: SCOPE, version: :any,
                                                 control: :none, faithful: [ANSWERS], fails_if: [UNANSWERED], &BODY)

      RSpec.describe("after the real tier") do
        it("refuses a real connection again") { expect(Geo.get(ENV.fetch("LOCAL_URL"))).to eq(:refused) }
      end
    end
  RUBY

  define_method(:refusal) do |site|
    "nmax: strict mode refused a webmock stub registered at #{site}, outside a stand-in's factory: install it in " \
      "a stand-in's factory (`Nmax.stand_in`), or an own-code stand-in's (`Nmax.own_stand_in`) for our own code"
  end

  # `file:line` of the line in `text` marked `# site: <name>`.
  def site(file, text, name)
    lines = text.lines.each_index.select { |i| text.lines[i].include?("# site: #{name}\n") }
    raise "no single site #{name} in #{file}" unless lines.length == 1

    "#{file}:#{lines.first + 1}"
  end

  def project(files, *args, env: {})
    ChildRSpec.project({ ".rspec" => "--require spec_helper\n" }.merge(files)) do |dir|
      ChildRSpec.rspec(dir, *args, listing: true, env: env)
    end
  end

  # [status, message] of the example named `name`.
  def outcome(run, name)
    e = run.examples&.find { |x| x["full_description"] == name }
    e && [e["status"], e.dig("exception", "message").to_s]
  end

  describe "in ordinary examples" do
    before(:context) do
      @geo = geo
      @spec = ordinary
      @run = project({ "spec/spec_helper.rb" => helper, "spec/geo.rb" => geo, "spec/ordinary_spec.rb" => ordinary })
    end

    def at(name) = site("spec/ordinary_spec.rb", @spec, name)

    {
      "stray stub_request" => "stray", "WebMock::API.stub_request" => "api",
      "globally_stub_request" => "global", "a stub right after make" => "after_make",
      "with a stub in a before hook runs after it" => "before_hook"
    }.each do |name, marker|
      it "refuses #{name}, naming its line" do
        expect(outcome(@run, "strict #{name}")).to eq(["failed", refusal(at(marker))]), @run.out + @run.err
      end
    end

    { "thread" => "a thread the factory starts", "fiber" => "a fiber the factory starts" }.each do |marker, name|
      it "refuses a stub from #{name}" do
        expect(outcome(@run, "strict #{name}"))
          .to eq(["failed", refusal(site("spec/geo.rb", @geo, marker))]), @run.out + @run.err
      end
    end

    { "a rescued refusal" => "rescued", "a rescued refusal, then skip" => "then_skip",
      "pending, then a refusal" => "pending" }.each do |name, marker|
      it "fails #{name}, naming the refusal" do
        status, message = outcome(@run, "strict #{name}")
        expect(status).to eq("failed"), @run.out + @run.err
        expect(message).to include(
          "nmax: strict mode refused a webmock stub during this example, and something rescued the refusal (the " \
          "example, a hook or a claim's run), or a thread it started was refused; the example fails all the same, " \
          "whatever it did after (a skip or pending too):\n  #{refusal(at(marker))}"
        )
      end
    end

    ["a stand-in's make", "an own-code stand-in's make", "make's block form",
     "make's block form closes the value after the block"].each do |name|
      it "passes #{name}: a factory's stub answers, a value is closed (control)" do
        expect(outcome(@run, "strict #{name}")).to eq(["passed", ""]), @run.out + @run.err
      end
    end
  end

  describe "in claims' runs" do
    before(:context) do
      @spec = claims
      LocalHTTP.serve("real") do |url|
        @run = project({ "spec/spec_helper.rb" => helper, "spec/geo.rb" => geo, "spec/claims_spec.rb" => claims },
                       "--order", "defined", env: { "NMAX_REAL" => "1", "LOCAL_URL" => url })
      end
    end

    it "runs a claim whose faithful stand-in stubs, both tiers, the real one over a real connection (control)" do
      expect([outcome(@run, "answered nmax_fast"), outcome(@run, "answered nmax_real")])
        .to eq([["passed", ""], ["passed", ""]]), @run.out + @run.err
    end

    it "lets the subject's unreachable install stubs (control)" do
      expect(outcome(@run, "unreachable_stubs nmax_fast")).to eq(["passed", ""]), @run.out + @run.err
    end

    it "refuses a stub from a perturbation's factory" do
      status, message = outcome(@run, "perturbed nmax_real")
      expect(status).to eq("failed")
      expect(message).to include(refusal(site("spec/claims_spec.rb", @spec, "perturbation")))
    end

    it "puts webmock's net connect setting back after the real tier" do
      expect(outcome(@run, "after the real tier refuses a real connection again"))
        .to eq(["passed", ""]), @run.out + @run.err
    end
  end

  describe "outside examples" do
    outside = <<~RUBY
      RSpec.describe "outside" do
        before(:context) do
          WebMock::API.stub_request(:get, "http://geo.test/context") # site: context
        rescue Nmax::StrictModeError
          nil
        end

        it("passes") { nil }
      end
    RUBY

    heading = "nmax: strict mode refused webmock stubs outside any example (in a group's hook, an `around` hook " \
              "after the example ran, an `after` hook that runs after nmax's, or on a thread an example started):"

    it "fails the run for a refusal in a group's hook, rescued" do
      run = project({ "spec/spec_helper.rb" => helper, "spec/geo.rb" => geo, "spec/outside_spec.rb" => outside })
      expect(run.examples&.map { |e| e["status"] }).to eq(["passed"])
      expect(run.success?).to be(false)
      lines = run.out.lines.map(&:strip)
      at = lines.index(heading)
      expect(at).not_to be_nil, run.out
      expect(lines[at + 1]).to eq(refusal(site("spec/outside_spec.rb", outside, "context")))
    end

    late = <<~RUBY
      RSpec.configure do |c|
        c.around(:example) do |ex|
          ex.run
          begin
            WebMock::API.stub_request(:get, "http://geo.test/around") # site: around
          rescue Nmax::StrictModeError
            nil
          end
        end
        c.append_after(:example) do
          WebMock::API.stub_request(:get, "http://geo.test/after") # site: after
        rescue Nmax::StrictModeError
          nil
        end
      end
      RSpec.describe("late") { it("passes") { nil } }
    RUBY

    it "fails the run for a refusal in an around hook after the example, or an after hook after nmax's, rescued" do
      run = project({ "spec/spec_helper.rb" => helper, "spec/geo.rb" => geo, "spec/late_spec.rb" => late })
      expect(run.examples&.map { |e| e["status"] }).to eq(["passed"])
      expect(run.success?).to be(false)
      lines = run.out.lines.map(&:strip)
      at = lines.index(heading)
      expect(at).not_to be_nil, run.out
      expect(lines[at + 1, 2]).to eq([refusal(site("spec/late_spec.rb", late, "after")),
                                      refusal(site("spec/late_spec.rb", late, "around"))])
    end
  end

  describe "at load time" do
    load_spec = "WebMock::API.stub_request(:get, \"http://geo.test/load\") # site: load\n" \
                "RSpec.describe(\"g\") { it(\"x\") { nil } }\n"

    it "refuses a stub a spec file installs while it loads, webmock loaded first" do
      run = project({ "spec/spec_helper.rb" => "require \"webmock/rspec\"\nrequire \"nmax/rspec\"\n",
                      "spec/load_spec.rb" => load_spec })
      expect(run.success?).to be(false)
      expect(run.out).to include(refusal(site("spec/load_spec.rb", load_spec, "load")))
      expect(run.examples&.map { |e| e["status"] }).to eq([])
    end

    it "refuses the run when a stub was installed while files loaded, nmax/rspec loaded first" do
      run = project({ "spec/spec_helper.rb" => "require \"nmax/rspec\"\nrequire \"webmock/rspec\"\n",
                      "spec/load_spec.rb" => load_spec })
      expect(run.success?).to be(false)
      expect(run.out).to include(
        "nmax: strict mode found 1 webmock request stub and 0 global stubs already installed when the run " \
        "started, outside any stand-in's factory: a file installs them while it loads (or a library such as VCR " \
        "does); install them in a stand-in's factory (`Nmax.stand_in`), or an own-code stand-in's " \
        "(`Nmax.own_stand_in`) for our own code"
      )
      expect(run.examples&.map { |e| e["status"] }).to eq([])
    end
  end

  describe "with webmock first loaded inside an example" do
    lazy = <<~RUBY
      RSpec.describe "lazy" do
        it("loads webmock") do
          require "webmock"
          WebMock::API.stub_request(:get, "http://geo.test/lazy")
        end

        it("stubs later") { WebMock::API.stub_request(:get, "http://geo.test/lazy") } # site: lazy
      end
    RUBY

    before(:context) do
      @run = project({ "spec/spec_helper.rb" => "require \"nmax/rspec\"\n", "spec/lazy_spec.rb" => lazy },
                     "--order", "defined")
    end

    it "fails the example during which webmock was first loaded" do
      expect(outcome(@run, "lazy loads webmock")).to eq(
        ["failed", "nmax: webmock was first loaded during this example, after strict mode's check, so the stubs " \
                   "it installed weren't checked; require webmock (or webmock/rspec) in spec_helper, before any " \
                   "example runs"]
      ), @run.out + @run.err
    end

    it "hooks webmock from the next example on" do
      expect(outcome(@run, "lazy stubs later"))
        .to eq(["failed", refusal(site("spec/lazy_spec.rb", lazy, "lazy"))]), @run.out + @run.err
    end
  end

  describe "the canary" do
    request_bypass = <<~RUBY
      module WebMock
        module API
          def stub_request(method, uri)
            WebMock::StubRegistry.instance.request_stubs.insert(0, WebMock::RequestStub.new(method, uri)).first
          end
        end
      end
    RUBY
    global_bypass = <<~RUBY
      module WebMock
        def self.globally_stub_request(order = :before_local_stubs, &)
          WebMock::StubRegistry.instance.global_stubs[order] << WebMock::RequestStub.new(:any, /.*/)
        end
      end
    RUBY
    raising = <<~RUBY
      module WebMock
        module API
          def stub_request(_method, _uri) = raise(ArgumentError, "moved")
        end
      end
    RUBY
    worlds = {
      "stub_request writes the registry itself" => [request_bypass, "WebMock::API.stub_request bypassed it"],
      "globally_stub_request writes the registry itself" =>
        [global_bypass, "WebMock.globally_stub_request bypassed it"],
      "stub_request raises something else" =>
        [raising, "WebMock::API.stub_request raised ArgumentError: moved outside a factory, not strict mode's refusal"]
    }
    stray = "RSpec.describe(\"g\") { it(\"x\") { nil } }\n"

    worlds.each do |world, (code, why)|
      it "refuses the run when #{world}, and leaves no stub behind" do
        with_world = "require \"webmock/rspec\"\nrequire \"nmax/rspec\"\n#{code}" \
                     "RSpec.configure { |c| c.after(:suite) { puts \"held: \#{WebMock::StubRegistry.instance." \
                     "request_stubs.length + WebMock::StubRegistry.instance.global_stubs.values.sum(&:length)}\" } }\n"
        run = project({ "spec/spec_helper.rb" => with_world, "spec/stray_spec.rb" => stray })
        expect(run.success?).to be(false)
        expect(run.out).to include("nmax: strict mode can't hook webmock 3.42.0: #{why}")
        expect(run.examples&.map { |e| e["status"] }).to eq([])
        expect(run.out).to include("held: 0")
      end
    end
  end
end
