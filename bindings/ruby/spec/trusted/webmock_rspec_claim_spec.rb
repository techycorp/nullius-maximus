# frozen_string_literal: true

require_relative "../support/child_rspec"
require_relative "../support/local_http"

# What `require "webmock/rspec"` sets up, as strict mode relies on it
# (the archive's ruby-wrapper plan, "Strict mode", "Runs and webmock's
# state"), through a spawned child rspec run on a fixture project: webmock
# 3.42.0, rspec-core 3.13.7, Ruby 3.3.5, Net::HTTP to a local server
# (LocalHTTP). `edit` is the world: nil for webmock/rspec as installed; a
# clause's red sets it (a patch, reverted) to an edit of the installed
# webmock/rspec.rb, copied into the fixture's lib/ ahead of the gem on the
# load path: the stand-in for a release that sets up less.

# Claim:    under `require "webmock/rspec"`, an example's request no stub matches is refused with
#           WebMock::NetConnectNotAllowedError (DISABLED), and a stub one example installs no longer answers in the
#           next, whose `have_requested` counts none of the earlier example's requests (RESET).
# Scope:    real use: a consumer's spec_helper requiring webmock/rspec and nothing else of webmock's, examples in
#           defined order (`--order defined`), so the later examples run after the stubbing one.
# Relied on by: Nmax::Strict, which leaves ordinary examples to webmock/rspec's reset and puts net connect back to
#           webmock's setting after the runs that use the real value.
# Fails if: (DISABLED) webmock/rspec doesn't enable webmock (edit: no `WebMock.enable!`): the request reaches the
#           local server; (RESET) it doesn't reset after each example (edit: no `WebMock.reset!`): the earlier
#           stub still answers and its request is still counted.
# Control:  the stubbing example passes (the stub answered), and each example's status is read from the listing,
#           which must hold all three.
RSpec.describe "webmock/rspec" do
  edit = nil

  installed = lambda do
    require "webmock"
    File.join(Gem.loaded_specs.fetch("webmock").full_gem_path, "lib/webmock/rspec.rb")
  end

  spec = <<~RUBY
    require "net/http"

    RSpec.describe "webmock/rspec" do
      def body(url)
        Net::HTTP.get(URI(url))
      rescue WebMock::NetConnectNotAllowedError
        :refused
      end

      it("stubs") do
        stub_request(:get, "http://nmax.invalid/x").to_return(body: "stubbed")
        expect(body("http://nmax.invalid/x")).to eq("stubbed")
      end

      it("refuses an unstubbed request") { expect(body(ENV.fetch("LOCAL_URL"))).to eq(:refused) }

      it("has dropped the earlier stub") do
        expect(a_request(:get, "http://nmax.invalid/x")).not_to have_been_made
        expect(body("http://nmax.invalid/x")).to eq(:refused)
      end
    end
  RUBY

  before(:context) do
    files = {
      ".rspec" => "-I lib\n--require spec_helper\n--order defined\n",
      "spec/spec_helper.rb" => "require \"webmock/rspec\"\n",
      "spec/webmock_spec.rb" => spec
    }
    if edit
      text = File.read(installed.call)
      raise "the edit's text isn't in webmock/rspec.rb once" unless text.scan(edit).length == 1

      files["lib/webmock/rspec.rb"] = text.sub(edit, "")
    end
    LocalHTTP.serve("real") do |url|
      ChildRSpec.project(files) { |dir| @run = ChildRSpec.rspec(dir, listing: true, env: { "LOCAL_URL" => url }) }
    end
    @status = @run.examples&.to_h { |e| [e["description"], e["status"]] }
  end

  it "ran all three, the stubbing one passing" do
    expect(@status&.keys).to eq(["stubs", "refuses an unstubbed request", "has dropped the earlier stub"]), @run.out
    expect(@status["stubs"]).to eq("passed"), @run.out
  end

  it "refuses a request no stub matches (DISABLED)" do
    expect(@status&.fetch("refuses an unstubbed request", nil)).to eq("passed"), @run.out
  end

  it "drops the earlier example's stub and its requests (RESET)" do
    expect(@status&.fetch("has dropped the earlier stub", nil)).to eq("passed"), @run.out
  end
end
