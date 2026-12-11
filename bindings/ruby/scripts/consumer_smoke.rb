# frozen_string_literal: true

# The consumer smoke: techycorp-nmax installed from a local .gem file
# (--gem, with rspec installed offline from nmax's own bundle cache) in a
# throwaway consumer, then used there. The consumer has its own HOME,
# GEM_HOME (GEM_PATH holding it alone) and Bundler dirs, and runs this Ruby
# with its own Bundler; every child gets that environment alone, so nothing
# of this process's (a Bundler) leaks in. Then:
#   1. `require "nmax"` loads the installed gem: Nmax::Native.version is the
#      gem's version, and the bundle loaded is under the consumer's GEM_HOME;
#   2. a fast claim with a stand-in (the README's toy geocoder) passes its
#      nmax_fast, and its red twin (a wrong world that passes) fails with
#      Nmax::Red;
#   3. nmax-ratchet counts the consumer's 0 assumptions;
#   4. nmax-real-guard passes a claim whose real tier asks a spawned local
#      server (spec/support/raw_server.rb), whose log shows the request;
#   5. nmax-real-guard passes a source claim's real tier, tokio's quotes
#      fetched from GitHub at a pinned commit (the shipped gem fetches over
#      https only, so a source claim can't reach a local server).
# Prints "consumer-smoke: ok: ..." per check; the first failure prints
# "consumer-smoke: FAILED: ..." with the child's output and exits 1.
#
# Usage: ruby bindings/ruby/scripts/consumer_smoke.rb --gem FILE [--rspec-gems DIR]

require "optparse"
require "tmpdir"
require_relative "consumer_smoke/setup"
require_relative "consumer_smoke/files"
require_relative "consumer_smoke/checks"
require_relative "../spec/support/raw_server"

module ConsumerSmoke
  module_function

  def options(argv)
    opts = { rspec_gems: File.join(RB, "tmp", "bundle", "ruby", RbConfig::CONFIG["ruby_version"], "cache") }
    OptionParser.new do |o|
      o.on("--gem FILE") { |f| opts[:gem] = File.expand_path(f) }
      o.on("--rspec-gems DIR") { |d| opts[:rspec_gems] = File.expand_path(d) }
    end.parse!(argv)
    fail!("give --gem FILE") if opts[:gem].nil?
    opts
  end

  def install(dir, vars, opts)
    Setup.local(dir, vars, opts[:gem], opts[:rspec_gems])
  end

  def checks(dir, vars, version)
    app = File.join(dir, "app")
    Files.write(app)
    Checks.load(vars, app, File.join(dir, "gemhome"), version)
    Checks.fast(vars, app)
    Checks.ratchet(vars, app)
    server = RawServer.start({ "/status" => { status: 200, type: "text/plain", body: "up" } })
    begin
      Checks.guard(vars, app, server)
    ensure
      server.stop
    end
    Checks.source(vars, app)
  end

  def main(argv)
    opts = options(argv)
    Dir.mktmpdir("nmax-consumer-") do |dir|
      dir = File.realpath(dir)
      Setup.dirs(dir)
      vars = Setup.vars(dir)
      version = install(dir, vars, opts)
      token = Token.forget
      checks(dir, vars, version)
      Token.scan!(dir, token) if token
      puts "consumer-smoke: all checks passed for techycorp-nmax #{version}"
    end
  end
end

ConsumerSmoke.main(ARGV) if $PROGRAM_NAME == __FILE__
