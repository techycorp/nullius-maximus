# frozen_string_literal: true

require_relative "../../lib/nmax/platform"

# The platforms nmax builds a native extension for, and each one's bundle
# (the archive's linux-gate plan, F3): the loader and the gem build
# pick through Nmax::Platform.target.
RSpec.describe Nmax::Platform, :pure do
  builds = "techycorp-nmax builds native extensions for arm64-darwin, aarch64-linux and x86_64-linux only"

  [%w[arm64-darwin24 arm64-darwin nmax.bundle], %w[aarch64-linux aarch64-linux nmax.so],
   %w[x86_64-linux x86_64-linux nmax.so], %w[x86_64-linux-gnu x86_64-linux nmax.so]].each do |platform, key, bundle|
    it "names #{key}'s bundle #{bundle} on #{platform}" do
      expect(described_class.target(ruby_platform: platform)).to eq({ ok: true, key: key, bundle: bundle })
    end
  end

  [%w[aarch64-linux-musl aarch64-linux-musl], %w[x86_64-linux-musl x86_64-linux-musl], %w[i686-linux x86-linux],
   %w[x86_64-darwin23 x86_64-darwin], %w[x64-mingw-ucrt x64-mingw]].each do |platform, named|
    it "refuses #{platform}, naming it as #{named} and the platforms nmax builds for" do
      expect(described_class.target(ruby_platform: platform)).to eq(
        { ok: false, message: "#{builds}; this is #{named}" }
      )
    end
  end
end
