# frozen_string_literal: true

require_relative "../support/child_rspec"

# What a reporter listener registered in a `before(:suite)` hook gets, as
# nmax-real-guard's record (Nmax::GuardRecord, installed by nmax/rspec under
# NMAX_GUARD_REPORT) relies on it (the archive's ruby-wrapper plan, RB6's
# trusted base), through a spawned child rspec on a fixture project, with
# this bundle's rspec-core 3.13.7 under Ruby 3.3.5. The probe appends a line
# per notification to probe.txt, as nmax's record does. The block's locals
# are the setup as nmax uses it; a clause's red is the block run with one set
# to its Fails-if world (a patch, reverted).

# Claim:    a listener registered with `RSpec.configuration.reporter.register_listener(listener, :example_finished)`
#           in a `before(:suite)` hook gets `example_finished` for every example the run runs (EVERY), each
#           example's `execution_result.status` then `:passed`, `:failed` or `:pending` as it finished (STATUS),
#           and the formatters the project configured print as they would without it (ALONE).
# Scope:    real use: rspec-core 3.13.7, a project whose `.rspec` sets `--format documentation`, run with no
#           formatter option, the hook in spec_helper as nmax/rspec's is; one example of each status.
# Relied on by: nmax-real-guard: every real-tier example the listing holds must have finished passed in the run,
#           as the record says; and the consumer's output stays theirs (the plan's red: a record added as a
#           command-line formatter replaces `.rspec`'s).
# Fails if: (EVERY) the listener is registered too late to hear the examples (hook: `after(:suite)`): no line;
#           (STATUS) the status isn't set when the listener hears of it (event: `:example_started`, where it
#           isn't): the statuses are empty; (ALONE) the record is given as a `--format` on the command line
#           (as_formatter: true), which replaces `.rspec`'s formatters: the documentation lines are missing.
#           Not modelled: a consumer formatter that reads the reporter's listeners (none of RSpec's own does).
# Control:  EVERY and STATUS assert the three examples by name, so an empty record can't pass them.
RSpec.describe "a reporter listener registered in before(:suite)" do
  hook = "before"
  event = ":example_finished"
  as_formatter = false

  before(:context) do
    probe = <<~RUBY
      class Probe
        RSpec::Core::Formatters.register self, #{event}
        def initialize(_output = nil) = nil
        def #{event.delete(':')}(notification)
          e = notification.example
          File.open("probe.txt", "a") { |f| f.puts("\#{e.description}=\#{e.execution_result.status}") }
        end
      end
    RUBY
    register = "RSpec.configure { |c| c.#{hook}(:suite) { c.reporter.register_listener(Probe.new, #{event}) } }\n"
    files = {
      ".rspec" => "--require spec_helper\n--format documentation\n",
      "probe.rb" => probe,
      "spec/spec_helper.rb" => "require_relative \"../probe\"\n#{register unless as_formatter}",
      "spec/a_spec.rb" => "RSpec.describe(\"grp\") do\n  it(\"passes\") {}\n  " \
                          "it(\"fails\") { expect(1).to eq(2) }\n  it(\"skips\") { skip(\"later\") }\nend\n"
    }
    ChildRSpec.project(files) do |dir|
      formatter = as_formatter ? ["--require", "./probe", "--format", "Probe", "--out", "ignored.txt"] : []
      @run = ChildRSpec.rspec(dir, "--order", "defined", *formatter)
      path = File.join(dir, "probe.txt")
      @lines = File.file?(path) ? File.read(path).lines(chomp: true) : []
    end
  end

  it "hears every example run (EVERY)" do
    expect(@lines.map { |l| l.split("=").first }).to eq(%w[passes fails skips]), @run.err
  end

  it "hears each example's status as it finished (STATUS)" do
    expect(@lines).to eq(%w[passes=passed fails=failed skips=pending]), @run.err
  end

  it "leaves the configured formatter's output alone (ALONE)" do
    lines = @run.out.lines.map(&:rstrip)
    expect(lines).to include("grp", "  passes", "  fails (FAILED - 1)", "  skips (PENDING: later)")
  end
end
