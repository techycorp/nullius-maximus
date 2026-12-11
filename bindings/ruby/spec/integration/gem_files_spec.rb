# frozen_string_literal: true

require "fileutils"
require "open3"
require "rbconfig"
require "rubygems/package"
require "tmpdir"

require_relative "../../scripts/gem_build"
require_relative "../support/gem_checks"

# The one gem built from nmax.gemspec (the archive's ruby-wrapper plan,
# "Packaging"; Decision 47): its listing equals gem-files.txt, its platform is
# exactly "ruby" (GitHub Packages holds one gem per version and lists it as
# ruby), it has no extensions, and a local install compiles nothing. The
# bundles here are stand-in files: the list doesn't depend on their bytes.
RSpec.describe "the gem" do
  rb = File.expand_path("../..", __dir__)
  abis = %w[3.1 3.3 4.0]

  around do |example|
    Dir.mktmpdir("nmax-gems-") do |dir|
      @dir = dir
      example.run
    end
  end

  def build_gem(abis)
    stage = File.join(@dir, "stage")
    base = GemBuild.base_spec(File.expand_path("../..", __dir__))
    GemBuild.stage(base, File.expand_path("../..", __dir__), stage)
    abis.each do |minor|
      FileUtils.mkdir_p(File.join(stage, "lib", "nmax", minor))
      File.write(File.join(stage, "lib", "nmax", minor, "nmax.bundle"), "stand-in for #{minor}")
    end
    File.write(File.join(stage, "lib", "nmax", "build.json"), "{}\n")
    GemBuild.build(GemBuild.gem_spec(base, abis), stage, File.join(@dir, "pkg"))
  end

  it "builds a gem whose files are gem-files.txt's, for the ABIs built" do
    listing = Gem::Package.new(build_gem(abis)).contents.sort
    expect(listing).to include("lib/nmax.rb", "lib/nmax/3.3/nmax.bundle")
    expect(listing).to eq(GemBuild.expected_files(File.join(rb, "gem-files.txt"), abis))
  end

  it "gives the gem exactly the platform ruby" do
    gem = build_gem(abis)
    expect(File.basename(gem)).to eq("techycorp-nmax-#{Nmax::VERSION}.gem")
    expect(Gem::Package.new(gem).spec.platform.to_s).to eq("ruby")
  end

  it "gives the gem no extensions or runtime dependency, Ruby 3.1 to 4.0, and github_repo" do
    spec = Gem::Package.new(build_gem(abis)).spec
    expect(spec.extensions).to eq([])
    expect(spec.runtime_dependencies).to eq([])
    expect(spec.required_ruby_version.to_s).to eq(Gem::Requirement.new(">= 3.1", "< 4.1.dev").to_s)
    expect(spec.metadata["github_repo"]).to eq("ssh://github.com/techycorp/nullius-maximus")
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
    File.write(list, "lib/a.rb\nlib/nmax/{abi}/nmax.bundle\n")
    expect(GemBuild.file_differences(%w[lib/a.rb lib/b.rb lib/nmax/3.3/nmax.bundle], list, %w[3.3 3.4]))
      .to eq(["would ship lib/b.rb, which list.txt doesn't list",
              "list.txt lists lib/nmax/3.4/nmax.bundle, which wouldn't ship"])
    expect(GemBuild.file_differences(%w[lib/a.rb lib/nmax/3.3/nmax.bundle], list, %w[3.3])).to eq([])
  end

  describe "a local-file install into an empty GEM_HOME" do
    it "compiles nothing: GEM_HOME/extensions stays empty" do
      home = GemChecks.local_install(build_gem(abis), File.join(@dir, "gemhome"))
      expect(Dir.exist?(File.join(home, "gems", "techycorp-nmax-#{Nmax::VERSION}"))).to be(true)
      expect(GemChecks.compiled_extensions(home)).to eq([])
      expect(%w[nmax-ratchet nmax-real-guard].map { |b| File.executable?(File.join(home, "bin", b)) })
        .to eq([true, true])
    end

    it "sees a gem with a C extension compile into GEM_HOME/extensions (the check's red)" do
      fixture = GemChecks.c_extension_fixture(File.join(@dir, "cext"))
      home = GemChecks.local_install(fixture, File.join(@dir, "gemhome"))
      expect(GemChecks.compiled_extensions(home)).not_to be_empty
    end
  end
end
