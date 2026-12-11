# frozen_string_literal: true

require_relative "../support/child_rspec"

# The generated `nmax_assumption` example (the archive's ruby-wrapper plan,
# writer's call 5, RB6), through spawned child rspec runs under
# `require "nmax/rspec"`: it ends pending with the assumption's report, never
# passed, and the default formatter shows the report; nothing turns that
# pending into anything else (`:skip` metadata, which nmax moves to
# `:nmax_skip`, is refused; a hook's `skip` fails it, as it fails a claim's
# examples; `:pending` metadata leaves it pending with its report), and no
# red claim can pass for one (a body calling `skip` with an assumption's
# very report still fails). Reds: "As built: RB6".
RSpec.describe "the generated nmax_assumption example" do
  quota = <<~RUBY
    QUOTA = Nmax.assumption(:quota, about: "geo", statement: "quota exhaustion returns OVER_QUERY_LIMIT",
                                    context: "seen in the toy's logs,\\ntoy API v3")
  RUBY
  report = "nmax: assumption (a report, not a check)\n  about:     geo\n  statement: quota exhaustion returns " \
           "OVER_QUERY_LIMIT\n  context:   seen in the toy's logs,\n             toy API v3"
  helper = "require \"nmax/rspec\"\n"
  base = { ".rspec" => "--require spec_helper\n", "spec/spec_helper.rb" => helper, "spec/a_spec.rb" => quota }
  define_method(:report) { report }
  define_method(:helper) { helper }
  define_method(:base) { base }

  def example(run, name)
    found = run.examples&.find { |e| e["full_description"] == name }
    expect(found).not_to be_nil, "no example #{name} in #{run.examples&.map { |e| e['full_description'] }}:\n" \
                                 "#{run.out}\n#{run.err}"
    found
  end

  def outcome(run, name)
    e = example(run, name)
    [e["status"], e.dig("exception", "class"), e.dig("exception", "message").to_s, e["pending_message"]]
  end

  it "ends pending with the assumption's report, never passed, and the run passes" do
    ChildRSpec.project(base) do |dir|
      run = ChildRSpec.rspec(dir, listing: true)
      expect(outcome(run, "quota nmax_assumption")).to eq(["pending", nil, "", report])
      expect(run.status.exitstatus).to eq(0), run.err
    end
  end

  it "shows the report in the default formatter's output" do
    ChildRSpec.project(base) do |dir|
      out = ChildRSpec.rspec(dir).out.lines.map(&:rstrip)
      at = out.index("  1) quota nmax_assumption")
      expect(at).not_to be_nil, out.join("\n")
      expect(out.drop(at + 1).take(report.lines.length).map(&:strip)).to eq(["# #{report.lines.first.chomp}",
                                                                             *report.lines.drop(1).map(&:strip)])
    end
  end

  it "refuses :skip metadata (moved to :nmax_skip), failing the example, and leaves :pending metadata pending " \
     "with its report" do
    { skip: ["failed", "Nmax::Error", "nmax: quota nmax_assumption carries :skip metadata, under which RSpec " \
                                      "shows another note in place of its report; set it only on other examples " \
                                      "(skip those whose metadata has :nmax)", nil],
      pending: ["pending", nil, "", report] }.each do |key, want|
      marked = "RSpec.configure { |c| c.define_derived_metadata(nmax: :assumption) { |m| m[:#{key}] = \"later\" } }\n"
      ChildRSpec.project(base.merge("spec/spec_helper.rb" => helper + marked)) do |dir|
        run = ChildRSpec.rspec(dir, listing: true)
        expect([key, outcome(run, "quota nmax_assumption")]).to eq([key, want])
        expect([key, run.status.exitstatus]).to eq([key, key == :skip ? 1 : 0])
      end
    end
  end

  it "fails when a hook skips it, before its body (a before hook: the example; an around hook: the run) or after " \
     "it (an after hook, an around hook after run: the run), so another note never stands in for its report" do
    never = "nmax: quota nmax_assumption was skipped by a hook (\"later\"), so its report never showed"
    after = "nmax: quota nmax_assumption was skipped by a hook after its run (\"later\"), under which RSpec shows " \
            "the hook's note in place of its report"
    { before: ["c.before(:example, nmax: :assumption) { skip(\"later\") }", never],
      around: ["c.around(:example, nmax: :assumption) { |_e| skip(\"later\") }", never],
      after: ["c.after(:example, nmax: :assumption) { skip(\"later\") }", after],
      around_after: ["c.around(:example, nmax: :assumption) { |e| e.run\n skip(\"later\") }", after] }
      .each do |hook, (code, said)|
      files = base.merge("spec/spec_helper.rb" => "#{helper}RSpec.configure { |c| #{code} }\n")
      ChildRSpec.project(files) do |dir|
        run = ChildRSpec.rspec(dir, listing: true)
        expect([hook, run.status.exitstatus]).to eq([hook, 1])
        text = hook == :before ? outcome(run, "quota nmax_assumption")[2] : run.out + run.err
        expect([hook, text]).to match([hook, a_string_including(said)])
      end
    end
  end

  it "keeps a red claim whose body calls skip with an assumption's very report failed, not pending" do
    claim = <<~RUBY
      GEO = Nmax.subject(about: "geo", real: -> { 1 }, unreachable: -> { 0 })
      ONE = Nmax.stand_in(GEO, :one) { 1 }
      RED = Nmax.claim(GEO, :red, statement: "one is one", scope: "a toy", version: :any, control: :none,
                                  faithful: [], fails_if: [ONE]) do |v, t|
        t.asserting { expect(v).to eq(1) }
        skip(Nmax::Native.assumption_report(QUOTA.about, QUOTA.statement, QUOTA.context))
      end
    RUBY
    ChildRSpec.project(base.merge("spec/a_spec.rb" => quota + claim)) do |dir|
      run = ChildRSpec.rspec(dir, listing: true)
      status, klass, message, pending = outcome(run, "red nmax_fast")
      expect([status, klass, pending]).to eq(["failed", "Nmax::Error", nil])
      expect(message).to start_with("nmax: red nmax_fast: its body called skip (#{report.inspect})")
      expect(outcome(run, "quota nmax_assumption")).to eq(["pending", nil, "", report])
    end
  end

  it "fails the run when an after hook skips a red claim's nmax_fast with an assumption's very report, its own " \
     "assumption left pending" do
    claim = <<~RUBY
      GEO = Nmax.subject(about: "geo", real: -> { 1 }, unreachable: -> { 0 })
      ONE = Nmax.stand_in(GEO, :one) { 1 }
      RED = Nmax.claim(GEO, :red, statement: "one is one", scope: "a toy", version: :any, control: :none,
                                  faithful: [], fails_if: [ONE]) { |v, t| t.asserting { expect(v).to eq(1) } }
    RUBY
    hook = "RSpec.configure { |c| c.after(:example, nmax: :fast) { skip(Nmax::Native.assumption_report(" \
           "QUOTA.about, QUOTA.statement, QUOTA.context)) } }\n"
    ChildRSpec.project(base.merge("spec/a_spec.rb" => quota + claim + hook)) do |dir|
      run = ChildRSpec.rspec(dir, listing: true)
      expect(run.status.exitstatus).to eq(1)
      expect(run.out + run.err).to include("nmax: red nmax_fast was skipped by a hook after its run " \
                                           "(#{report.inspect}), under which RSpec reports it pending")
      expect(run.out + run.err).not_to include("nmax: quota nmax_assumption was")
      expect(outcome(run, "quota nmax_assumption")).to eq(["pending", nil, "", report])
    end
  end
end
