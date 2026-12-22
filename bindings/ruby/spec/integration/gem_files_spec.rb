# frozen_string_literal: true

require "fileutils"
require "json"
require "rbconfig"
require "rubygems/package"
require "tmpdir"

require_relative "../../scripts/gem_build"
require_relative "../support/bounded_capture"
require_relative "../support/gem_checks"

# The gems built from nmax.gemspec (the archive's ruby-wrapper plan,
# "Packaging"; P2's plan, 2.5): one per platform nmax builds for, its listing
# gem-files.txt's with that platform's bundle name, its platform exactly that
# platform's; and the fallback gem, platform ruby, with no bundle, its listing
# gem-files-fallback.txt's. None has extensions, and a local install compiles
# nothing. The bundles here are stand-in files: the lists don't depend on
# their bytes.
RSpec.describe "the gem" do
  rb = File.expand_path("../..", __dir__)
  abis = %w[3.1 3.3 4.0]
  platforms = [%w[arm64-darwin24 arm64-darwin], %w[x86_64-linux x86_64-linux], %w[aarch64-linux-gnu aarch64-linux]]

  around do |example|
    Dir.mktmpdir("nmax-gems-") do |dir|
      @dir = dir
      example.run
    end
  end

  def staged
    stage = File.join(@dir, "stage")
    root = File.expand_path("../..", __dir__)
    base = GemBuild.base_spec(root)
    GemBuild.stage(base, root, stage)
    [base, stage]
  end

  # The platform gem for `platform`, with stand-in bundles for `abis`.
  def build_gem(abis, platform: RUBY_PLATFORM)
    base, stage = staged
    abis.each do |minor|
      path = File.join(stage, GemBuild.bundle_path(minor, platform: platform))
      FileUtils.mkdir_p(File.dirname(path))
      File.write(path, "stand-in for #{minor}")
    end
    File.write(File.join(stage, "lib", "nmax", "build.json"), "{}\n")
    GemBuild.build(GemBuild.gem_spec(base, abis, platform: platform), stage, File.join(@dir, "pkg"))
  end

  def build_fallback
    base, stage = staged
    File.write(File.join(stage, "lib", "nmax", "build.json"), "#{JSON.generate(GemBuild.fallback_record)}\n")
    GemBuild.build(GemBuild.fallback_spec(base), stage, File.join(@dir, "pkg"))
  end

  platforms.each do |platform, key|
    it "builds the #{key} gem with gem-files.txt's files, its bundle named for #{key}, for the ABIs built" do
      listing = Gem::Package.new(build_gem(abis, platform: platform)).contents.sort
      bundle = GemBuild.bundle_name(platform)
      expect(listing).to include("lib/nmax.rb", "lib/nmax/3.3/#{bundle}", "THIRD-PARTY-NOTICES")
      expect(listing).to eq(GemBuild.expected_files(File.join(rb, "gem-files.txt"), abis, bundle: bundle))
    end

    it "gives the #{key} gem exactly the platform #{key}" do
      gem = build_gem(abis, platform: platform)
      expect(File.basename(gem)).to eq("techycorp-nmax-#{Nmax::VERSION}-#{key}.gem")
      expect(Gem::Package.new(gem).spec.platform.to_s).to eq(key)
    end
  end

  it "gives a platform gem no extensions, Ruby 3.1 to 4.0, and github_repo" do
    spec = Gem::Package.new(build_gem(abis)).spec
    expect(spec.extensions).to eq([])
    expect(spec.required_ruby_version.to_s).to eq(Gem::Requirement.new(">= 3.1", "< 4.1.dev").to_s)
    expect(spec.metadata["github_repo"]).to eq("ssh://github.com/techycorp/nullius-maximus")
  end

  # nmax/rspec, nmax/listing and the bins' child rspec load rspec-core, so
  # every gem declares it: installing nmax installs it.
  [*platforms.map { |platform, key| [key, -> { build_gem(abis, platform: platform) }] },
   ["fallback", -> { build_fallback }]].each do |key, built|
    it "declares rspec-core >= 3.13, < 4 as the #{key} gem's one runtime dependency" do
      deps = Gem::Package.new(instance_exec(&built)).spec.runtime_dependencies
      expect(deps.map { |d| [d.name, d.requirement.to_s] })
        .to eq([["rspec-core", Gem::Requirement.new(">= 3.13", "< 4").to_s]])
    end
  end

  # `gem push` refuses any other host for a gem that names one (P2's plan, 2.8).
  it "lets the platform and fallback gems be pushed to rubygems.org only" do
    hosts = [build_gem(abis), build_fallback].map { |gem| Gem::Package.new(gem).spec.metadata["allowed_push_host"] }
    expect(hosts).to eq(["https://rubygems.org", "https://rubygems.org"])
  end

  describe "the fallback gem" do
    it "has gem-files-fallback.txt's files: no bundle, build.json, LICENSE and the notices" do
      listing = Gem::Package.new(build_fallback).contents.sort
      expect(listing).to include("lib/nmax/build.json", "LICENSE", "THIRD-PARTY-NOTICES")
      expect(listing.grep(/\.(bundle|so)\z/)).to eq([])
      expect(listing).to eq(GemBuild.expected_files(File.join(rb, "gem-files-fallback.txt"), abis))
    end

    it "has the platform ruby, any Ruby from 3.1, and no extensions" do
      gem = build_fallback
      spec = Gem::Package.new(gem).spec
      expect(File.basename(gem)).to eq("techycorp-nmax-#{Nmax::VERSION}.gem")
      expect(spec.platform.to_s).to eq("ruby")
      expect(spec.required_ruby_version.to_s).to eq(Gem::Requirement.new(">= 3.1").to_s)
      expect(spec.extensions).to eq([])
    end

    it "records the gem's version and a null platform in build.json" do
      expect(GemBuild.fallback_record).to eq({ version: Nmax::VERSION, platform: nil })
    end
  end

  it "gives the gem the MIT license and TechyCorp as its author" do
    spec = Gem::Package.new(build_gem(abis)).spec
    expect([spec.licenses, spec.authors]).to eq([["MIT"], ["TechyCorp"]])
  end

  it "ships nmax-ratchet and nmax-real-guard as the gem's executables, from exe/" do
    spec = Gem::Package.new(build_gem(abis)).spec
    expect([spec.bindir, spec.executables]).to eq(["exe", %w[nmax-ratchet nmax-real-guard]])
  end

  it "refuses a listing that differs from its list, naming each difference" do
    list = File.join(@dir, "list.txt")
    File.write(list, "lib/a.rb\nlib/nmax/{abi}/{bundle}\n")
    expect(GemBuild.file_differences(%w[lib/a.rb lib/b.rb lib/nmax/3.3/nmax.so], list, %w[3.3 3.4], bundle: "nmax.so"))
      .to eq(["would ship lib/b.rb, which list.txt doesn't list",
              "list.txt lists lib/nmax/3.4/nmax.so, which wouldn't ship"])
    expect(GemBuild.file_differences(%w[lib/a.rb lib/nmax/3.3/nmax.so], list, %w[3.3], bundle: "nmax.so")).to eq([])
  end

  describe "scripts/build-gem.rb --fallback" do
    it "builds the fallback gem into --out, checked: platform ruby, no bundle, build.json's platform null" do
      out = File.join(@dir, "out")
      log, status = BoundedCapture.capture2e(GemChecks.unbundled_env, RbConfig.ruby,
                                             File.join(rb, "scripts", "build-gem.rb"), "--fallback", "--out", out,
                                             limit: BoundedCapture::BUILD_LIMIT)
      expect(status.success?).to be(true), log
      gem = File.join(out, "techycorp-nmax-#{Nmax::VERSION}.gem")
      expect(Dir.children(out)).to eq([File.basename(gem)])
      package = Gem::Package.new(gem)
      expect(package.spec.platform.to_s).to eq("ruby")
      expect(package.contents.grep(/\.(bundle|so)\z/)).to eq([])
      package.extract_files(File.join(@dir, "x"), "lib/nmax/build.json")
      build = JSON.parse(File.read(File.join(@dir, "x", "lib", "nmax", "build.json")))
      expect(build).to eq({ "version" => Nmax::VERSION, "platform" => nil })
    end
  end

  describe "GemBuild.gem_problems" do
    list = "gem-files.txt"

    it "passes the x86_64-linux gem against gem-files.txt with nmax.so and the platform x86_64-linux" do
      gem = build_gem(abis, platform: "x86_64-linux")
      expect(GemBuild.gem_problems(gem, list: File.join(rb, list), abis: abis, bundle: "nmax.so",
                                        platform: "x86_64-linux")).to eq([])
    end

    it "names a gem of another platform than the one wanted" do
      gem = build_gem(abis, platform: "aarch64-linux")
      expect(GemBuild.gem_problems(gem, list: File.join(rb, list), abis: abis, bundle: "nmax.so",
                                        platform: "x86_64-linux"))
        .to eq(["techycorp-nmax-#{Nmax::VERSION}-aarch64-linux.gem has the platform aarch64-linux, not x86_64-linux"])
    end

    it "names each file the gem ships that its list doesn't, and each the list names that it doesn't ship" do
      gem = build_gem(%w[3.3], platform: "x86_64-linux")
      expect(GemBuild.gem_problems(gem, list: File.join(rb, list), abis: %w[3.3 3.4], bundle: "nmax.so",
                                        platform: "x86_64-linux"))
        .to eq(["techycorp-nmax-#{Nmax::VERSION}-x86_64-linux.gem: gem-files.txt lists lib/nmax/3.4/nmax.so, " \
                "which wouldn't ship"])
    end
  end

  describe "a local-file install into an empty GEM_HOME" do
    it "compiles nothing from this platform's gem: GEM_HOME/extensions stays empty" do
      gem = build_gem(abis)
      home = GemChecks.local_install(gem, File.join(@dir, "gemhome"))
      full_name = Gem::Package.new(gem).spec.full_name
      expect(full_name).to eq("techycorp-nmax-#{Nmax::VERSION}-#{Nmax::Platform.here(RUBY_PLATFORM)}")
      expect(Dir.exist?(File.join(home, "gems", full_name))).to be(true)
      expect(GemChecks.compiled_extensions(home)).to eq([])
      expect(%w[nmax-ratchet nmax-real-guard].map { |b| File.executable?(File.join(home, "bin", b)) })
        .to eq([true, true])
    end

    it "installs rspec-core and rspec-support with the fallback gem" do
      home = GemChecks.local_install(build_fallback, File.join(@dir, "gemhome"))
      expect(GemChecks.installed(home)).to eq(
        ["rspec-core-#{Gem.loaded_specs.fetch('rspec-core').version}",
         "rspec-support-#{Gem.loaded_specs.fetch('rspec-support').version}",
         "techycorp-nmax-#{Nmax::VERSION}"]
      )
    end

    it "is refused, naming rspec-core, where no rspec-core can be installed" do
      expect { GemChecks.local_install(build_fallback, File.join(@dir, "gemhome"), deps: []) }
        .to raise_error(RuntimeError, /Could not find a valid gem 'rspec-core' \(>= 3\.13, < 4\)/)
    end

    it "lets Bundler lock rspec-core with a Gemfile naming only techycorp-nmax" do
      home = GemChecks.local_install(build_fallback, File.join(@dir, "gemhome"))
      out, status, lock = GemChecks.bundle_install_local(@dir, home)
      expect(status.success?).to be(true), out
      expect(Bundler::LockfileParser.new(lock).specs.map(&:full_name).sort).to eq(
        ["rspec-core-#{Gem.loaded_specs.fetch('rspec-core').version}",
         "rspec-support-#{Gem.loaded_specs.fetch('rspec-support').version}",
         "techycorp-nmax-#{Nmax::VERSION}"]
      )
    end

    it "makes Bundler refuse a Gemfile naming only techycorp-nmax, naming rspec-core, where none is installed" do
      home = GemChecks.local_install(build_fallback, File.join(@dir, "gemhome"), deps: [],
                                                                                 flags: ["--ignore-dependencies"])
      out, status, = GemChecks.bundle_install_local(@dir, home)
      expect(status.success?).to be(false), out
      expect(out).to include("every version of techycorp-nmax depends on rspec-core >= 3.13, < 4")
    end

    it "compiles nothing from the fallback gem" do
      home = GemChecks.local_install(build_fallback, File.join(@dir, "gemhome"))
      expect(Dir.exist?(File.join(home, "gems", "techycorp-nmax-#{Nmax::VERSION}"))).to be(true)
      expect(GemChecks.compiled_extensions(home)).to eq([])
    end

    it "raises the fallback's message from the installed fallback gem, naming bundle lock --add-platform here" do
      home = GemChecks.local_install(build_fallback, File.join(@dir, "gemhome"))
      out, status = BoundedCapture.capture2e(GemChecks.unbundled_env.merge("GEM_HOME" => home, "GEM_PATH" => home),
                                             RbConfig.ruby, "-e", 'require "nmax"', chdir: @dir, unsetenv_others: true)
      expect(status.success?).to be(false), out
      expect(out).to include("techycorp-nmax #{Nmax::VERSION} ships native extensions for")
      expect(out).to include("`bundle lock --add-platform #{Nmax::Platform.here(RUBY_PLATFORM)}`")
    end

    it "sees a gem with a C extension compile into GEM_HOME/extensions (the check's red)" do
      fixture = GemChecks.c_extension_fixture(File.join(@dir, "cext"))
      home = GemChecks.local_install(fixture, File.join(@dir, "gemhome"))
      expect(GemChecks.compiled_extensions(home)).not_to be_empty
    end
  end
end
