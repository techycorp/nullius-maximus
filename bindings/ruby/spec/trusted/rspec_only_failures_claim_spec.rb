# frozen_string_literal: true

require_relative "../support/child_rspec"

# What RSpec does under --only-failures, as
# Nmax::OnlyFailures.check! relies on it
# (the archive's ruby-wrapper plan, As built: RB3), through spawned
# child rspec runs on a fixture project, with this bundle's rspec-core
# (3.13.7) under Ruby 3.3.5. The block's `s_body`, `mode` and `probe_at`
# locals are the setup as nmax uses it; a clause's red is the block run with
# one set to its Fails-if world (a patch, reverted).

# Claim:    with `example_status_persistence_file_path` set, under `--only-failures`, in a `before(:suite)`
#           hook: `RSpec.configuration.last_run_statuses` is a Hash giving `"failed"` for the ID of an example
#           that failed in the last run (FAILED); a support file holding a failed example, required only by a
#           spec file with no failure, isn't loaded: its file isn't a key of
#           `RSpec.world.example_group_counts_by_spec_file` and its example doesn't run (SKIPPED); a spec file
#           that holds a group is a key, by its absolute path (HOLDING).
# Scope:    real use: rspec-core 3.13.7, `rspec` then `rspec --only-failures` in the project, the probe a
#           `prepend_before(:suite)` hook in spec_helper, as nmax's own hook is.
# Relied on by: Nmax::OnlyFailures.check! and unloaded_failures: a failed claim in a file
#           nothing loads fails the run instead of being skipped without a word.
# Fails if: (FAILED) the statuses don't hold the failure (s_body: the support file's example passes in the
#           first run): its status is "passed"; (SKIPPED) RSpec loads it anyway (mode: spec_helper requires
#           it): it is a key and runs; (HOLDING) the counts aren't kept by absolute path once the spec files
#           load (probe_at: read when spec_helper loads, before any spec file): a_spec's path isn't a key.
#           Not modelled: a status file another rspec version wrote (nmax reads only what this one loads).
# Control:  the first run ran both spec files' examples and the support file's; the second ran a's.
RSpec.describe "RSpec under --only-failures" do
  s_body = "expect(1).to eq(2)"
  mode = { spec_helper: "", b_spec: "require_relative \"support/s\"\n" }
  probe_at = :suite

  before(:context) do
    read = "File.write(\"probe.json\", JSON.generate({ " \
           "\"hash\" => RSpec.configuration.last_run_statuses.is_a?(Hash), " \
           "\"s\" => RSpec.configuration.last_run_statuses[\"./spec/support/s.rb[1:1]\"], " \
           "\"keys\" => RSpec.world.example_group_counts_by_spec_file.keys })) if RSpec.configuration.only_failures?\n"
    probe = probe_at == :suite ? "RSpec.configure { |c| c.prepend_before(:suite) { #{read.chomp} } }\n" : read
    files = {
      ".rspec" => "--require spec_helper\n",
      "spec/spec_helper.rb" => "require \"json\"\nRSpec.configure { |c| c.example_status_persistence_file_path = " \
                               "\"status.txt\" }\n#{probe}#{mode[:spec_helper]}",
      "spec/support/s.rb" => "RSpec.describe(\"s\") { it(\"fails\") { #{s_body} } }\n",
      "spec/a_spec.rb" => "RSpec.describe(\"a\") { it(\"fails\") { expect(1).to eq(2) } }\n",
      "spec/b_spec.rb" => "#{mode[:b_spec]}RSpec.describe(\"b\") { it(\"x\") { nil } }\n"
    }
    ChildRSpec.project(files) do |dir|
      @first = ChildRSpec.rspec(dir, listing: true)
      @again = ChildRSpec.rspec(dir, "--only-failures", listing: true)
      json = File.join(dir, "probe.json")
      @probe = File.file?(json) ? JSON.parse(File.read(json)) : nil
      @a = File.realpath(File.join(dir, "spec/a_spec.rb"))
      # By realpath while the project exists (the temp dir's path may go through a symlink).
      @keys = @probe&.fetch("keys")&.map { |k| File.exist?(k) ? File.realpath(k) : k }
    end
  end

  def ran(run)
    run.examples&.map { |e| e["full_description"] }&.sort
  end

  it "runs every example first, and a's failure again (control)" do
    expect(ran(@first)).to eq(["a fails", "b x", "s fails"])
    expect(ran(@again)).to include("a fails")
  end

  it "gives the last run's failure as \"failed\" in a Hash (FAILED)" do
    expect(@probe).not_to be_nil
    expect([@probe.fetch("hash"), @probe.fetch("s")]).to eq([true, "failed"])
  end

  it "doesn't load a support file only a spec file with no failure requires (SKIPPED)" do
    expect(@probe).not_to be_nil
    expect(@probe.fetch("keys").map { |k| File.basename(k) }).not_to include("s.rb")
    expect(ran(@again)).to eq(["a fails"])
  end

  it "keys a spec file holding a group by its absolute path (HOLDING)" do
    expect(@probe).not_to be_nil
    expect(@probe.fetch("keys")).to all(start_with("/"))
    expect(@keys).to include(@a)
  end
end
