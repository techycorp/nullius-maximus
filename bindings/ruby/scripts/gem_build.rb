# frozen_string_literal: true

require "fileutils"
require "open3"
require "rubygems/package"
require_relative "../lib/nmax/platform"
require_relative "../lib/nmax/version"
require_relative "path_check"

# The gems built from nmax.gemspec (the archive's ruby-wrapper plan,
# "Packaging"; P2's plan, 2.5), and the checks on what goes in them. Used by
# scripts/build-gem.rb, scripts/repack-gem.rb and the specs.
#
# A platform gem per platform nmax builds for (arm64-darwin, x86_64-linux,
# aarch64-linux), with that platform: the gemspec's files plus
# lib/nmax/<minor>/<bundle> per ABI (the bundle's name by Nmax::Platform) and
# lib/nmax/build.json, for Ruby 3.1 to 4.0. And the fallback gem, platform
# ruby, for any Ruby from 3.1: the gemspec's files and a build.json whose
# platform is null, no bundle, for Bundler to fall back on (docs/ruby.md,
# "Install"); `require "nmax"` raises the loader's message saying why. No gem
# has extensions: nothing compiles on install.
module GemBuild
  SYSTEM_LIBRARIES = %r{\A(/usr/lib/|/System/)}

  module_function

  # nmax.gemspec, loaded from `rb` (its file globs are relative to it).
  def base_spec(rb)
    Dir.chdir(rb) { Gem::Specification.load(File.join(rb, "nmax.gemspec")) }
  end

  # Copies the gemspec's files (not directories) from `rb` into `dir`.
  def stage(base, rb, dir)
    base.files.select { |f| File.file?(File.join(rb, f)) }.each do |f|
      FileUtils.mkdir_p(File.dirname(File.join(dir, f)))
      FileUtils.cp(File.join(rb, f), File.join(dir, f))
    end
  end

  # The bundle's file name on `platform`; raises on one nmax doesn't build for.
  def bundle_name(platform)
    target = Nmax::Platform.target(ruby_platform: platform)
    raise target[:message] unless target[:ok]

    target[:bundle]
  end

  def bundle_path(minor, platform: RUBY_PLATFORM)
    "lib/nmax/#{minor}/#{bundle_name(platform)}"
  end

  # build.json's record of a build: the gem's version, the commit, the ABIs and
  # the platform built for, its key (the loader refuses a build recorded for
  # another). Raises on a platform nmax doesn't build for, so none is recorded.
  def build_record(commit:, abis:, platform: RUBY_PLATFORM)
    target = Nmax::Platform.target(ruby_platform: platform)
    raise target[:message] unless target[:ok]

    { version: Nmax::VERSION, commit: commit, abis: abis, platform: target[:key] }
  end

  def gem_spec(base, abis, platform: RUBY_PLATFORM)
    target = Nmax::Platform.target(ruby_platform: platform)
    raise target[:message] unless target[:ok]

    spec = base.dup
    spec.platform = Gem::Platform.new(target[:key])
    spec.files = base.files + abis.map { |minor| bundle_path(minor, platform: platform) } + ["lib/nmax/build.json"]
    spec.extensions = []
    spec
  end

  # The fallback gem: no bundle, so no upper bound on Ruby.
  def fallback_spec(base)
    spec = base.dup
    spec.platform = Gem::Platform::RUBY
    spec.files = base.files + ["lib/nmax/build.json"]
    spec.required_ruby_version = ">= 3.1"
    spec.extensions = []
    spec
  end

  # The fallback gem's build.json: the loader reads a null platform as the fallback.
  def fallback_record = { version: Nmax::VERSION, platform: nil }

  # Builds `spec` from the files staged in `stage`; returns the .gem's path in `out`.
  def build(spec, stage, out)
    FileUtils.mkdir_p(out)
    file = Dir.chdir(stage) { Gem::Package.build(spec) }
    FileUtils.mv(File.join(stage, file), File.join(out, file))
    File.join(out, file)
  end

  # The list file's paths, `{bundle}` read as `bundle`, a line with `{abi}`
  # expanded once per ABI, sorted.
  def expected_files(list, abis, bundle: nil)
    File.readlines(list, chomp: true).reject(&:empty?).flat_map do |line|
      line = line.sub("{bundle}", bundle) if bundle
      line.include?("{abi}") ? abis.map { |minor| line.sub("{abi}", minor) } : [line]
    end.sort
  end

  # Each difference between a gem's listing and the list file, named.
  def file_differences(listing, list, abis, bundle: nil)
    want = expected_files(list, abis, bundle: bundle)
    name = File.basename(list)
    (listing - want).sort.map { |f| "would ship #{f}, which #{name} doesn't list" } +
      (want - listing).sort.map { |f| "#{name} lists #{f}, which wouldn't ship" }
  end

  # Why the built gem at `gem` can't ship: a listing other than `list`'s
  # (`bundle` for `{bundle}`, `abis` for `{abi}`), or a platform other than
  # `platform`. Empty when it can.
  def gem_problems(gem, list:, abis:, bundle:, platform:)
    package = Gem::Package.new(gem)
    name = File.basename(gem)
    got = package.spec.platform.to_s
    wrong = got == platform.to_s ? [] : ["#{name} has the platform #{got}, not #{platform}"]
    wrong + file_differences(package.contents.sort, list, abis, bundle: bundle).map { |d| "#{name}: #{d}" }
  end

  # `otool -l`'s load commands of the Mach-O at `path`, as [cmd, name] pairs
  # for the commands that name a library.
  def linked_libraries(path)
    out, status = Open3.capture2e("otool", "-l", path)
    raise "otool -l #{path} failed:\n#{out}" unless status.success?

    out.split(/^Load command \d+\n/).filter_map do |block|
      cmd = block[/^\s*cmd (LC_\w+)$/, 1]
      name = block[/^\s*name (.+) \(offset \d+\)$/, 1]
      name if cmd && name && %w[LC_LOAD_DYLIB LC_LOAD_WEAK_DYLIB LC_REEXPORT_DYLIB LC_LAZY_LOAD_DYLIB].include?(cmd)
    end
  end

  # The libraries the Mach-O at `path` links outside /usr/lib/ and /System/.
  def foreign_libraries(path)
    linked_libraries(path).grep_v(SYSTEM_LIBRARIES)
  end

  # The minimum macOS (LC_BUILD_VERSION's minos) of the Mach-O at `path`.
  def minos(path)
    out, status = Open3.capture2e("otool", "-l", path)
    raise "otool -l #{path} failed:\n#{out}" unless status.success?

    block = out.split(/^Load command \d+\n/).find { |b| b =~ /^\s*cmd LC_BUILD_VERSION$/ }
    block && block[/^\s*minos (\S+)$/, 1]
  end

  # Why the bundle at `path` can't ship: a library outside the system's, a
  # minos above `target`, or a build machine's path (PathCheck). Empty when
  # it can. The library check is otool's, so off arm64-darwin it refuses,
  # naming the platform; Linux bundles go through Elf.problems
  # (scripts/elf.rb) and PathCheck in scripts/repack-gem.rb.
  def bundle_problems(path, target, platform: RUBY_PLATFORM)
    unless Nmax::Platform.named(platform) == "arm64-darwin"
      return ["#{path}: the library check reads Mach-O with otool, on arm64-darwin only; this is " \
              "#{Nmax::Platform.named(platform)}"]
    end

    foreign = foreign_libraries(path).map { |lib| "#{path} links #{lib}, outside /usr/lib/ and /System/" }
    found = minos(path)
    if found.nil?
      foreign << "#{path} has no LC_BUILD_VERSION minos"
    elsif Gem::Version.new(found) > Gem::Version.new(target)
      foreign << "#{path} needs macOS #{found} (minos), above #{target}"
    end
    foreign + PathCheck.problems([path])
  end
end
