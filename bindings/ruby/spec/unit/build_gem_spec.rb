# frozen_string_literal: true

require "tmpdir"

require_relative "../../scripts/build-gem"

# The gem build compiles each ABI into lib/nmax/nmax.bundle and build.json, the local build's own files;
# afterwards the tree holds what it held before.
RSpec.describe "BuildGem.keeping_local_build" do
  around do |example|
    Dir.mktmpdir("nmax-build-gem-") do |dir|
      @local = dir
      example.run
    end
  end

  def write_build(bundle, json)
    File.write(File.join(@local, "nmax.bundle"), bundle)
    File.write(File.join(@local, "build.json"), json)
  end

  it "leaves no local build behind on arm64-darwin in a tree that had none" do
    BuildGem.keeping_local_build(@local, platform: "arm64-darwin24") { write_build("abi 4.0", "{\"abis\":[\"4.0\"]}") }
    expect(Dir.children(@local)).to eq([])
  end

  it "puts back the local build it replaced on arm64-darwin" do
    write_build("abi 3.3", "{\"abis\":[\"3.3\"]}")
    BuildGem.keeping_local_build(@local, platform: "arm64-darwin24") { write_build("abi 4.0", "{\"abis\":[\"4.0\"]}") }
    expect(Dir.children(@local).sort).to eq(%w[build.json nmax.bundle])
    expect(File.read(File.join(@local, "nmax.bundle"))).to eq("abi 3.3")
    expect(File.read(File.join(@local, "build.json"))).to eq("{\"abis\":[\"3.3\"]}")
  end

  # On Linux the local build's bundle is nmax.so (Nmax::Platform).
  def write_linux_build(bundle, json)
    File.write(File.join(@local, "nmax.so"), bundle)
    File.write(File.join(@local, "build.json"), json)
  end

  it "leaves no local build behind on x86_64-linux in a tree that had none" do
    BuildGem.keeping_local_build(@local, platform: "x86_64-linux") { write_linux_build("abi 4.0", "{}") }
    expect(Dir.children(@local)).to eq([])
  end

  it "puts back the local build it replaced on aarch64-linux" do
    write_linux_build("abi 3.3", "{\"abis\":[\"3.3\"]}")
    BuildGem.keeping_local_build(@local, platform: "aarch64-linux") { write_linux_build("abi 4.0", "{}") }
    expect(Dir.children(@local).sort).to eq(%w[build.json nmax.so])
    expect(File.read(File.join(@local, "nmax.so"))).to eq("abi 3.3")
  end
end
