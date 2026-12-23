# frozen_string_literal: true

# Compiles the extension for the running Ruby (`bundle exec rake compile`)
# with the gem version and the source commit compiled in, then writes
# lib/nmax/build.json recording the same, this Ruby's minor as its one ABI and
# the platform (GemBuild.build_record; TS's scripts/build-addon.mjs). A dirty tree's commit ends in "-dirty".
# NMAX_COMMIT, when set, replaces the commit: scripts/build-gem.rb sets it to
# the commit it read once (with "-dirty" on a dirty tree, unless NMAX_COMMIT
# was set for it), so each Ruby's bundle records the same one.
# Run from anywhere: `mise exec -- ruby bindings/ruby/scripts/compile.rb`.

require "json"
require "open3"
require_relative "../lib/nmax/version"
require_relative "gem_build"
require_relative "../ext/nmax/remap_env"

rb = File.expand_path("..", __dir__)

# Checked here as well as in extconf.rb: rake doesn't rerun extconf for a configured build.
remap_problems = RemapEnv.problems(ENV.to_h)
abort "compile: #{remap_problems.join('; ')}" unless remap_problems.empty?

def git(rb, *args)
  out, status = Open3.capture2("git", *args, chdir: rb)
  abort "compile: git #{args.join(' ')} failed" unless status.success?
  out.strip
end

commit = ENV.fetch("NMAX_COMMIT") do
  git(rb, "rev-parse", "HEAD") + (git(rb, "status", "--porcelain").empty? ? "" : "-dirty")
end
minor = RUBY_VERSION[/\A\d+\.\d+/]
# Both raise on a platform nmax doesn't build for, before compiling, so no record is written.
name = GemBuild.bundle_name(RUBY_PLATFORM)
build = GemBuild.build_record(commit: commit, abis: [minor])
env = { "NMAX_PACKAGE_VERSION" => Nmax::VERSION, "NMAX_COMMIT" => commit }
pid = Process.spawn(env, "bundle", "exec", "rake", "compile", chdir: rb)
Process.wait(pid)
abort "compile: rake compile failed" unless Process.last_status.success?

File.write(File.join(rb, "lib", "nmax", "build.json"), "#{JSON.pretty_generate(build)}\n")
warn "compile: lib/nmax/#{name} #{Nmax::VERSION} #{commit} (Ruby #{RUBY_VERSION})"
