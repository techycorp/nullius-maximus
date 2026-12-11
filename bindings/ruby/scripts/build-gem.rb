# frozen_string_literal: true

# Builds the gem (the archive's ruby-wrapper plan, "Packaging";
# Decision 47), natively on this Mac: for each Ruby in ruby-abis.txt (or
# --abis), a frozen `bundle install` and scripts/compile.rb under that Ruby
# through mise, with one commit compiled into every bundle; each bundle
# checked (system libraries only, minos at or below
# MACOSX_DEPLOYMENT_TARGET) and staged as lib/nmax/<minor>/<bundle> (the
# name by Nmax::Platform); build.json { version, commit, abis, platform }; then one gem, platform ruby, into
# --out (default bindings/ruby/pkg), its listing checked against gem-files.txt and its
# platform exactly. The gem is built before anything could be pushed (lesson
# 17); this script pushes nothing. The local build's files
# (lib/nmax/<bundle> and build.json) are left as they were: restored if
# they existed, removed if they didn't.
#
# Each Ruby runs its own highest installed Bundler, pinned with
# BUNDLER_VERSION, so no Bundler switches versions or installs another; the
# lint group (rubocop, whose prism needs Ruby 3.3) is left out.
#
# Usage: mise exec -- ruby bindings/ruby/scripts/build-gem.rb [--abis 3.3.5,3.4.8] [--out DIR]

require "English"
require "fileutils"
require "json"
require "open3"
require "optparse"
require "tmpdir"
require_relative "gem_build"
require_relative "../lib/nmax/version"

module BuildGem
  RB = File.expand_path("..", __dir__)
  DEPLOYMENT_TARGET = "11.0"

  module_function

  def fail!(message)
    abort "build-gem: #{message}"
  end

  def run(env, *cmd)
    pid = Process.spawn(env, *cmd, chdir: RB)
    Process.wait(pid)
    fail!("#{cmd.join(' ')} failed (exit #{$CHILD_STATUS.exitstatus})") unless $CHILD_STATUS.success?
  end

  def capture(*cmd)
    out, status = Open3.capture2(*cmd, chdir: RB)
    fail!("#{cmd.join(' ')} failed") unless status.success?
    out.strip
  end

  def commit
    ENV.fetch("NMAX_COMMIT") do
      capture("git", "rev-parse", "HEAD") + (capture("git", "status", "--porcelain").empty? ? "" : "-dirty")
    end
  end

  # The Ruby's own highest installed Bundler.
  def own_bundler(version)
    capture("mise", "exec", "ruby@#{version}", "--", "ruby", "-e",
            'print Gem::Specification.find_all_by_name("bundler").map(&:version).max')
  end

  # Compiles lib/nmax/<bundle> under Ruby `version` with `commit`; returns its minor.
  def compile(version, commit)
    env = { "BUNDLER_VERSION" => own_bundler(version), "BUNDLE_WITHOUT" => "lint", "BUNDLE_FROZEN" => "true",
            "NMAX_COMMIT" => commit }
    warn "build-gem: Ruby #{version}, Bundler #{env['BUNDLER_VERSION']}"
    run(env, "mise", "exec", "ruby@#{version}", "--", "bundle", "install", "--quiet")
    run(env, "mise", "exec", "ruby@#{version}", "--", "ruby", "scripts/compile.rb")
    version[/\A\d+\.\d+/]
  end

  def check_bundle(path)
    problems = GemBuild.bundle_problems(path, DEPLOYMENT_TARGET)
    fail!(problems.join("; ")) unless problems.empty?
    GemBuild.minos(path)
  end

  # Builds the gem from `versions` (full Ruby versions) into `out`; returns its
  # path.
  def build(versions, out, commit: self.commit)
    keeping_local_build do
      Dir.mktmpdir("nmax-gem-stage-") do |stage|
        base = GemBuild.base_spec(RB).dup
        GemBuild.stage(base, RB, stage)
        abis = versions.map { |version| stage_bundle(stage, compile(version, commit)) }
        File.write(File.join(stage, "lib", "nmax", "build.json"),
                   "#{JSON.pretty_generate(GemBuild.build_record(commit: commit, abis: abis))}\n")
        gem = build_gem(base, abis, stage, out, Gem::Platform::RUBY)
        warn "build-gem: #{gem} (#{abis.join(', ')}); #{commit}"
        gem
      end
    end
  end

  # Runs the block, then leaves the local build's files as they were: each put back, or removed if it
  # wasn't there.
  def keeping_local_build(local = File.join(RB, "lib", "nmax"), platform: RUBY_PLATFORM)
    files = [GemBuild.bundle_name(platform), "build.json"]
    Dir.mktmpdir("nmax-local-build-") do |saved|
      kept = files.select { |f| File.exist?(File.join(local, f)) }
      kept.each { |f| FileUtils.cp(File.join(local, f), saved) }
      begin
        yield
      ensure
        files.each do |f|
          kept.include?(f) ? FileUtils.cp(File.join(saved, f), local) : FileUtils.rm_f(File.join(local, f))
        end
      end
    end
  end

  # Copies the bundle just compiled into the stage as lib/nmax/<minor>/<bundle>, checked.
  def stage_bundle(stage, minor)
    target = File.join(stage, GemBuild.bundle_path(minor))
    FileUtils.mkdir_p(File.dirname(target))
    FileUtils.cp(File.join(RB, "lib", "nmax", GemBuild.bundle_name(RUBY_PLATFORM)), target)
    warn "build-gem: #{GemBuild.bundle_path(minor)} minos #{check_bundle(target)}, system libraries only"
    minor
  end

  def build_gem(base, abis, stage, out, platform)
    spec = GemBuild.gem_spec(base, abis)
    spec.platform = platform
    gem = GemBuild.build(spec, stage, out)
    package = Gem::Package.new(gem)
    differences = GemBuild.file_differences(package.contents.sort, File.join(RB, "gem-files.txt"), abis)
    fail!("#{File.basename(gem)}: #{differences.join('; ')}") unless differences.empty?
    got = package.spec.platform.to_s
    fail!("#{File.basename(gem)} has the platform #{got}, not #{platform}") unless got == platform.to_s
    gem
  end
end

if $PROGRAM_NAME == __FILE__
  versions = File.readlines(File.join(BuildGem::RB, "ruby-abis.txt"), chomp: true).reject(&:empty?)
  out = File.join(BuildGem::RB, "pkg")
  OptionParser.new do |o|
    o.on("--abis LIST", Array) { |list| versions = list }
    o.on("--out DIR") { |dir| out = File.expand_path(dir) }
  end.parse!
  BuildGem.build(versions, out)
end
