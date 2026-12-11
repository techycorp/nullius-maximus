# frozen_string_literal: true

require "open3"
require "tmpdir"

require_relative "../../scripts/gem_build"

# The build checks on each bundle (the archive's ruby-wrapper plan,
# "Packaging"): it links only /usr/lib/ and /System/ libraries (no libruby),
# and its minos is at or below the pinned MACOSX_DEPLOYMENT_TARGET, 11.0.
# Checked on the local build (the gate's compile) and on fixture dylibs that
# break each rule.
RSpec.describe "the bundle checks" do
  bundle = File.expand_path("../../lib/nmax/nmax.bundle", __dir__)

  around do |example|
    Dir.mktmpdir("nmax-bundle-") do |dir|
      @dir = dir
      example.run
    end
  end

  # A dylib compiled from a one-line C file with `flags`.
  def dylib(name, *flags)
    src = File.join(@dir, "#{name}.c")
    File.write(src, "int #{name.tr('.', '_')}_marker(void) { return 1; }\n")
    out = File.join(@dir, "#{name}.dylib")
    log, status = Open3.capture2e("cc", "-dynamiclib", "-o", out, src, *flags)
    raise "cc #{name} failed:\n#{log}" unless status.success?

    out
  end

  it "finds the local build's bundle linking only system libraries, libSystem among them" do
    expect(GemBuild.linked_libraries(bundle)).to include("/usr/lib/libSystem.B.dylib")
    expect(GemBuild.foreign_libraries(bundle)).to eq([])
  end

  it "finds the local build's bundle built for macOS 11.0 (minos)" do
    expect(GemBuild.minos(bundle)).to eq("11.0")
    expect(GemBuild.bundle_problems(bundle, "11.0")).to eq([])
  end

  it "refuses a dylib linked against a libruby outside the system's" do
    libruby = dylib("libruby.3.3", "-mmacosx-version-min=11.0", "-install_name", File.join(@dir, "libruby.3.3.dylib"))
    linked = dylib("linked", "-mmacosx-version-min=11.0", libruby)
    expect(GemBuild.bundle_problems(linked, "11.0"))
      .to eq(["#{linked} links #{libruby}, outside /usr/lib/ and /System/"])
  end

  it "refuses a dylib whose minos is above 11.0" do
    newer = dylib("newer", "-mmacosx-version-min=15.0")
    expect(GemBuild.minos(newer)).to eq("15.0")
    expect(GemBuild.bundle_problems(newer, "11.0")).to eq(["#{newer} needs macOS 15.0 (minos), above 11.0"])
  end
end
