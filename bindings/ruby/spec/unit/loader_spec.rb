# frozen_string_literal: true

require "fileutils"
require "json"
require "tmpdir"

require_relative "../../lib/nmax/version"
require_relative "../../lib/nmax/loader"

# The loader's choices and refusals (the archive's ruby-wrapper plan,
# "Packaging", RB0), with every input injected: no native code loads here.
RSpec.describe Nmax::Loader, :pure do
  stamp = { version: Nmax::VERSION, commit: "abc123" }.freeze

  around do |example|
    Dir.mktmpdir("nmax-loader-") do |dir|
      @dir = dir
      example.run
    end
  end

  # Lays out `files` (paths under the temp lib/nmax dir) and build.json.
  def layout(*files, build: { version: Nmax::VERSION, commit: "abc123", abis: ["3.3"] })
    files.each do |f|
      FileUtils.mkdir_p(File.dirname(File.join(@dir, f)))
      File.write(File.join(@dir, f), "")
    end
    File.write(File.join(@dir, "build.json"), JSON.generate(build)) if build
  end

  # Runs the loader on the temp dir; `loaded` records each path it loads.
  def load_with(platform: "arm64-darwin24", ruby_version: "3.3.5", answer: { version: Nmax::VERSION, commit: "abc123" },
                loaded: [])
    Nmax::Loader.load(platform: platform, ruby_version: ruby_version, dir: @dir, version: Nmax::VERSION,
                      native: lambda { |path|
                        loaded << path
                        answer
                      })
  end

  describe "outpunch's cases" do
    it "loads the per-minor bundle the gem ships for the running Ruby" do
      layout("3.3/nmax.bundle", "3.4/nmax.bundle", "nmax.bundle")
      loaded = []
      expect(load_with(loaded: loaded)).to eq(stamp)
      expect(loaded).to eq([File.join(@dir, "3.3", "nmax.bundle")])
    end

    it "loads a local build's lib/nmax/nmax.bundle when no per-minor bundle exists" do
      layout("nmax.bundle")
      loaded = []
      expect(load_with(loaded: loaded)).to eq(stamp)
      expect(loaded).to eq([File.join(@dir, "nmax.bundle")])
    end

    it "surfaces a load failure in the bundle" do
      layout("3.3/nmax.bundle")
      expect do
        Nmax::Loader.load(platform: "arm64-darwin24", ruby_version: "3.3.5", dir: @dir, version: Nmax::VERSION,
                          native: ->(_) { raise LoadError, "libruby mismatch" })
      end.to raise_error(LoadError, "libruby mismatch")
    end
  end

  # nmax's test bundle (spec/support/test_bundle.rb) is the same crate,
  # built with the local-network feature: never both in one process.
  describe "the test bundle" do
    it "refuses to load when the test bundle is loaded" do
      expect { Nmax::Loader.refuse_test_bundle(test_bundle: "constant") }.to raise_error(
        Nmax::LoadError, "techycorp-nmax can't load: this process loaded nmax's test bundle (NmaxTest::Native), " \
                         "and the two never load together"
      )
    end

    it "lets nmax load when the test bundle isn't loaded" do
      expect(Nmax::Loader.refuse_test_bundle(test_bundle: nil)).to be_nil
    end
  end

  describe "the platform" do
    builds = "techycorp-nmax builds native extensions for arm64-darwin, aarch64-linux and x86_64-linux only"
    all_abis = %w[3.1 3.2 3.3 3.4 4.0]

    # A build.json without `platform` (every gem so far) counts as arm64-darwin's.
    [[nil, "x86_64-linux", "x86_64-linux"], [nil, "aarch64-linux", "aarch64-linux"],
     [nil, "x86_64-darwin23", "x86_64-darwin"], [nil, "x86_64-linux-musl", "x86_64-linux-musl"],
     %w[x86_64-linux arm64-darwin24 arm64-darwin],
     %w[x86_64-linux aarch64-linux-gnu aarch64-linux]].each do |recorded, platform, named|
      built = recorded || "arm64-darwin"
      it "refuses a build recorded for #{built} on #{platform}, naming both, before touching a bundle" do
        build = { version: Nmax::VERSION, commit: "abc123", abis: ["3.3"] }
        layout(build: recorded ? build.merge(platform: recorded) : build)
        loaded = []
        expect { load_with(platform: platform, loaded: loaded) }.to raise_error(
          Nmax::LoadError, "techycorp-nmax: this gem's native extension is built for #{built}; this is #{named}"
        )
        expect(loaded).to eq([])
      end
    end

    # Today's gem: <minor>/nmax.bundle per ABI and a build.json with no
    # platform, no nmax.so anywhere. On Linux the record refuses it, not the
    # lookup for nmax.so, which would find nothing.
    it "refuses today's gem on aarch64-linux by its record, not as a missing extension" do
      layout(*all_abis.map { |minor| "#{minor}/nmax.bundle" },
             build: { version: Nmax::VERSION, commit: "abc123", abis: all_abis })
      loaded = []
      expect { load_with(platform: "aarch64-linux", loaded: loaded) }.to raise_error(
        Nmax::LoadError, "techycorp-nmax: this gem's native extension is built for arm64-darwin; this is aarch64-linux"
      )
      expect(loaded).to eq([])
    end

    [%w[x86_64-linux-musl x86_64-linux x86_64-linux-musl], %w[x86_64-darwin23 x86_64-darwin x86_64-darwin],
     %w[x64-mingw-ucrt x64-mingw x64-mingw]].each do |platform, recorded, named|
      it "refuses #{platform} with a build recorded for it, naming the platforms nmax builds for" do
        layout(build: { version: Nmax::VERSION, commit: "abc123", abis: ["3.3"], platform: recorded })
        loaded = []
        expect { load_with(platform: platform, loaded: loaded) }.to raise_error(
          Nmax::LoadError, "#{builds}; this is #{named}"
        )
        expect(loaded).to eq([])
      end
    end

    it "refuses aarch64-linux-musl with no build.json, naming the platforms nmax builds for" do
      layout(build: nil)
      expect { load_with(platform: "aarch64-linux-musl") }.to raise_error(
        Nmax::LoadError, "#{builds}; this is aarch64-linux-musl"
      )
    end

    [["aarch64-linux", "aarch64-linux", "3.3/nmax.so", ["3.3"]],
     ["x86_64-linux", "x86_64-linux", "3.3/nmax.so", all_abis],
     ["x86_64-linux", "x86_64-linux", "nmax.so", ["3.3"]],
     ["arm64-darwin24", "arm64-darwin", "3.3/nmax.bundle", ["3.3"]]].each do |platform, recorded, file, abis|
      it "loads #{file} on #{platform} with a build recorded for #{recorded}" do
        layout(file, build: { version: Nmax::VERSION, commit: "abc123", abis: abis, platform: recorded })
        loaded = []
        expect(load_with(platform: platform, loaded: loaded)).to eq(stamp)
        expect(loaded).to eq([File.join(@dir, file)])
      end
    end

    # A missing record falls through to the lookup, as before the record existed.
    it "refuses aarch64-linux with no bundle and no build.json as a missing extension" do
      layout(build: nil)
      expect { load_with(platform: "aarch64-linux") }.to raise_error(
        Nmax::LoadError, "techycorp-nmax: no native extension for Ruby 3.3 in #{@dir}; reinstall the gem"
      )
    end
  end

  # The fallback gem (platform ruby): no bundles, and build.json's platform is
  # null. RubyGems picks it where no platform gem fits.
  describe "the fallback gem" do
    ships = "techycorp-nmax #{Nmax::VERSION} ships native extensions for arm64-darwin, aarch64-linux and " \
            "x86_64-linux (glibc) on Ruby 3.1-4.0"

    def fallback
      layout(build: { version: Nmax::VERSION, platform: nil })
    end

    it "names Ruby 4.1 on Ruby 4.1.0, which no platform gem covers" do
      fallback
      loaded = []
      expect { load_with(platform: "x86_64-linux", ruby_version: "4.1.0", loaded: loaded) }.to raise_error(
        Nmax::LoadError, "#{ships}; this is x86_64-linux, Ruby 4.1"
      )
      expect(loaded).to eq([])
    end

    [%w[arm64-darwin24 arm64-darwin], %w[x86_64-linux x86_64-linux],
     %w[aarch64-linux-gnu aarch64-linux]].each do |platform, key|
      it "names `bundle lock --add-platform #{key}` on #{platform} and a Ruby the platform gems cover" do
        fallback
        expect { load_with(platform: platform, ruby_version: "3.3.5") }.to raise_error(
          Nmax::LoadError,
          "#{ships}; this is #{key}, Ruby 3.3. Bundler installed the platform-independent gem: run " \
          "`bundle lock --add-platform #{key}`, then `bundle install`"
        )
      end
    end

    it "names musl and no Bundler step on x86_64-linux-musl" do
      fallback
      expect { load_with(platform: "x86_64-linux-musl", ruby_version: "3.3.5") }.to raise_error(
        Nmax::LoadError, "#{ships}; this is x86_64-linux-musl, Ruby 3.3"
      )
    end
  end

  describe "no bundle for this Ruby" do
    it "refuses a shipped ABI whose bundle is missing, naming the ABI and the directory" do
      layout("3.3/nmax.bundle")
      expect { load_with(ruby_version: "3.4.8") }.to raise_error(
        Nmax::LoadError, "techycorp-nmax: no native extension for Ruby 3.4 in #{@dir}; reinstall the gem"
      )
    end

    it "refuses a shipped ABI with no bundle at all and no build.json" do
      layout(build: nil)
      expect { load_with }.to raise_error(
        Nmax::LoadError, "techycorp-nmax: no native extension for Ruby 3.3 in #{@dir}; reinstall the gem"
      )
    end

    %w[3.0.7 4.1.0].each do |ruby|
      it "refuses Ruby #{ruby}, an ABI not shipped, naming the shipped ones" do
        layout(build: nil)
        expect { load_with(ruby_version: ruby) }.to raise_error(
          Nmax::LoadError,
          "techycorp-nmax ships native extensions for Ruby 3.1, 3.2, 3.3, 3.4 and 4.0; " \
          "this is Ruby #{ruby[/\A\d+\.\d+/]}"
        )
      end
    end
  end

  describe "the build record and the extension's version" do
    it "refuses a build.json of another version than the gem's, naming both, before loading" do
      layout("nmax.bundle", build: { version: "0.0.9", commit: "abc123" })
      loaded = []
      expect { load_with(loaded: loaded) }.to raise_error(
        Nmax::LoadError,
        "techycorp-nmax: build.json records version 0.0.9, but the gem is #{Nmax::VERSION}; reinstall the gem"
      )
      expect(loaded).to eq([])
    end

    it "refuses an extension of another version than build.json's, naming both" do
      layout("nmax.bundle")
      expect { load_with(answer: { version: "0.0.9", commit: "abc123" }) }.to raise_error(
        Nmax::LoadError,
        "techycorp-nmax: the native extension is version 0.0.9, but build.json records #{Nmax::VERSION}; " \
        "reinstall the gem"
      )
    end

    it "refuses an extension built from another commit than build.json's, naming both" do
      layout("nmax.bundle")
      expect { load_with(answer: { version: Nmax::VERSION, commit: "def456" }) }.to raise_error(
        Nmax::LoadError,
        "techycorp-nmax: the native extension was built from def456, but build.json records abc123; reinstall the gem"
      )
    end

    # A gem build leaves no local build behind, but a developer's tree can hold one compiled under another
    # Ruby (scripts/compile.rb records its one ABI in build.json).
    it "refuses a local build compiled for another Ruby, naming both, before loading" do
      layout("nmax.bundle", build: { version: Nmax::VERSION, commit: "abc123", abis: ["4.0"] })
      loaded = []
      expect { load_with(loaded: loaded) }.to raise_error(
        Nmax::LoadError,
        "techycorp-nmax: the local build in #{@dir} is for Ruby 4.0, but this is Ruby 3.3; rebuild it"
      )
      expect(loaded).to eq([])
    end

    it "refuses a local build whose build.json records no ABI" do
      layout("nmax.bundle", build: { version: Nmax::VERSION, commit: "abc123" })
      expect { load_with }.to raise_error(
        Nmax::LoadError,
        "techycorp-nmax: the local build in #{@dir} records no Ruby ABI, and this is Ruby 3.3; rebuild it"
      )
    end

    ["null", "1", '"arm64-darwin"', "[]"].each do |text|
      it "refuses a build.json holding #{text}, naming the file, before loading" do
        layout("nmax.bundle", build: nil)
        File.write(File.join(@dir, "build.json"), text)
        loaded = []
        expect { load_with(loaded: loaded) }.to raise_error(
          Nmax::LoadError, "techycorp-nmax: can't read #{File.join(@dir, 'build.json')}; reinstall the gem"
        )
        expect(loaded).to eq([])
      end
    end

    it "refuses a missing build.json, naming the file" do
      layout("nmax.bundle", build: nil)
      expect { load_with }.to raise_error(
        Nmax::LoadError, "techycorp-nmax: can't read #{File.join(@dir, 'build.json')}; reinstall the gem"
      )
    end
  end

  it "ships exactly the ABIs ruby-abis.txt lists" do
    listed = File.readlines(File.expand_path("../../ruby-abis.txt", __dir__), chomp: true).reject(&:empty?)
    expect(listed).not_to be_empty
    expect(Nmax::Loader::ABIS).to eq(listed.map { |v| v[/\A\d+\.\d+/] })
  end
end
