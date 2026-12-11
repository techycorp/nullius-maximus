# frozen_string_literal: true

require "fileutils"
require_relative "../support/child_rspec"

# Strict mode's inventory of webmock (RB8's review, S2; PY8's inventory of
# `responses`): when strict mode hooks webmock, the names it hooks, reads
# and calls must be the ones it knows from webmock 3.42.0, and the stub
# entry points no more than those, else it refuses, naming the version and
# each name. The red worlds are edited copies of webmock 3.42.0, put first
# on the child's load path (an upgrade that moves or adds an entry point);
# the control is the real 3.42.0 in the same setup.
RSpec.describe "strict mode's inventory of webmock" do
  gem_lib = File.join(Gem.loaded_specs.fetch("webmock").full_gem_path, "lib")
  spec = <<~RUBY
    RSpec.describe("g") do
      it("stubs in a stand-in") { expect(STUBBING.make).to eq(:made) }
      it("stubs outside a factory") { stub_request(:get, "http://x.test/") }
    end
  RUBY
  helper = <<~RUBY
    copy = File.expand_path("../webmock_copy", __dir__)
    $LOAD_PATH.unshift(copy) if File.directory?(copy)
    require "webmock/rspec"
    require "nmax/rspec"
    S = Nmax.subject(about: "toy:geo", real: -> { 1 }, unreachable: -> { 0 })
    STUBBING = Nmax.stand_in(S, :stubbing) do
      WebMock::API.stub_request(:get, "http://x.test/")
      :made
    end
  RUBY

  # Runs the fixture with webmock's lib copied and edited by `edits` ([file, old, new]), or the real webmock.
  define_method(:run_with) do |edits|
    ChildRSpec.project(".rspec" => "--require spec_helper\n", "spec/spec_helper.rb" => helper,
                       "spec/a_spec.rb" => spec) do |dir|
      unless edits.empty?
        copy = File.join(dir, "webmock_copy")
        FileUtils.cp_r("#{gem_lib}/.", copy)
        edits.each do |file, old, new|
          path = File.join(copy, file)
          text = File.read(path)
          raise "#{file}: #{old.inspect} occurs #{text.scan(old).length} times" unless text.scan(old).length == 1

          File.write(path, text.sub(old, new))
        end
      end
      ChildRSpec.rspec(dir, listing: true)
    end
  end

  refusal = "nmax: strict mode can't hook webmock 3.42.0: %s; strict mode knows webmock 3.42.0's stub entry points " \
            "and the internals it reads, and a name missing, added or changed could let a stub bypass it (use " \
            "webmock 3.42.0, or an nmax that knows this version)"

  it "refuses a webmock lacking an entry point it knows, naming it" do
    run = run_with([["webmock/webmock.rb", "def self.globally_stub_request", "def self.globally_stub_request_gone"]])
    expect(run.status.exitstatus).to eq(1)
    expect(run.out + run.err).to include(format(refusal, "WebMock has no globally_stub_request, and has " \
                                                         "globally_stub_request_gone, which nmax doesn't know"))
  end

  it "refuses a webmock with an entry point it doesn't know, naming it" do
    run = run_with([["webmock/api.rb", "    def a_request(method, uri)",
                     "    def stub_anything(*) = nil\n\n    def a_request(method, uri)"]])
    expect(run.status.exitstatus).to eq(1)
    expect(run.out + run.err).to include(format(refusal, "WebMock::API has stub_anything, which nmax doesn't know"))
  end

  it "refuses a webmock whose hooked method takes other parameters, naming it" do
    run = run_with([["webmock/stub_registry.rb", "def register_request_stub(stub)",
                     "def register_request_stub(stub, at = nil)"]])
    expect(run.status.exitstatus).to eq(1)
    expect(run.out + run.err).to include(format(refusal, "WebMock::StubRegistry#register_request_stub takes " \
                                                         "(stub, at = …), not (stub)"))
  end

  it "refuses a webmock lacking an internal it reads, naming it" do
    run = run_with([["webmock/request_registry.rb", "def executed_requests", "def executed_requests_gone"]])
    expect(run.status.exitstatus).to eq(1)
    expect(run.out + run.err).to include(format(refusal, "WebMock::RequestRegistry has no executed_requests"))
  end

  # VCR's `hook_into :webmock`, configured before strict mode hooks webmock,
  # wraps WebMock.net_connect_allowed? in two names of its own. vcr isn't in
  # the bundle; the stand-in adds the two names the way VCR's webmock hook
  # does (observed in RB8's review, vcr 6.4.1 with webmock 3.42.0,
  # 2026-12-10; not run here).
  it "names VCR, not the version, when the names added are VCR's" do
    vcr = <<~RUBY
      WebMock.singleton_class.class_eval do
        alias_method :net_connect_allowed_without_vcr?, :net_connect_allowed?
        define_method(:net_connect_allowed_with_vcr?) { |*args| net_connect_allowed_without_vcr?(*args) }
        alias_method :net_connect_allowed?, :net_connect_allowed_with_vcr?
      end
    RUBY
    run = run_with([["webmock/rspec.rb", "require 'webmock'\n", "require 'webmock'\n#{vcr}"]])
    expect(run.status.exitstatus).to eq(1)
    expect(run.out + run.err).to include(
      "nmax: strict mode can't hook webmock 3.42.0: VCR is hooked into it (WebMock has " \
      "net_connect_allowed_with_vcr?, net_connect_allowed_without_vcr?, VCR's names); nmax refuses VCR, which " \
      "installs its stubs outside any stand-in's factory"
    )
    expect(run.out + run.err).not_to include("use webmock 3.42.0")
  end

  it "accepts webmock 3.42.0 as installed: a stand-in's stub installs, a stray one is refused (control)" do
    run = run_with([])
    expect(run.examples&.map { |e| [e["status"], e.dig("exception", "class")] })
      .to eq([["passed", nil], ["failed", "Nmax::StrictModeError"]]), run.out + run.err
  end
end
