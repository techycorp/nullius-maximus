# frozen_string_literal: true

require "rbconfig"

require_relative "../../scripts/gem_build"
require_relative "../../lib/nmax/version"

# The gem build's names and checks by platform (the archive's linux-gate plan,
# F3): the bundle's name from Nmax::Platform, the build record naming the
# platform, and the library check, otool's, on arm64-darwin only.
RSpec.describe GemBuild do
  [%w[arm64-darwin24 lib/nmax/3.3/nmax.bundle], %w[aarch64-linux lib/nmax/3.3/nmax.so],
   %w[x86_64-linux lib/nmax/3.3/nmax.so]].each do |platform, path|
    it "stages Ruby 3.3's bundle on #{platform} as #{path}" do
      expect(described_class.bundle_path("3.3", platform: platform)).to eq(path)
    end
  end

  [%w[arm64-darwin24 arm64-darwin], %w[x86_64-linux-gnu x86_64-linux]].each do |platform, key|
    it "records the platform #{key} in build.json on #{platform}" do
      expect(described_class.build_record(commit: "abc123", abis: %w[3.3 3.4], platform: platform)).to eq(
        { version: Nmax::VERSION, commit: "abc123", abis: %w[3.3 3.4], platform: key }
      )
    end
  end

  base = Gem::Specification.new do |s|
    s.name = "techycorp-nmax"
    s.version = Nmax::VERSION
    s.files = ["lib/nmax.rb", "LICENSE", "THIRD-PARTY-NOTICES"]
    s.required_ruby_version = [">= 3.1", "< 4.1.dev"]
  end

  [%w[arm64-darwin24 arm64-darwin], %w[x86_64-linux x86_64-linux],
   %w[aarch64-linux-gnu aarch64-linux]].each do |platform, key|
    it "gives the gem built on #{platform} the platform #{key}" do
      expect(described_class.gem_spec(base, ["3.3"], platform: platform).platform.to_s).to eq(key)
    end
  end

  it "gives the fallback gem the platform ruby, no bundle, build.json, and Ruby 3.1 with no upper bound" do
    spec = described_class.fallback_spec(base)
    expect(spec.platform.to_s).to eq("ruby")
    expect(spec.files).to contain_exactly("lib/nmax.rb", "LICENSE", "THIRD-PARTY-NOTICES", "lib/nmax/build.json")
    expect(spec.required_ruby_version.to_s).to eq(">= 3.1")
    expect(spec.extensions).to eq([])
  end

  # No record for a build nmax doesn't make, so none can pass the loader's record check.
  [%w[x86_64-linux-musl x86_64-linux-musl], %w[x86_64-darwin23 x86_64-darwin]].each do |platform, named|
    it "refuses to record a build on #{platform}, naming it" do
      expect { described_class.build_record(commit: "abc123", abis: ["3.3"], platform: platform) }.to raise_error(
        RuntimeError, "techycorp-nmax builds native extensions for arm64-darwin, aarch64-linux and x86_64-linux " \
                      "only; this is #{named}"
      )
    end
  end

  # RbConfig.ruby is a real Mach-O on this Mac, so today's check would read it with otool.
  [%w[x86_64-linux x86_64-linux], %w[aarch64-linux-musl aarch64-linux-musl]].each do |platform, named|
    it "refuses the library check on #{platform}, naming it, without running otool" do
      expect(described_class.bundle_problems(RbConfig.ruby, "11.0", platform: platform)).to eq(
        ["#{RbConfig.ruby}: the library check reads Mach-O with otool, on arm64-darwin only; this is #{named}"]
      )
    end
  end
end
