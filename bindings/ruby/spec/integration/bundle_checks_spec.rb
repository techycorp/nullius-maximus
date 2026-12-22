# frozen_string_literal: true

require "tmpdir"

require_relative "../../scripts/gem_build"
require_relative "../../scripts/path_check"
require_relative "../support/bounded_capture"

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

  # A dylib compiled from a two-line C file with `flags`, like a remapped bundle: it holds a remapped
  # source path (/nmax/...) and its install name is outside the temp dir (path-check refuses /var/folders/).
  def dylib(name, *flags)
    src = File.join(@dir, "#{name}.c")
    File.write(src, "const char *#{name.tr('.', '_')}_source = \"/nmax/src/lib.rs\";\n" \
                    "int #{name.tr('.', '_')}_marker(void) { return 1; }\n")
    out = File.join(@dir, "#{name}.dylib")
    install_name = flags.include?("-install_name") ? [] : ["-install_name", "/opt/nmax-fixture/#{name}.dylib"]
    log, status = BoundedCapture.capture2e("cc", "-dynamiclib", "-o", out, src, *install_name, *flags)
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
    libruby = dylib("libruby.3.3", "-mmacosx-version-min=11.0")
    linked = dylib("linked", "-mmacosx-version-min=11.0", libruby)
    expect(GemBuild.bundle_problems(linked, "11.0"))
      .to eq(["#{linked} links /opt/nmax-fixture/libruby.3.3.dylib, outside /usr/lib/ and /System/"])
  end

  it "finds no build machine's path in the local build's bundle" do
    expect(PathCheck.problems([bundle])).to eq([])
  end

  # The LC_UUID the linker gave the Mach-O at `path`; make install's rewrite of the copy keeps it.
  def uuid(path)
    out, status = BoundedCapture.capture2e("otool", "-l", path)
    raise "otool -l #{path} failed:\n#{out}" unless status.success?

    out[/cmd LC_UUID\n.*?\n\s*uuid (\S+)/m, 1]
  end

  it "finds a library with the local bundle's LC_UUID in bindings/ruby/target/remapped" do
    library = File.expand_path("../../target/remapped/release/libnmax.dylib", __dir__)
    expect(File.file?(library)).to be(true), "no #{library}: rb-check compiles it first"
    expect(uuid(bundle)).to match(/\A\h{8}-\h{4}-\h{4}-\h{4}-\h{12}\z/)
    expect(uuid(library)).to eq(uuid(bundle))
  end

  it "refuses a dylib holding a build machine's path, naming it" do
    src = File.join(@dir, "leaky.c")
    File.write(src, "const char *leaky_marker = \"/home/runner/work/nmax/src/lib.rs\";\n")
    leaky = File.join(@dir, "leaky.dylib")
    log, status = BoundedCapture.capture2e("cc", "-dynamiclib", "-mmacosx-version-min=11.0", "-o", leaky, src)
    raise "cc leaky failed:\n#{log}" unless status.success?

    problems = GemBuild.bundle_problems(leaky, "11.0")
    expect(problems).not_to be_empty
    expect(problems).to include(a_string_including(leaky, "/home/runner/work/nmax/src/lib.rs"))
  end

  it "refuses a dylib whose minos is above 11.0" do
    newer = dylib("newer", "-mmacosx-version-min=15.0")
    expect(GemBuild.minos(newer)).to eq("15.0")
    expect(GemBuild.bundle_problems(newer, "11.0")).to eq(["#{newer} needs macOS 15.0 (minos), above 11.0"])
  end
end
