# frozen_string_literal: true

require "fileutils"
require "json"
require "rbconfig"
require "rubygems/package"
require "tmpdir"

require_relative "../../lib/nmax/version"
require_relative "../support/bounded_capture"
require_relative "../support/elf_fixture"
require_relative "../support/gem_checks"

# scripts/repack-gem.rb (P2's plan, 2.5): the Linux gems' host step. rb-sys-dock
# builds a gem holding lib/nmax/<minor>/nmax.so per Ruby; the repack takes the
# bundles out, checks each (the ELF checks, the commit compiled in), and builds
# the platform gem from this tree with build.json, checked against gem-files.txt
# and its platform. The rake-built gems here are stand-ins holding fixture ELF
# files.
RSpec.describe "scripts/repack-gem.rb" do
  commit = "0123456789abcdef0123456789abcdef01234567"
  minors = File.readlines(File.expand_path("../../ruby-abis.txt", __dir__), chomp: true)
               .reject(&:empty?).map { |v| v[/\A\d+\.\d+/] }

  let(:rb) { File.expand_path("../..", __dir__) }
  let(:commit) { commit }

  around do |example|
    Dir.mktmpdir("nmax-repack-") do |dir|
      @dir = dir
      example.run
    end
  end

  # A remapped source path, as a real bundle built with scripts/remap-rustflags holds.
  remapped_path = "\0/nmax/crates/nmax-core/src/lib.rs\0".b.freeze
  let(:remapped_path) { remapped_path }

  # A stand-in for rb-sys-dock's gem: a bundle per minor in `minors`, each a
  # fixture ELF linking `needed` and holding `holds` (the commit compiled in).
  def rake_gem(minors, needed: %w[libc.so.6 libgcc_s.so.1], holds: nil, machine: 62, remapped: true)
    stage = File.join(@dir, "rake")
    files = minors.map do |minor|
      path = "lib/nmax/#{minor}/nmax.so"
      FileUtils.mkdir_p(File.join(stage, File.dirname(path)))
      bytes = ElfFixture.bytes(needed: needed, machine: machine) + (remapped ? remapped_path : "".b)
      File.binwrite(File.join(stage, path), bytes + holds.to_s.b)
      path
    end
    spec = Gem::Specification.new do |s|
      s.name = "techycorp-nmax"
      s.version = Nmax::VERSION
      s.summary = "rake-built stand-in"
      s.authors = ["rake"]
      s.files = files
      s.platform = Gem::Platform.new("x86_64-linux")
    end
    file = Dir.chdir(stage) { Gem::Package.build(spec) }
    File.join(stage, file)
  end

  def repack(gem, platform: "x86_64-linux", commit: self.commit)
    BoundedCapture.capture2e(GemChecks.unbundled_env, RbConfig.ruby, File.join(rb, "scripts", "repack-gem.rb"),
                             "--gem", gem, "--platform", platform, "--commit", commit, "--glibc-floor", "2.17",
                             "--out", File.join(@dir, "out"), limit: BoundedCapture::BUILD_LIMIT)
  end

  def out_files
    Dir.exist?(File.join(@dir, "out")) ? Dir.children(File.join(@dir, "out")) : []
  end

  it "builds the x86_64-linux gem: its bundles, build.json, gem-files.txt's files, the platform x86_64-linux" do
    log, status = repack(rake_gem(minors, holds: commit))
    expect(status.success?).to be(true), log
    gem = File.join(@dir, "out", "techycorp-nmax-#{Nmax::VERSION}-x86_64-linux.gem")
    expect(out_files).to eq([File.basename(gem)])
    package = Gem::Package.new(gem)
    expect(package.spec.platform.to_s).to eq("x86_64-linux")
    expect(package.contents).to include(*minors.map { |minor| "lib/nmax/#{minor}/nmax.so" })
    package.extract_files(File.join(@dir, "x"), "lib/nmax/build.json")
    expect(JSON.parse(File.read(File.join(@dir, "x", "lib", "nmax", "build.json")))).to eq(
      { "version" => Nmax::VERSION, "commit" => commit, "abis" => minors, "platform" => "x86_64-linux" }
    )
  end

  it "refuses a bundle linking libssl, naming it, and writes no gem" do
    log, status = repack(rake_gem(minors, needed: %w[libc.so.6 libssl.so.3], holds: commit))
    expect(status.success?).to be(false)
    expect(log).to include("repack-gem: lib/nmax/#{minors.first}/nmax.so links libssl.so.3, outside libc, libm, " \
                           "libpthread, libdl, librt, libutil, libgcc_s and ld-linux")
    expect(out_files).to eq([])
  end

  it "refuses a rake-built gem missing a Ruby that ruby-abis.txt lists, naming both, and writes no gem" do
    log, status = repack(rake_gem(minors[0..-2], holds: commit))
    expect(status.success?).to be(false)
    expect(log).to include("repack-gem: the rake-built gem has bundles for Ruby #{minors[0..-2].join(', ')}; " \
                           "ruby-abis.txt lists #{minors.join(', ')}")
    expect(out_files).to eq([])
  end

  it "refuses a bundle that doesn't hold the commit, naming it, and writes no gem" do
    log, status = repack(rake_gem(minors, holds: "f" * 40))
    expect(status.success?).to be(false)
    expect(log).to include("repack-gem: lib/nmax/#{minors.first}/nmax.so doesn't hold the commit #{commit}")
    expect(out_files).to eq([])
  end

  it "refuses aarch64 bundles for the x86_64-linux gem, naming the machine, and writes no gem" do
    log, status = repack(rake_gem(minors, holds: commit, machine: 183), platform: "x86_64-linux")
    expect(status.success?).to be(false)
    expect(log).to include("repack-gem: lib/nmax/#{minors.first}/nmax.so is built for aarch64, not x86_64-linux")
    expect(out_files).to eq([])
  end

  # The darwin wheel of dry run 3 (run 49044963170) held `<commit>features`:
  # another literal may follow the commit, hex letters or `-` first.
  it "builds the gem from bundles holding the commit before hex letters or a dash literal" do
    %W[#{commit}features #{commit}-features].each do |held|
      log, status = repack(rake_gem(minors, holds: held))
      expect(status.success?).to be(true), "#{held}: #{log}"
    end
  end

  it "refuses a bundle holding the commit marked -dirty, and writes no gem" do
    log, status = repack(rake_gem(minors, holds: "#{commit}-dirty"))
    expect(status.success?).to be(false)
    expect(log).to include("repack-gem: lib/nmax/#{minors.first}/nmax.so doesn't hold the commit #{commit}")
    expect(out_files).to eq([])
  end

  it "refuses a --commit that isn't a full 40-hex SHA, and writes no gem" do
    log, status = repack(rake_gem(minors, holds: commit), commit: commit[0, 12])
    expect(status.success?).to be(false)
    expect(log).to include("repack-gem: --commit #{commit[0, 12]} isn't a full 40-hex commit")
    expect(out_files).to eq([])
  end

  it "refuses a bundle holding a build machine's path, naming the bundle and the path, and writes no gem" do
    log, status = repack(rake_gem(minors, holds: "#{commit}\0/home/runner/work/nmax/src/lib.rs\0"))
    expect(status.success?).to be(false)
    minor = Regexp.escape(minors.first)
    expect(log).to match(%r{repack-gem: .*lib/nmax/#{minor}/nmax\.so: \d+: /home/runner/work/nmax/src/lib\.rs})
    expect(out_files).to eq([])
  end

  it "refuses a bundle holding no remapped path, naming the bundle, and writes no gem" do
    log, status = repack(rake_gem(minors, holds: commit, remapped: false))
    expect(status.success?).to be(false)
    expect(log).to match(%r{repack-gem: .*lib/nmax/#{Regexp.escape(minors.first)}/nmax\.so: holds no remapped path})
    expect(out_files).to eq([])
  end
end
