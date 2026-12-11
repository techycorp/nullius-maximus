# frozen_string_literal: true

require_relative "../support/child_rspec"

# What RSpec does with `skip(note)` in an example's body, as the generated
# `nmax_assumption` example relies on it (the archive's ruby-wrapper plan,
# RB6's trusted base), through spawned child rspec runs on a fixture project,
# with this bundle's rspec-core 3.13.7 under Ruby 3.3.5. The block's `call`
# and `config` locals are the setup as nmax uses it; a clause's red is the
# block run with one set to its Fails-if world (a patch, reverted).

# Claim:    an example whose body calls `skip(note)` finishes pending (PENDING), its pending message the note, every
#           line of it (NOTE); the default formatter, progress, prints the note's lines in its "Pending:" section
#           (SHOWN).
# Scope:    real use: rspec-core 3.13.7, a two-line note (an assumption's report has several lines), a run with
#           no formatter option (progress), as a consumer runs it; a second run of the same project through the
#           JSON formatter reads the status and the message.
# Relied on by: the generated nmax_assumption example (Nmax::RSpecExample.assume), which calls `skip` with the
#           assumption's report: it shows the report and never passes.
# Fails if: (PENDING) `skip` ends the body as a plain return would (call: `String`, which returns the note): the
#           status is "passed"; (NOTE) the note isn't kept (call: `skip` with no note): the message is RSpec's
#           "No reason given"; (SHOWN) the formatter prints no pending section
#           (config: `pending_failure_output = :skip`, a consumer's setting): the note's lines are missing.
#           Not modelled: a formatter that prints pending notes elsewhere (none of RSpec's own does).
# Control:  PENDING's and NOTE's assertions read the example's own status and message in the listing, which
#           must hold the example first (it ran).
RSpec.describe "skip(note) in an example's body" do
  call = "skip(NOTE)"
  config = ""

  before(:context) do
    files = {
      ".rspec" => "--require spec_helper\n",
      "spec/spec_helper.rb" => "RSpec.configure { |c| #{config} }\n" \
                               "NOTE = \"first line of the note\\nsecond line of the note\"\n",
      "spec/a_spec.rb" => "RSpec.describe(\"g\") { it(\"x\") { #{call} } }\n"
    }
    ChildRSpec.project(files) do |dir|
      @listed = ChildRSpec.rspec(dir, listing: true)
      @plain = ChildRSpec.rspec(dir)
    end
    @example = @listed.examples&.first
  end

  it "finishes the example pending (PENDING)" do
    expect(@example).not_to be_nil, @listed.err
    expect(@example["status"]).to eq("pending")
  end

  it "keeps the note, every line, as its pending message (NOTE)" do
    expect(@example).not_to be_nil, @listed.err
    expect(@example["pending_message"]).to eq("first line of the note\nsecond line of the note")
  end

  it "prints the note's lines under Pending: with the default formatter (SHOWN)" do
    lines = @plain.out.lines.map(&:strip)
    at = lines.index("Pending: (Failures listed here are expected and do not affect your suite's status)")
    expect(at).not_to be_nil, @plain.out
    expect(lines.drop(at)).to include("# first line of the note", "second line of the note")
  end
end
