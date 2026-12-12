# frozen_string_literal: true

require "etc"

require_relative "../../scripts/elf"

# The ELF checks on the Linux gate's own build (rb-check's scripts/compile.rb,
# lib/nmax/nmax.so): the reader finds glibc among its libraries, and the build
# passes, against the host's glibc as the floor. Linux only (spec/support/one_os.rb).
RSpec.describe "the ELF checks on the local build" do
  bundle = File.expand_path("../../lib/nmax/nmax.so", __dir__)
  host_glibc = Etc.confstr(Etc::CS_GNU_LIBC_VERSION).to_s.delete_prefix("glibc ")

  it "reads libc.so.6 among the local build's NEEDED libraries" do
    expect(File.file?(bundle)).to be(true), "no #{bundle}: rb-check compiles it first"
    expect(Elf.needed(File.binread(bundle))).to include("libc.so.6")
  end

  it "passes the local build: only the system libraries, no glibc version above the host's" do
    expect(host_glibc).to match(/\A\d+\.\d+\z/)
    expect(Elf.problems(bundle, glibc_floor: host_glibc)).to eq([])
  end
end
