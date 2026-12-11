# frozen_string_literal: true

require "rbconfig"

# The shipped bundle (the gate's build, which build-gem.rb builds the same
# way per ABI) never carries the test bundle's local network
# (`source_real_local`, the local-network feature): its bytes hold neither
# the function's name nor the test bundle's init, and do hold the shipped
# ones. Read as bytes, not loaded, so this process loads no bundle.
RSpec.describe "the shipped bundle" do
  bundle = File.expand_path("../../lib/nmax/nmax.#{RbConfig::CONFIG['DLEXT']}", __dir__)

  it "has source_real and Init_nmax, and neither source_real_local nor Init_nmax_test" do
    expect(File.file?(bundle)).to be(true), "no #{bundle}: compile it (ruby scripts/compile.rb)"
    bytes = File.binread(bundle)
    expect([bytes.include?("source_real_local"), bytes.include?("Init_nmax_test")]).to eq([false, false])
    # Names magnus defines are Rust strings, packed without a NUL; symbols end in one, with a leading
    # underscore on macOS and none on Linux, so "Init_nmax\0" matches either.
    expect([bytes.include?("source_real"), bytes.include?("Init_nmax\0")]).to eq([true, true])
  end
end
