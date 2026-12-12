# frozen_string_literal: true

require "tmpdir"

require_relative "../../scripts/path_check"

# PathCheck (scripts/path_check.rb): the repo's scripts/path-check from Ruby,
# for the gem build's and the repack's bundles.
RSpec.describe PathCheck do
  around do |example|
    Dir.mktmpdir("nmax-path-check-") do |dir|
      @dir = dir
      example.run
    end
  end

  def file(name, bytes)
    path = File.join(@dir, name)
    File.binwrite(path, bytes)
    path
  end

  it "names a file holding a build machine's path, with the path" do
    leaky = file("leaky.so", "\0\0/home/runner/work/nmax/src/lib.rs\0\0".b)
    problems = described_class.problems([leaky])
    expect(problems).not_to be_empty
    expect(problems.first).to include(leaky, "/home/runner/work/nmax/src/lib.rs")
  end

  it "passes a file holding no build machine's path" do
    clean = file("clean.so", "\0\0/nmax/src/lib.rs\0/cargo/registry\0".b)
    expect(described_class.problems([clean])).to eq([])
  end

  it "raises naming path-check's exit when it can't read a file" do
    missing = File.join(@dir, "missing.so")
    expect { described_class.problems([missing]) }.to raise_error(RuntimeError, /path-check failed \(exit 2\)/)
  end
end
