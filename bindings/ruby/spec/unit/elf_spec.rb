# frozen_string_literal: true

require "tmpdir"

require_relative "../../scripts/elf"
require_relative "../support/elf_fixture"

# The Linux bundle's checks (P2's plan, 2.5), on fixture ELF files: it links
# only libc, libm, libpthread, libdl, libgcc_s and ld-linux, and needs no glibc
# symbol version above the floor. spec/integration/elf_checks_spec.rb reads the
# Linux gate's real build.
RSpec.describe Elf, :pure do
  around do |example|
    Dir.mktmpdir("nmax-elf-") do |dir|
      @dir = dir
      example.run
    end
  end

  def fixture(name, **contents)
    path = File.join(@dir, name)
    File.binwrite(path, ElfFixture.bytes(**contents))
    path
  end

  system_libs = %w[libc.so.6 libm.so.6 libpthread.so.0 libdl.so.2 librt.so.1 libutil.so.1 libgcc_s.so.1
                   ld-linux-x86-64.so.2 ld-linux-aarch64.so.1]

  it "reads each NEEDED library and each glibc version needed" do
    path = fixture("a.so", needed: %w[libgcc_s.so.1 libc.so.6],
                           versions: { "libgcc_s.so.1" => ["GCC_3.0"], "libc.so.6" => %w[GLIBC_2.2.5 GLIBC_2.17] })
    expect(described_class.needed(File.binread(path))).to eq(%w[libgcc_s.so.1 libc.so.6])
    expect(described_class.versions(File.binread(path))).to eq(%w[GCC_3.0 GLIBC_2.2.5 GLIBC_2.17])
  end

  it "passes a bundle linking only the system libraries, at or below the glibc floor" do
    path = fixture("ok.so", needed: system_libs, versions: { "libc.so.6" => %w[GLIBC_2.2.5 GLIBC_2.17] })
    expect(described_class.problems(path, glibc_floor: "2.17")).to eq([])
  end

  it "reads the machine: x86_64 or aarch64" do
    expect(described_class.machine(File.binread(fixture("x.so", needed: [], machine: 62)))).to eq("x86_64")
    expect(described_class.machine(File.binread(fixture("a.so", needed: [], machine: 183)))).to eq("aarch64")
    expect(described_class.machine(File.binread(fixture("o.so", needed: [], machine: 3)))).to eq("machine 3")
  end

  it "names a library outside the system's, libssl among them" do
    path = fixture("ssl.so", needed: %w[libc.so.6 libssl.so.3])
    expect(described_class.problems(path, glibc_floor: "2.17")).to eq(
      ["#{path} links libssl.so.3, outside libc, libm, libpthread, libdl, librt, libutil, libgcc_s and ld-linux"]
    )
  end

  it "names the highest glibc version needed when it's above the floor" do
    path = fixture("new.so", needed: %w[libc.so.6], versions: { "libc.so.6" => %w[GLIBC_2.17 GLIBC_2.34 GLIBC_2.28] })
    expect(described_class.problems(path, glibc_floor: "2.17")).to eq(
      ["#{path} needs GLIBC_2.34, above the floor 2.17"]
    )
  end

  it "names a file that isn't a 64-bit little-endian ELF" do
    path = File.join(@dir, "macho.bundle")
    File.binwrite(path, "\xCF\xFA\xED\xFE#{"\0" * 60}".b)
    expect(described_class.problems(path, glibc_floor: "2.17")).to eq(
      ["#{path} isn't a 64-bit little-endian ELF file"]
    )
  end
end
