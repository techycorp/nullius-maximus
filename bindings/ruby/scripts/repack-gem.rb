# frozen_string_literal: true

# Builds a Linux platform gem (P2's plan, 2.5) from the gem rb-sys-dock built
# in its container (`rake native:<platform> gem`, one lib/nmax/<minor>/nmax.so
# per Ruby). Takes the bundles out; refuses unless they cover exactly the
# Rubies in ruby-abis.txt, each passes the ELF checks (scripts/elf.rb) at
# --glibc-floor and the path check (scripts/path_check.rb: no build machine's
# path), and each holds --commit (compiled in through NMAX_COMMIT, and
# checked by the loader against build.json). Then stages this tree's gem
# files, the bundles and build.json { version, commit, abis, platform }, and
# builds the platform gem into --out, checked against gem-files.txt and its
# platform. Writes nothing to --out unless every check passes; pushes nothing.
#
# Usage: ruby bindings/ruby/scripts/repack-gem.rb --gem RAKE.gem --platform x86_64-linux
#          --commit SHA --glibc-floor 2.17 --out DIR

require "fileutils"
require "json"
require "optparse"
require "rubygems/package"
require "tmpdir"
require_relative "elf"
require_relative "gem_build"
require_relative "path_check"

module RepackGem
  RB = File.expand_path("..", __dir__)

  module_function

  def fail!(message)
    abort "repack-gem: #{message}"
  end

  def wanted_minors
    File.readlines(File.join(RB, "ruby-abis.txt"), chomp: true).reject(&:empty?).map { |v| v[/\A\d+\.\d+/] }
  end

  # The rake-built gem's bundles, extracted into `dir`: { minor => path }.
  def bundles(gem, dir)
    package = Gem::Package.new(gem)
    names = package.contents.grep(%r{\Alib/nmax/(\d+\.\d+)/nmax\.so\z})
    package.extract_files(dir, "lib/nmax/*/nmax.so")
    names.to_h { |name| [name[%r{/(\d+\.\d+)/}, 1], File.join(dir, name)] }
         .sort_by { |minor, _| Gem::Version.new(minor) }.to_h
  end

  # Why the bundles can't ship, each named by its path in the gem.
  def problems(found, platform, commit, glibc_floor, dir)
    found.flat_map do |_minor, path|
      named = path.delete_prefix("#{dir}/")
      elf = Elf.problems(path, glibc_floor: glibc_floor).map { |p| p.sub(path, named) }
      leaks = PathCheck.problems([path]).map { |p| p.sub(path, named) }
      elf + bundle_problems(File.binread(path), named, platform, commit) + leaks
    end
  end

  # The bundle's machine is the platform's, and it holds the commit not
  # followed by `-dirty`, the mark a dirty tree's build adds; any other
  # literal may follow it.
  def bundle_problems(bytes, named, platform, commit)
    wanted = platform.split("-").first
    built = Elf.elf64le?(bytes) ? Elf.machine(bytes) : wanted
    wrong = built == wanted ? [] : ["#{named} is built for #{built}, not #{platform}"]
    holds = bytes.match?(/#{commit}(?!-dirty)/n)
    holds ? wrong : wrong + ["#{named} doesn't hold the commit #{commit}"]
  end

  def repack(gem:, platform:, commit:, glibc_floor:, out:)
    fail!("--commit #{commit} isn't a full 40-hex commit") unless commit.match?(/\A[0-9a-f]{40}\z/)
    Dir.mktmpdir("nmax-repack-") do |work|
      found = bundles(gem, File.join(work, "rake"))
      unless found.keys == wanted_minors
        fail!("the rake-built gem has bundles for Ruby #{found.keys.join(', ')}; ruby-abis.txt lists " \
              "#{wanted_minors.join(', ')}")
      end
      wrong = problems(found, platform, commit, glibc_floor, File.join(work, "rake"))
      fail!(wrong.join("; ")) unless wrong.empty?
      gem = build(found, platform, commit, work)
      FileUtils.mkdir_p(out)
      FileUtils.mv(gem, out)
      warn "repack-gem: #{File.join(out, File.basename(gem))} (#{found.keys.join(', ')}); #{commit}"
    end
  end

  # The platform gem built and checked in `work`; returns its path there.
  def build(found, platform, commit, work)
    stage = File.join(work, "stage")
    base = GemBuild.base_spec(RB).dup
    GemBuild.stage(base, RB, stage)
    found.each do |minor, path|
      target = File.join(stage, GemBuild.bundle_path(minor, platform: platform))
      FileUtils.mkdir_p(File.dirname(target))
      FileUtils.cp(path, target)
    end
    record = GemBuild.build_record(commit: commit, abis: found.keys, platform: platform)
    File.write(File.join(stage, "lib", "nmax", "build.json"), "#{JSON.pretty_generate(record)}\n")
    gem = GemBuild.build(GemBuild.gem_spec(base, found.keys, platform: platform), stage, File.join(work, "pkg"))
    wrong = GemBuild.gem_problems(gem, list: File.join(RB, "gem-files.txt"), abis: found.keys,
                                       bundle: GemBuild.bundle_name(platform), platform: record[:platform])
    fail!(wrong.join("; ")) unless wrong.empty?
    gem
  end
end

if $PROGRAM_NAME == __FILE__
  options = {}
  OptionParser.new do |o|
    o.on("--gem GEM") { |v| options[:gem] = File.expand_path(v) }
    o.on("--platform PLATFORM") { |v| options[:platform] = v }
    o.on("--commit SHA") { |v| options[:commit] = v }
    o.on("--glibc-floor VERSION") { |v| options[:glibc_floor] = v }
    o.on("--out DIR") { |v| options[:out] = File.expand_path(v) }
  end.parse!
  missing = %i[gem platform commit glibc_floor out] - options.keys
  RepackGem.fail!("missing #{missing.map { |k| "--#{k.to_s.tr('_', '-')}" }.join(', ')}") unless missing.empty?
  RepackGem.repack(**options)
end
