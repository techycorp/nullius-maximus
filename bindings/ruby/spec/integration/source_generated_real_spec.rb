# frozen_string_literal: true

require "socket"
require "tmpdir"
require_relative "../support/child_rspec"

# A source claim's generated `nmax_real` (RB9; TS T7's
# source-generated-real.test.ts), in child rspec runs with NMAX_REAL=1 on
# fixture projects in no git repository, loading the shipped bundle
# (production fetching: https only). The source's URL is a local port whose
# server, in this process, drops each connection, so the real tier's fetch
# fails without leaving the machine; the fast tier (URL rules and git only)
# never fetches. Also: a hook's skip of a source claim's example fails the
# run, as it does a claim's.
RSpec.describe "a source claim's generated examples" do
  git_env = { "GIT_CONFIG_GLOBAL" => "/dev/null", "GIT_CONFIG_NOSYSTEM" => "1",
              "GIT_CEILING_DIRECTORIES" => File.realpath(Dir.tmpdir), "NMAX_REAL" => "1" }
  header = "the docs say so\n  scope: a fixture\n  version: any"
  base = { ".rspec" => "--require spec_helper\n", "spec/spec_helper.rb" => "require \"nmax/rspec\"\n" }
  define_method(:base) { base }

  def source(url)
    "Nmax.source(:docs_say_so, about: \"toy:docs\", statement: \"the docs say so\", scope: \"a fixture\", " \
      "version: :any, sources: [{ url: \"#{url}\", quote: \"the words\" }])\n"
  end

  define_method(:run) do |files|
    ChildRSpec.project(base.merge(files)) { |dir| ChildRSpec.rspec(dir, listing: true, env: git_env) }
  end

  # A port on 127.0.0.1 whose connections are closed as soon as accepted.
  def dropping
    server = TCPServer.new("127.0.0.1", 0)
    thread = Thread.new do
      loop { server.accept.close }
    rescue IOError, SystemCallError
      nil
    end
    yield server.addr[1]
  ensure
    server&.close
    thread&.join
  end

  def outcomes(run)
    run.examples&.to_h { |e| [e["full_description"], [e["status"], e.dig("exception", "class").to_s]] }
  end

  def message(run, name)
    run.examples&.find { |e| e["full_description"] == name }&.dig("exception", "message").to_s
  end

  it "runs the real tier: a fetch that fails is red with the header, and the block shows it on stderr" do
    dropping do |port|
      result = run("spec/s_spec.rb" => source("https://127.0.0.1:#{port}/docs"))
      expect(outcomes(result)).to eq("docs_say_so nmax_fast" => ["passed", ""],
                                     "docs_say_so nmax_real" => ["failed", "Nmax::Red"]), result.out + result.err
      expect(message(result, "docs_say_so nmax_real")).to start_with("#{header}\nthe claim's evidence doesn't hold:")
      expect(result.err).to match(
        %r{\n  source 1: https://127\.0\.0\.1:#{port}/docs\n    quote: "the words"\n    fetch failed at https://127\.0\.0\.1:#{port}/docs: }
      )
    end
  end

  # A green real tier needs a page holding the quote, which the shipped
  # bundle (https only, real certificates) can't fetch from this machine, so
  # the fixture stands its own Nmax::Native.source_real in (our code, not a
  # subject): what's under test is the generated example's printing.
  it "prints the block on stderr when the real tier is green" do
    stand_in = "Nmax::Native.define_singleton_method(:source_real) { |_claim, _dir| " \
               "{ green: true, failure: nil, block: \"nmax: docs_say_so: the stand-in's block\" } }\n"
    result = dropping do |port|
      run("spec/spec_helper.rb" => "require \"nmax/rspec\"\n#{stand_in}",
          "spec/s_spec.rb" => source("https://127.0.0.1:#{port}/docs"))
    end
    expect(outcomes(result)&.fetch("docs_say_so nmax_real", nil)).to eq(["passed", ""]), result.out + result.err
    expect(result.err.lines.map(&:chomp)).to include("nmax: docs_say_so: the stand-in's block")
  end

  %i[source_fast source_real].each do |tier|
    name = "docs_say_so nmax_#{tier.to_s.delete_prefix('source_')}"

    # The other tier runs too, its fetch against the dropping port.
    it "fails #{name} when a before hook calls skip, and the run when an around hook does" do
      hooked = lambda do |hook|
        dropping do |port|
          run("spec/spec_helper.rb" => "require \"nmax/rspec\"\nRSpec.configure { |c| #{hook} }\n",
              "spec/s_spec.rb" => source("https://127.0.0.1:#{port}/docs"))
        end
      end
      before = hooked["c.before(nmax: :#{tier}) { skip(\"later\") }"]
      expect(outcomes(before)&.fetch(name, nil)).to eq(["failed", "Nmax::Error"]), before.out + before.err
      expect(message(before, name)).to start_with("nmax: #{name} was skipped by a hook (\"later\"), so its claim " \
                                                  "never ran")
      around = hooked["c.around(nmax: :#{tier}) { |_ex| skip(\"later\") }"]
      expect(around.success?).to be(false)
      expect(around.out).to include("nmax: #{name} was skipped by a hook (\"later\"), so its claim never ran")
    end
  end
end
