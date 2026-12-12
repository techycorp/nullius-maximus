# frozen_string_literal: true

require_relative "../support/one_os"

# The spec files left out on one OS (spec/support/one_os.rb).
RSpec.describe "OneOs", :pure do
  list = [{ file: "spec/a_spec.rb", os: "darwin", reason: "r" }]

  it "leaves a darwin-only file out on Linux and runs it on macOS" do
    expect([OneOs.left_out(list, "linux"), OneOs.left_out(list, "darwin")]).to eq([["spec/a_spec.rb"], []])
  end

  it "adds the left-out files to the exclude pattern, keeping the pattern's own" do
    expect(OneOs.with_left_out("claims/**/*_spec.rb", ["spec/a_spec.rb"])).to eq("claims/**/*_spec.rb, spec/a_spec.rb")
    expect(OneOs.with_left_out("claims/**/*_spec.rb", [])).to eq("claims/**/*_spec.rb")
  end

  it "keeps the gem build's specs to macOS until P2 brings the Linux platform gems" do
    expect(OneOs::FILES.map { |e| [e[:file], e[:os]] }).to eq(
      [["integration/gem_files_spec.rb", "darwin"], ["integration/bundle_checks_spec.rb", "darwin"]]
    )
    expect(OneOs::FILES.map { |e| e[:reason].include?("P2") }).to eq([true, true])
  end
end
