# frozen_string_literal: true

require_relative "../support/child_rspec"

# The rerun line RSpec prints for a failed example, as
# Nmax::RSpecIntegration.rerunnable! relies on it (the archive's ruby-wrapper plan,
# As built: RB3), through spawned child rspec runs on fixture projects, with
# this bundle's rspec-core (3.13.7) under Ruby 3.3.5. The block's `change`,
# `mode` and `added` locals are the setup as nmax uses it; a clause's red is
# the block run with one set to its Fails-if world (a patch, reverted).

# Claim:    rspec-core 3.13.7's `RSpec.configuration.loaded_spec_files` is an `RSpec::Core::Set` (SET); a
#           failed example whose group is in a file outside it (a support file a spec file requires) gets the
#           rerun line `rspec  # <description>`, with no location (NONE); with that file's absolute path added
#           to it while RSpec loads the spec files, the line is `rspec ./<file>:<line> # <description>` (ADDED).
# Scope:    real use: `rspec` in the project, the support file required by a spec file with `require_relative`,
#           the path added as nmax adds it (`File.expand_path` of the group's location), from the support file.
# Relied on by: Nmax::RSpecIntegration.rerunnable!: a claim in a support file a spec file requires (rspec-rails'
#           default layout) gets a rerun line naming its declaration; without the Set, nmax refuses.
# Fails if: (SET) rspec-core keeps it as another type (change: a prepended reader returning an Array): not a
#           Set; (NONE) RSpec counts the file anyway (mode: spec_helper requires it before the spec files
#           load, so its group is defined first): the line has a location; (ADDED) RSpec keys the list
#           otherwise than by the absolute path nmax adds (added: the relative path): no location.
#           Not modelled: a formatter other than the default progress one (nmax relies on RSpec's own line).
# Control:  each run has the support file's example, failed, and the spec file's, passed.
RSpec.describe "RSpec's rerun line for a group in a support file" do
  change = ""
  mode = { spec_helper: "", a_spec: "require_relative \"support/s\"\n" }
  added = "File.expand_path(__FILE__)"

  before(:context) do
    support = "RSpec.describe(\"s\") do\n  it(\"fails\") { expect(1).to eq(2) }\nend\n"
    spec_helper = "require \"json\"\n#{change}File.write(\"set.json\", " \
                  "JSON.generate(RSpec.configuration.loaded_spec_files.is_a?(RSpec::Core::Set)))\n"
    run_with = lambda do |add|
      files = { ".rspec" => "--require spec_helper\n", "spec/spec_helper.rb" => spec_helper + mode[:spec_helper],
                "spec/support/s.rb" => support + add,
                "spec/a_spec.rb" => "#{mode[:a_spec]}RSpec.describe(\"a\") { it(\"x\") { nil } }\n" }
      ChildRSpec.project(files) do |dir|
        run = ChildRSpec.rspec(dir, listing: true)
        set = File.file?(File.join(dir, "set.json")) ? JSON.parse(File.read(File.join(dir, "set.json"))) : nil
        [run, set]
      end
    end
    @none, @set = run_with[""]
    @added, = run_with["RSpec.configuration.loaded_spec_files << #{added}\n"]
  end

  def line(run)
    run.out.lines.find { |l| l.end_with?("# s fails\n") }&.chomp
  end

  it "runs both examples in each run, the support file's failing (control)" do
    [@none, @added].each do |run|
      expect(run.examples&.map { |e| [e["full_description"], e["status"]] }&.sort)
        .to eq([["a x", "passed"], ["s fails", "failed"]])
    end
  end

  it "keeps loaded_spec_files as an RSpec::Core::Set (SET)" do
    expect(@set).to be(true)
  end

  it "prints no location for a group in a file outside it (NONE)" do
    expect(line(@none)).to eq("rspec  # s fails")
  end

  it "prints the group's location once its file is added (ADDED)" do
    expect(line(@added)).to eq("rspec ./spec/support/s.rb:2 # s fails")
  end
end
