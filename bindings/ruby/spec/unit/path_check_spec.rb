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

  it "names the file in every finding, leaving out path-check's total" do
    leaky = file("leaky.so", "\0\0/home/runner/work/nmax/src/lib.rs\0/nmax/src/lib.rs\0".b)
    problems = described_class.problems([leaky])
    expect(problems).not_to be_empty
    expect(problems).to all(include(leaky))
  end

  it "passes a file holding no build machine's path" do
    clean = file("clean.so", "\0\0/nmax/src/lib.rs\0/cargo/registry/src/x.rs\0".b)
    expect(described_class.problems([clean])).to eq([])
  end

  it "refuses a file holding no remapped path (/nmax/ or /cargo/registry/), so an empty bundle can't pass" do
    bare = file("bare.so", "\0\0no paths at all\0".b)
    problems = described_class.problems([bare])
    expect(problems).not_to be_empty
    expect(problems).to include(a_string_including(bare, "holds no remapped path"))
  end

  it "raises naming path-check's exit when it can't read a file" do
    missing = File.join(@dir, "missing.so")
    expect { described_class.problems([missing]) }.to raise_error(RuntimeError, /path-check failed \(exit 2\)/)
  end
end
