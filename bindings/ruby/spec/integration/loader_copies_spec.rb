# frozen_string_literal: true

require "fileutils"
require "json"
require "rbconfig"
require "tmpdir"

require_relative "../../lib/nmax/platform"
require_relative "../../lib/nmax/version"
require_relative "../support/bounded_capture"

# `require "nmax"` on copies of the local build's lib/ (the gate's compile:
# lib/nmax/<bundle> and build.json, the bundle's name by Nmax::Platform), each
# loaded by a spawned Ruby, bounded: the unaltered copies load, in both
# layouts, and the altered ones are refused (the archive's ruby-wrapper plan,
# RB0; the archive's linux-gate plan, F3).
RSpec.describe "require \"nmax\" on copies of the local build" do
  lib = File.expand_path("../../lib", __dir__)
  minor = RUBY_VERSION[/\A\d+\.\d+/]
  target = Nmax::Platform.target(ruby_platform: RUBY_PLATFORM)
  name = target[:bundle]
  # A platform nmax builds for other than this host's, so the copy's record is refused on any host.
  other = (Nmax::Platform::KEYS - [target[:key]]).first
  show = 'require "nmax"; v = Nmax::Native.version; print "#{v[:version]} #{v[:commit]}"'

  around do |example|
    Dir.mktmpdir("nmax-copies-") do |dir|
      @copy = File.join(dir, "lib")
      FileUtils.mkdir_p(File.join(@copy, "nmax"))
      FileUtils.cp(File.join(lib, "nmax.rb"), @copy)
      Dir[File.join(lib, "nmax", "*.rb")].each { |f| FileUtils.cp(f, File.join(@copy, "nmax")) }
      example.run
    end
  end

  def build_json(dir = File.expand_path("../../lib/nmax", __dir__))
    JSON.parse(File.read(File.join(dir, "build.json")))
  end

  # The local build's bundle at `bundle_at` (under the copy's lib/nmax) and
  # its build.json, with `build` merged in.
  def with_build(bundle_at:, build: {})
    src = File.join(File.expand_path("../../lib/nmax", __dir__), File.basename(bundle_at))
    expect(File.file?(src)).to be(true), "no local build at #{src}"
    FileUtils.mkdir_p(File.dirname(File.join(@copy, "nmax", bundle_at)))
    FileUtils.cp(src, File.join(@copy, "nmax", bundle_at))
    File.write(File.join(@copy, "nmax", "build.json"), JSON.generate(build_json.merge(build)))
  end

  # A plain Ruby, in the environment from before this run's Bundler (whose
  # setup would load bindings/ruby/lib/nmax/version.rb through the gemspec first).
  def ruby(code)
    BoundedCapture.capture3(Bundler.unbundled_env, RbConfig.ruby, "-I", @copy, "-e", code, unsetenv_others: true)
  end

  it "has a local build to copy, recorded for this platform" do
    expect(target[:ok]).to be(true)
    expect(File.file?(File.join(lib, "nmax", name))).to be(true)
    expect(build_json["version"]).to eq(Nmax::VERSION)
    expect(build_json["platform"]).to eq(target[:key])
  end

  it "loads an unaltered copy of the local build (control)" do
    with_build(bundle_at: name)
    out, err, status = ruby(show)
    expect([status.success?, err]).to eq([true, ""])
    expect(out).to eq("#{build_json['version']} #{build_json['commit']}")
  end

  it "loads an unaltered copy laid out as the gem, lib/nmax/<minor>/<bundle>" do
    with_build(bundle_at: File.join(minor, name))
    out, err, status = ruby(show)
    expect([status.success?, err]).to eq([true, ""])
    expect(out).to eq("#{build_json['version']} #{build_json['commit']}")
  end

  it "refuses a copy whose build.json records another version, naming both" do
    with_build(bundle_at: name, build: { "version" => "0.0.9" })
    _, err, status = ruby(show)
    expect(status.success?).to be(false)
    expect(err).to include("techycorp-nmax: build.json records version 0.0.9, but the gem is " \
                           "#{build_json['version']}; reinstall the gem (Nmax::LoadError)")
  end

  it "refuses a copy whose build.json records another commit than the extension's, naming both" do
    with_build(bundle_at: name, build: { "commit" => "def456" })
    _, err, status = ruby(show)
    expect(status.success?).to be(false)
    expect(err).to include("techycorp-nmax: the native extension was built from #{build_json['commit']}, but " \
                           "build.json records def456; reinstall the gem (Nmax::LoadError)")
  end

  it "refuses a copy recorded for this platform on another, with nmax's message, not Ruby's" do
    with_build(bundle_at: File.join(minor, name))
    _, err, status = ruby(%(require "nmax/version"; require "nmax/loader"; Nmax::Loader.load(platform: "#{other}")))
    expect(status.success?).to be(false)
    expect(err).to include("techycorp-nmax: this gem's native extension is built for #{target[:key]}; this is " \
                           "#{other} (Nmax::LoadError)")
  end
end
