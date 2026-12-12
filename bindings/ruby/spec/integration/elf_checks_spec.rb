# frozen_string_literal: true

require_relative "../../scripts/elf"
require_relative "../../scripts/path_check"

# The ELF reader on the Linux gate's own build (rb-check's scripts/compile.rb,
# lib/nmax/nmax.so), real linker output: it reads libc.so.6 among the NEEDED
# libraries and GLIBC_2.x among the versions needed, and the build links only
# the system libraries. Linux only (spec/support/one_os.rb). The glibc floor
# isn't checked here: a build can't need a glibc newer than its host's.
RSpec.describe "the ELF checks on the local build" do
  bundle = File.expand_path("../../lib/nmax/nmax.so", __dir__)

  it "reads libc.so.6 among the NEEDED libraries and a GLIBC_2. version among those needed" do
    expect(File.file?(bundle)).to be(true), "no #{bundle}: rb-check compiles it first"
    bytes = File.binread(bundle)
    expect(Elf.needed(bytes)).to include("libc.so.6")
    expect(Elf.versions(bytes).grep(/\AGLIBC_2\.\d/)).not_to be_empty
  end

  it "finds no build machine's path in the local build" do
    expect(File.file?(bundle)).to be(true), "no #{bundle}: rb-check compiles it first"
    expect(PathCheck.problems([bundle])).to eq([])
  end

  it "links only the system libraries" do
    expect(File.file?(bundle)).to be(true), "no #{bundle}: rb-check compiles it first"
    needed = Elf.needed(File.binread(bundle))
    expect(needed).not_to be_empty
    expect(needed.grep_v(Elf::SYSTEM)).to eq([])
  end
end
