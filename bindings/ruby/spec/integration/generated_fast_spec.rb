# frozen_string_literal: true

require_relative "../support/child_rspec"

# The generated `nmax_fast` example (the archive's ruby-wrapper plan,
# writer's calls 2, 3 and 5; RB4's report), through spawned child rspec runs
# on fixture projects under `require "nmax/rspec"`: a red claim fails with
# Nmax::Red, its text the core's, and its run names on stderr; a passing
# claim's notes reach stderr; a second attempt fails; `:aggregate_failures`
# is refused; reruns by `--only-failures` and by a line run the claim again,
# alone; the body runs on the example, so `config.include` helpers reach it
# and an enclosing describe's `let` doesn't.
RSpec.describe "the generated nmax_fast example" do
  geo = <<~RUBY
    module GeoSupport
      Geo = Struct.new(:known, :nowhere) do
        def answer(address) = address == "nowhere" ? nowhere : known
      end
      GEO = Nmax.subject(about: "toy:geo", real: -> { Geo.new("OK", "ZERO_RESULTS") }, unreachable: -> { Geo.new(nil, nil) })
      OK = Nmax.stand_in(GEO, :ok) { Geo.new("OK", "ZERO_RESULTS") }
      ZERO = Nmax.stand_in(GEO, :zero) { Geo.new("ZERO_RESULTS", "ZERO_RESULTS") }
      COMMON = { statement: "a known address returns OK", scope: "a toy", version: :any, control: :none,
                 faithful: [OK], fails_if: [ZERO] }.freeze
    end
  RUBY
  helper = "require \"nmax/rspec\"\nrequire_relative \"support/geo\"\n"
  base = { ".rspec" => "--require spec_helper\n", "spec/spec_helper.rb" => helper, "spec/support/geo.rb" => geo }
  # A claim on GEO with COMMON's options: `body` its body's code, `more` its extra options.
  claim = lambda do |name, body, more = ""|
    "#{name.upcase} = Nmax.claim(GeoSupport::GEO, :#{name}, **GeoSupport::COMMON#{more}) do |g, t|\n  #{body}\nend\n"
  end
  green_body = "t.asserting { expect(g.answer(\"1600 Amphitheatre Parkway\")).to eq(\"OK\") }"
  define_method(:base) { base }
  define_method(:claim) { claim }
  define_method(:green_body) { green_body }
  # Warnings off (`-W0`, under which Kernel#warn prints nothing): nmax's stderr lines must still print.
  quiet = { "RUBYOPT" => "#{ENV.fetch('RUBYOPT', '')} -W0" }.freeze
  define_method(:quiet) { quiet }

  def example(run, name)
    found = run.examples&.find { |e| e["full_description"] == name }
    expect(found).not_to be_nil, "no example #{name} in #{run.examples&.map { |e| e['full_description'] }}:\n#{run.err}"
    found
  end

  def failure(run, name)
    e = example(run, name)
    [e["status"], e.dig("exception", "class"), e.dig("exception", "message").to_s]
  end

  it "passes a green claim and fails a red one with Nmax::Red, the core's text, printing its run names" do
    files = base.merge("spec/a_spec.rb" => claim["green", green_body] + claim["red", "nil"])
    ChildRSpec.project(files) do |dir|
      run = ChildRSpec.rspec(dir, listing: true, env: quiet)
      expect(example(run, "green nmax_fast")["status"]).to eq("passed")
      status, klass, message = failure(run, "red nmax_fast")
      expect([status, klass]).to eq(["failed", "Nmax::Red"])
      expect(message).to start_with("a known address returns OK\n  scope: a toy\n  version: any\n")
      expect(message).to include("faithful stand-in ok: needs a pass, got not reached").and include("nmax: red: runs")
      expect(run.err.lines.map(&:chomp)).to include("nmax: red: faithful stand-in ok", "nmax: red: wrong-world " \
                                                                                       "stand-in zero")
      expect(run.err).not_to include("nmax: green: faithful stand-in ok")
    end
  end

  it "prints a passing claim's fast tier's note and site note to stderr" do
    perturbed = "PERTURBED = Nmax.perturbation(GeoSupport::GEO, :perturbed) { |real| real }\n"
    noted = claim["noted", "t.clause(:KNOWN) { expect(g.answer(\"a\")).to eq(\"OK\") }\n  " \
                           "t.clause(:KNOWN) { expect(1).to eq(1) }\n  t.clause(:OTHER) { nil }",
                  ".merge(statement: nil).compact, clauses: { KNOWN: \"k\", OTHER: \"o\" }, " \
                  "fails_if: { KNOWN: [GeoSupport::ZERO], OTHER: [PERTURBED] }"]
    ChildRSpec.project(base.merge("spec/a_spec.rb" => perturbed + noted)) do |dir|
      run = ChildRSpec.rspec(dir, listing: true, env: quiet)
      expect(example(run, "noted nmax_fast")["status"]).to eq("passed")
      expect(run.err.lines.map(&:chomp)).to include(
        "nmax: noted: clause OTHER: wrong world only in the real tier",
        "nmax: noted: clause KNOWN: the assertion at spec/a_spec.rb:4 failed in no wrong world of this tier"
      )
    end
  end

  it "fails a second attempt of the example, as a retry plugin would make, with its text" do
    flip = <<~RUBY
      FLIPS = [0]
      FLIP = Nmax.stand_in(GeoSupport::GEO, :flip) do
        FLIPS[0] += 1
        FLIPS[0] == 1 ? GeoSupport::Geo.new("OK", "OK") : GeoSupport::Geo.new("ZERO_RESULTS", "ZERO_RESULTS")
      end
    RUBY
    retrying = "RSpec.configure do |c|\n  c.around do |ex|\n    ex.run\n    " \
               "ex.example.instance_variable_set(:@exception, nil)\n    ex.run\n  end\nend\n"
    files = base.merge("spec/spec_helper.rb" => helper + retrying,
                       "spec/a_spec.rb" => flip + claim["flipped", green_body, ", fails_if: [FLIP]"])
    ChildRSpec.project(files) do |dir|
      run = ChildRSpec.rspec(dir, listing: true)
      expect(failure(run, "flipped nmax_fast")).to eq(
        ["failed", "Nmax::Error", "nmax: flipped nmax_fast ran a second time (a retry plugin?); a retry could turn " \
                                  "a red claim green"]
      )
    end
  end

  it "refuses to start under :aggregate_failures, and leaves other examples to it" do
    aggregated = "RSpec.configure { |c| c.define_derived_metadata { |m| m[:aggregate_failures] = true } }\n"
    plain = "RSpec.describe(\"plain\") { it(\"passes\") { expect(1).to eq(1) } }\n"
    files = base.merge("spec/spec_helper.rb" => helper + aggregated,
                       "spec/a_spec.rb" => "#{claim['aggregated', green_body]}#{plain}")
    ChildRSpec.project(files) do |dir|
      run = ChildRSpec.rspec(dir, listing: true)
      expect(failure(run, "aggregated nmax_fast")).to eq(
        ["failed", "Nmax::Error", "nmax: aggregated nmax_fast carries :aggregate_failures, under which a failing " \
                                  "expect inside t.clause doesn't raise, so the clause would read as passed; set it " \
                                  "only on other examples (skip those whose metadata has :nmax)"]
      )
      expect(example(run, "plain passes")["status"]).to eq("passed")
    end
  end

  # RSpec files whatever fails an example marked pending as its pending
  # exception: the run would pass with the red claim "pending".
  it "fails the example, not pending, when a body calls skip or pending" do
    known = "g.answer(\"1600 Amphitheatre Parkway\") == \"OK\""
    bodies = claim["skip_body", "skip(\"later\") unless #{known}\n  #{green_body}"] +
             claim["pending_body", "pending(\"later\")\n  nil"] +
             claim["skip_asserting", "t.asserting do\n    skip(\"later\") unless #{known}\n    " \
                                     "expect(g.answer(\"x\")).to eq(\"OK\")\n  end"] +
             claim["pending_raise", "pending(\"later\")\n  raise Exception, \"boom\""]
    ChildRSpec.project(base.merge("spec/a_spec.rb" => bodies)) do |dir|
      run = ChildRSpec.rspec(dir, listing: true)
      expect(run.success?).to be(false)
      [%w[skip_body skip], %w[pending_body pending], %w[skip_asserting skip]].each do |name, how|
        status, klass, message = failure(run, "#{name} nmax_fast")
        expect([status, klass]).to eq(["failed", "Nmax::Error"])
        expect(message).to start_with(
          "nmax: #{name} nmax_fast: its body called #{how} (\"later\"), under which RSpec reports a red claim as " \
          "pending and the run passes; a claim can't be skipped from its body\n\na known address returns OK\n"
        )
      end
      # An Exception propagates from the runs, with no report to add.
      expect(failure(run, "pending_raise nmax_fast")).to eq(
        ["failed", "Nmax::Error", "nmax: pending_raise nmax_fast: its body called pending (\"later\"), under which " \
                                  "RSpec reports a red claim as pending and the run passes; a claim can't be skipped " \
                                  "from its body"]
      )
    end
  end

  it "refuses to run under :pending or :skip metadata, failing the example" do
    %i[pending skip].each do |key|
      marked = "RSpec.configure { |c| c.define_derived_metadata(nmax: :fast) { |m| m[:#{key}] = \"later\" } }\n"
      files = base.merge("spec/spec_helper.rb" => helper + marked, "spec/a_spec.rb" => claim["marked", "nil"])
      ChildRSpec.project(files) do |dir|
        run = ChildRSpec.rspec(dir, listing: true)
        expect(run.success?).to be(false)
        expect(failure(run, "marked nmax_fast")).to eq(
          ["failed", "Nmax::Error", "nmax: marked nmax_fast carries :#{key} metadata, under which RSpec reports a " \
                                    "red claim as pending and the run passes; set it only on other examples (skip " \
                                    "those whose metadata has :nmax)"]
        )
      end
    end
  end

  # A hook's mark, unlike metadata, is set after the example is defined.
  define_method(:marked_by) do |hook|
    files = base.merge("spec/spec_helper.rb" => "#{helper}RSpec.configure { |c| #{hook} }\n",
                       "spec/a_spec.rb" => claim["marked", "nil"])
    ChildRSpec.project(files) { |dir| ChildRSpec.rspec(dir, listing: true) }
  end

  it "fails the example when a before hook calls skip, so its claim never runs" do
    run = marked_by("c.before(nmax: :fast) { skip(\"later\") }")
    expect(run.success?).to be(false)
    expect(failure(run, "marked nmax_fast")).to eq(
      ["failed", "Nmax::Error", "nmax: marked nmax_fast was skipped by a hook (\"later\"), so its claim never ran, " \
                                "and RSpec would report it pending and pass the run; skip only other examples " \
                                "(those whose metadata has no :nmax)"]
    )
  end

  it "fails the run when an around hook calls skip, so the claim never runs" do
    run = marked_by("c.around(nmax: :fast) { |_ex| skip(\"later\") }")
    expect(run.success?).to be(false)
    expect(run.out).to include("nmax: marked nmax_fast was skipped by a hook (\"later\"), so its claim never ran, " \
                               "and RSpec would report it pending and pass the run; skip only other examples " \
                               "(those whose metadata has no :nmax)")
  end

  # A skip after the body: RSpec files the red claim's Nmax::Red as the
  # pending exception, so the run would pass (RB5 review's S1).
  [["an after", "c.after(nmax: :fast) { skip(\"later\") }"],
   ["an around", "c.around(nmax: :fast) { |ex| ex.run\n skip(\"later\") }"]].each do |what, hook|
    it "fails the run when #{what} hook calls skip after the red claim ran" do
      run = marked_by(hook)
      expect([run.success?, run.out]).to match(
        [false, include("nmax: marked nmax_fast was skipped by a hook after its run (\"later\"), under which RSpec " \
                        "reports it pending whatever its claim found, and passes the run; skip only other examples " \
                        "(those whose metadata has no :nmax)")]
      ), "#{hook}: #{run.out}"
    end
  end

  it "names a before hook's pending, not metadata, when it refuses to start" do
    run = marked_by("c.before(nmax: :fast) { pending(\"later\") }")
    expect(failure(run, "marked nmax_fast")).to eq(
      ["failed", "Nmax::Error", "nmax: marked nmax_fast was marked pending by a hook (\"later\"), under which RSpec " \
                                "reports a red claim as pending and the run passes; call pending only in other " \
                                "examples (those whose metadata has no :nmax)"]
    )
  end

  it "lets a SystemExit or an Interrupt through after a pending in the body" do
    leave = lambda do |name, how|
      ChildRSpec.project(base.merge("spec/a_spec.rb" => claim[name, how])) { |dir| ChildRSpec.rspec(dir) }
    end
    exits = leave["leaving", "pending(\"later\")\n  exit(7)"]
    expect(exits.status.exitstatus).to eq(7)
    expect(exits.err + exits.out).not_to include("its body called")
    stops = leave["stopping", "pending(\"later\")\n  raise Interrupt"]
    expect(stops.err + stops.out).to include("Interrupt")
    expect(stops.err + stops.out).not_to include("its body called")
  end

  it "runs the body on the example: config.include helpers reach it, an enclosing describe's let doesn't" do
    helpers = "module Answers\n  def expected_answer = \"OK\"\nend\nRSpec.configure { |c| c.include(Answers) }\n"
    inside = "RSpec.describe(\"outer\") do\n  let(:address) { \"1600 Amphitheatre Parkway\" }\n  " \
             "#{claim['with_let', 't.asserting { expect(g.answer(address)).to eq("OK") }']}  " \
             "it(\"is ordinary\") { expect(address).to start_with(\"1600\") }\nend\n"
    files = base.merge("spec/spec_helper.rb" => helper + helpers,
                       "spec/a_spec.rb" => claim["helped", "t.asserting { expect(g.answer(\"x\")).to " \
                                                           "eq(expected_answer) }"] + inside)
    ChildRSpec.project(files) do |dir|
      run = ChildRSpec.rspec(dir, listing: true)
      expect(example(run, "helped nmax_fast")["status"]).to eq("passed")
      expect(example(run, "outer is ordinary")["status"]).to eq("passed")
      status, _, message = failure(run, "with_let nmax_fast")
      expect([status, message]).to match(["failed", /NameError: undefined local variable or method .address./])
    end
  end

  describe "reruns" do
    support = <<~RUBY
      require_relative "geo"
      module SupportClaims
        RED = Nmax.claim(GeoSupport::GEO, :support_red, **GeoSupport::COMMON) { |_g, _t| nil }
      end
    RUBY
    support_line = 3
    # Required only by a spec file (rspec-rails' layout), not by spec_helper.
    required = support.sub("SupportClaims", "RequiredClaims").sub(":support_red", ":required_red")
    rerun_files = {
      "spec/support/claims.rb" => support,
      "spec/support/required.rb" => required,
      "spec/a_spec.rb" => "require_relative \"support/required\"\n" \
                          "#{claim['top_red', 'nil']}#{claim['top_green', green_body]}",
      "spec/e_spec.rb" => "RSpec.describe(\"outer\") do\n  #{claim['inner_red', 'nil']}  " \
                          "it(\"is ordinary\") { expect(1).to eq(1) }\nend\n"
    }
    reds = ["inner_red nmax_fast", "required_red nmax_fast", "support_red nmax_fast", "top_red nmax_fast"]
    # spec/support/claims.rb is required from spec_helper, before the spec files load.
    persist = "RSpec.configure { |c| c.example_status_persistence_file_path = \"status.txt\" }\n" \
              "require_relative \"support/claims\"\n"
    define_method(:layout) { base.merge(rerun_files).merge("spec/spec_helper.rb" => helper + persist) }
    define_method(:reds) { reds }

    def red_texts(run)
      run.examples.select { |e| e["status"] == "failed" }
         .map { |e| [e["full_description"], e.dig("exception", "class")] }.sort
    end

    it "gives every example its own ID, and reruns exactly the red claims by --only-failures, still red" do
      ChildRSpec.project(layout) do |dir|
        first = ChildRSpec.rspec(dir, listing: true)
        ids = first.examples&.map { |e| e["id"] }
        expect(ids&.length).to eq(6), first.err
        expect(ids.uniq.length).to eq(ids.length), "shared IDs: #{first.examples.map do |e|
          [e['full_description'],
           e['id']]
        end}"
        expect(red_texts(first)).to eq(reds.map { |r| [r, "Nmax::Red"] })
        again = ChildRSpec.rspec(dir, "--only-failures", listing: true)
        expect(again.examples&.map { |e| e["full_description"] }&.sort).to eq(reds)
        expect(red_texts(again)).to eq(reds.map { |r| [r, "Nmax::Red"] })
      end
    end

    def ran(run)
      run.examples&.map { |e| [e["full_description"], e["status"], e.dig("exception", "class")] }
    end

    it "reruns a support file's claim alone by its declaration's line" do
      ChildRSpec.project(layout) do |dir|
        run = ChildRSpec.rspec(dir, "spec/support/claims.rb:#{support_line}", listing: true)
        expect(ran(run)).to eq([["support_red nmax_fast", "failed", "Nmax::Red"]])
      end
    end

    it "prints a rerun line at its declaration for a claim in a support file only a spec file requires" do
      ChildRSpec.project(layout) do |dir|
        first = ChildRSpec.rspec(dir)
        rerun = first.out.lines.grep(/# required_red nmax_fast$/)
        expect(rerun).to eq(["rspec ./spec/support/required.rb:#{support_line} # required_red nmax_fast\n"])
        again = ChildRSpec.rspec(dir, rerun.first.split[1], listing: true)
        expect(ran(again)&.sort).to eq([["required_red nmax_fast", "failed", "Nmax::Red"],
                                        ["support_red nmax_fast", "failed", "Nmax::Red"]])
      end
    end

    # RSpec's --only-failures loads only the spec files with failures, when
    # any match its pattern (b_spec here), so required.rb wouldn't load.
    it "fails an --only-failures run loudly, naming the red claim, when only a passing spec file requires its file" do
      statuses = "RSpec.configure { |c| c.example_status_persistence_file_path = \"status.txt\" }\n"
      passing = "RSpec.describe(\"a\") { it(\"passes\") { expect(1).to eq(1) } }\n"
      lone = base.merge(
        "spec/spec_helper.rb" => helper + statuses,
        "spec/support/required.rb" => rerun_files.fetch("spec/support/required.rb"),
        "spec/a_spec.rb" => "require_relative \"support/required\"\n#{passing}",
        "spec/b_spec.rb" => claim["top_red", "nil"]
      )
      ChildRSpec.project(lone) do |dir|
        first = ChildRSpec.rspec(dir, listing: true)
        expect(red_texts(first)).to eq([["required_red nmax_fast", "Nmax::Red"], ["top_red nmax_fast", "Nmax::Red"]])
        again = ChildRSpec.rspec(dir, "--only-failures", listing: true)
        expect(again.success?).to be(false)
        expect(again.err + again.out).to include("nmax: --only-failures: ./spec/support/required.rb[1:1] failed " \
                                                 "in the last run, but no spec file this run loads " \
                                                 "./spec/support/required.rb")
      end
    end

    # RSpec runs every example of a file given no line whole, so the claims
    # of support files spec_helper requires run beside the line's claim.
    it "reruns a claim inside a describe by its declaration's line, once, beside the support files' claims" do
      ChildRSpec.project(layout) do |dir|
        run = ChildRSpec.rspec(dir, "spec/e_spec.rb:2", listing: true)
        expect(ran(run)&.sort).to eq([["inner_red nmax_fast", "failed", "Nmax::Red"],
                                      ["support_red nmax_fast", "failed", "Nmax::Red"]])
      end
    end
  end
end
