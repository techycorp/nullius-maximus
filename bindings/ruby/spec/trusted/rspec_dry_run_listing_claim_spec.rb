# frozen_string_literal: true

require "json"

require_relative "../support/child_rspec"

# What `rspec --dry-run` gives a formatter, as nmax's listing (Nmax::Listing,
# read by nmax-ratchet and nmax-real-guard) relies on it
# (the archive's ruby-wrapper plan, RB6's trusted base), through spawned
# child rspec runs on fixture projects, with this bundle's rspec-core 3.13.7
# under Ruby 3.3.5. The probe formatter is a fixture of nmax's listing's
# shape: it records each example `example_started` names, the `kind`
# metadata it carries, and the `dump_summary` count of errors outside
# examples, and writes them as JSON at `close`. Each block's locals are the setup as nmax uses it; a clause's
# red is the block run with one set to its Fails-if world (a patch, reverted).

# `example` is the expression the probe reads metadata from; nmax's listing
# reads it from the notification's example.
PROBE_FORMATTER = ->(example = "notification.example") { <<~RUBY }
  require "json"
  class ProbeFormatter
    RSpec::Core::Formatters.register self, :example_started, :dump_summary, :close
    def initialize(output)
      @output = output
      @seen = []
      @kinds = []
      @errors = nil
    end
    def example_started(notification)
      @seen << notification.example.full_description
      @kinds << (#{example}).metadata[:kind]&.to_s
    end
    def dump_summary(notification) = @errors = notification.errors_outside_of_examples_count
    def close(_notification) = @output.write(JSON.generate("seen" => @seen, "kinds" => @kinds, "errors" => @errors))
  end
RUBY

# Claim:    `rspec --dry-run --require <file> --format <Formatter> --out <path>` writes that formatter's output to
#           the path (WRITES), the formatter seeing every example the run would run and only those: with `--tag t`,
#           only the examples tagged t (TAGGED); with `filter_run_when_matching :focus` and one focused example,
#           only that one (FOCUSED); and the example each `example_started` notification carries holds the
#           example's own metadata (METADATA).
# Scope:    real use: rspec-core 3.13.7, the formatter given by class name after a `--require` of the file
#           defining it, `--out` right after its `--format`, as nmax's bins pass them.
# Relied on by: nmax-ratchet and nmax-real-guard read the listing from that file, each example's tier from its
#           `nmax` metadata (listing.rb's `example_started`); nmax-real-guard requires every
#           real-tier example the listing holds to run, so a listing holding an example the run filters out would
#           fail a good run.
# Fails if: (WRITES) `--out` binds to another formatter than the one given (out_first: `--out` before `--format`,
#           where it binds to the default formatter): the file isn't the probe's JSON; (TAGGED) a dry run ignores
#           a tag filter (tag: none given, the run's own world then): the untagged example is listed; (FOCUSED)
#           a dry run ignores the focus filter (focus: not configured): the unfocused example is listed;
#           (METADATA) a dry run hands formatters an example without the user's metadata (metadata_from: a
#           stand-in example whose metadata is empty), so the listing would read no tier and the ratchet would
#           count 0, which a count file at 0 passes: the kind read is nil.
#           Not modelled: filters a project sets in ways nmax's bins don't pass (`-e`, a location); they go
#           through the same filter manager.
# Control:  TAGGED and FOCUSED assert the kept example is listed, so an empty listing can't pass them; METADATA
#           asserts the tagged example was listed before reading its kind.
RSpec.describe "rspec --dry-run's listing through a formatter" do
  out_first = false
  tag = ["--tag", "t"]
  focus = "c.filter_run_when_matching :focus"
  metadata_from = "notification.example"

  def listing(dir, file)
    path = File.join(dir, file)
    text = File.file?(path) ? File.read(path) : nil
    [text, text && (JSON.parse(text) rescue nil)] # rubocop:disable Style/RescueModifier
  end

  before(:context) do
    files = {
      "probe_formatter.rb" => PROBE_FORMATTER.call(metadata_from),
      ".rspec" => "--require spec_helper\n",
      "spec/spec_helper.rb" => "RSpec.configure { |c| #{focus} }\n",
      "spec/a_spec.rb" => "RSpec.describe(\"g\") { it(\"tagged\", :t, kind: :probe) {}; it(\"plain\") {} }\n",
      "spec/b_spec.rb" => "RSpec.describe(\"f\") { it(\"focused\", :focus) {}; it(\"unfocused\") {} }\n"
    }
    format = ["--format", "ProbeFormatter"]
    out = ["--out", "probe.json"]
    ChildRSpec.project(files) do |dir|
      args = ["--dry-run", "--require", "./probe_formatter", *(out_first ? out + format : format + out)]
      @tagged_run = ChildRSpec.rspec(dir, *args, *tag, "spec/a_spec.rb")
      @tagged_text, @tagged = listing(dir, "probe.json")
      File.delete(File.join(dir, "probe.json")) if File.file?(File.join(dir, "probe.json"))
      @focus_run = ChildRSpec.rspec(dir, *args, "spec/b_spec.rb")
      _, @focused = listing(dir, "probe.json")
    end
  end

  it "writes the formatter's output to the --out path (WRITES)" do
    expect(@tagged_text).not_to be_nil, @tagged_run.err
    expect(@tagged).to be_a(Hash), "not the probe's JSON: #{@tagged_text}"
  end

  it "lists only the tagged example under --tag (TAGGED)" do
    expect(@tagged).to be_a(Hash), @tagged_run.err
    expect(@tagged["seen"]).to eq(["g tagged"])
  end

  it "lists only the focused example under the focus filter (FOCUSED)" do
    expect(@focused).to be_a(Hash), @focus_run.err
    expect(@focused["seen"]).to eq(["f focused"])
  end

  it "hands each example to example_started with its own metadata (METADATA)" do
    expect(@tagged).to be_a(Hash), @tagged_run.err
    expect(@tagged["seen"]).to eq(["g tagged"])
    expect(@tagged["kinds"]).to eq(["probe"])
  end
end

# Claim:    `rspec --dry-run` over a project one of whose spec files raises while it loads exits 1 (EXITS), and the
#           formatter's `dump_summary` reports one error outside examples (COUNTED).
# Scope:    real use: rspec-core 3.13.7, the probe formatter given as above, with no `failure_exit_code` setting.
# Relied on by: nmax-ratchet and nmax-real-guard refuse a listing from a run that exited non-zero, and one that
#           reports errors outside examples, so a spec file that didn't load can't drop its claims from a count
#           or a guard.
# Fails if: (EXITS, COUNTED) a dry run doesn't load spec files, or treats a load error as nothing (boom: no raise,
#           the file loading cleanly): exit 0 and a count of 0.
# Control:  COUNTED reads the count from the probe's own output, which must exist.
RSpec.describe "rspec --dry-run over a file that raises while it loads" do
  boom = "raise \"boom while loading\"\n"

  before(:context) do
    files = {
      "probe_formatter.rb" => PROBE_FORMATTER.call,
      "spec/a_spec.rb" => "RSpec.describe(\"g\") { it(\"x\") {} }\n",
      "spec/b_spec.rb" => boom
    }
    ChildRSpec.project(files) do |dir|
      @run = ChildRSpec.rspec(dir, "--dry-run", "--require", "./probe_formatter", "--format", "ProbeFormatter",
                              "--out", "probe.json")
      path = File.join(dir, "probe.json")
      @probe = File.file?(path) ? JSON.parse(File.read(path)) : nil
    end
  end

  it "exits 1 (EXITS)" do
    expect(@run.status.exitstatus).to eq(1), @run.out
  end

  it "reports one error outside examples to the formatter (COUNTED)" do
    expect(@probe).not_to be_nil, @run.err
    expect(@probe["errors"]).to eq(1)
  end
end
