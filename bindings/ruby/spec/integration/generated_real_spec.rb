# frozen_string_literal: true

require_relative "../support/child_rspec"

# The generated `nmax_real` example (the archive's ruby-wrapper plan,
# writer's call 5, RB5), through spawned child rspec runs under
# `require "nmax/rspec"` with NMAX_REAL=1: a green claim prints its version
# note, then its block of runs once (V1), then its notes; a red one fails
# with Nmax::Red holding the block; `:pending` and `:skip` metadata are
# refused, as `nmax_fast` refuses them; and no `skip` or `pending`, from a
# hook or from anything the real tier runs, can turn a red claim pending
# (RB4's B1). Reds: "As built: RB5".
RSpec.describe "the generated nmax_real example" do
  geo = <<~RUBY
    module GeoSupport
      Geo = Struct.new(:status)
      GEO = Nmax.subject(about: "toy:geo", real: -> { Geo.new(200) }, unreachable: -> { Geo.new(503) })
      OK = Nmax.stand_in(GEO, :ok) { Geo.new(200) }
      DOWN = Nmax.perturbation(GEO, :down) { |_real| Geo.new(500) }
      SAME = Nmax.perturbation(GEO, :same) { |real| Geo.new(real.status) }
      COMMON = { statement: "the status is 200", scope: "a toy", version: "=1.0", control: :none,
                 faithful: [OK] }.freeze
    end
  RUBY
  helper = "require \"nmax/rspec\"\nrequire_relative \"support/geo\"\n"
  base = { ".rspec" => "--require spec_helper\n", "spec/spec_helper.rb" => helper, "spec/support/geo.rb" => geo }
  body = "t.asserting { expect(g.status).to eq(200) }"
  # A claim on GEO with COMMON's options, its wrong world `world`.
  claim = lambda do |name, world, code = body|
    "#{name.upcase} = Nmax.claim(GeoSupport::GEO, :#{name}, **GeoSupport::COMMON, fails_if: [GeoSupport::#{world}]) " \
      "do |g, t|\n  #{code}\nend\n"
  end
  real = { "NMAX_REAL" => "1" }.freeze
  define_method(:base) { base }
  define_method(:helper) { helper }
  define_method(:claim) { claim }
  define_method(:real) { real }

  def example(run, name)
    found = run.examples&.find { |e| e["full_description"] == name }
    expect(found).not_to be_nil, "no example #{name} in #{run.examples&.map { |e| e['full_description'] }}:\n#{run.err}"
    found
  end

  def failure(run, name)
    e = example(run, name)
    [e["status"], e.dig("exception", "class"), e.dig("exception", "message").to_s]
  end

  it "prints a green claim's version note, then its block of runs once, and fails a red one with Nmax::Red, " \
     "its block in the message and not on stderr" do
    files = base.merge("spec/a_spec.rb" => claim["green", "DOWN"] + claim["red", "SAME"])
    ChildRSpec.project(files) do |dir|
      run = ChildRSpec.rspec(dir, "--order", "defined", listing: true, env: real)
      expect(example(run, "green nmax_real")["status"]).to eq("passed")
      lines = run.err.lines.map(&:chomp)
      note = lines.index("nmax: green: version not checked: toy:geo has no version probe; the claim says =1.0")
      block = lines.index("nmax: green: runs")
      expect([note, block]).to all(be_an(Integer)), run.err
      expect(note).to be < block
      expect(lines[block + 1]).to eq("  the real system: a pass")
      expect(lines.count("nmax: green: runs")).to eq(1)
      status, klass, message = failure(run, "red nmax_real")
      expect([status, klass]).to eq(["failed", "Nmax::Red"])
      expect(message).to include("perturbation same in the claim's process: needs an assertion failure, got a pass")
        .and include("nmax: red: runs\n")
      expect(lines).not_to include("nmax: red: runs")
      expect(lines).to include("nmax: red: the real system", "nmax: red: perturbation same in the claim's process")
    end
  end

  it "isn't defined without NMAX_REAL=1, and runs the real tier with it" do
    files = base.merge("spec/a_spec.rb" => claim["green", "DOWN"])
    ChildRSpec.project(files) do |dir|
      without = ChildRSpec.rspec(dir, listing: true)
      with = ChildRSpec.rspec(dir, listing: true, env: real)
      expect(without.examples&.map { |e| [e["full_description"], e["status"]] }).to eq([["green nmax_fast", "passed"]])
      expect(with.examples&.map { |e| [e["full_description"], e["status"]] }&.sort)
        .to eq([["green nmax_fast", "passed"], ["green nmax_real", "passed"]])
    end
  end

  it "refuses to run under :pending or :skip metadata, failing the example" do
    %i[pending skip].each do |key|
      marked = "RSpec.configure { |c| c.define_derived_metadata(nmax: :real) { |m| m[:#{key}] = \"later\" } }\n"
      files = base.merge("spec/spec_helper.rb" => helper + marked, "spec/a_spec.rb" => claim["marked", "DOWN"])
      ChildRSpec.project(files) do |dir|
        run = ChildRSpec.rspec(dir, listing: true, env: real)
        expect(run.success?).to be(false)
        expect(failure(run, "marked nmax_real")).to eq(
          ["failed", "Nmax::Error", "nmax: marked nmax_real carries :#{key} metadata, under which RSpec reports a " \
                                    "red claim as pending and the run passes; set it only on other examples (skip " \
                                    "those whose metadata has :nmax)"]
        )
      end
    end
  end

  define_method(:hooked) do |hook|
    files = base.merge("spec/spec_helper.rb" => "#{helper}RSpec.configure { |c| #{hook} }\n",
                       "spec/a_spec.rb" => claim["marked", "SAME"])
    ChildRSpec.project(files) { |dir| ChildRSpec.rspec(dir, listing: true, env: real) }
  end

  it "fails the example when a before hook calls skip, and the run when an around hook does" do
    before = hooked("c.before(nmax: :real) { skip(\"later\") }")
    expect(before.success?).to be(false)
    expect(failure(before, "marked nmax_real")).to eq(
      ["failed", "Nmax::Error", "nmax: marked nmax_real was skipped by a hook (\"later\"), so its claim never ran, " \
                                "and RSpec would report it pending and pass the run; skip only other examples " \
                                "(those whose metadata has no :nmax)"]
    )
    around = hooked("c.around(nmax: :real) { |_ex| skip(\"later\") }")
    expect(around.success?).to be(false)
    expect(around.out).to include("nmax: marked nmax_real was skipped by a hook (\"later\"), so its claim never ran, " \
                                  "and RSpec would report it pending and pass the run")
  end

  # A skip after the body: RSpec files the red claim's Nmax::Red as the
  # pending exception, so the run would pass (the review's S1).
  [["an after", "c.after(nmax: :real) { skip(\"later\") }"],
   ["an around", "c.around(nmax: :real) { |ex| ex.run\n skip(\"later\") }"]].each do |what, hook|
    it "fails the run when #{what} hook calls skip after the red claim ran" do
      run = hooked(hook)
      expect([run.success?, run.out]).to match(
        [false, include("nmax: marked nmax_real was skipped by a hook after its run (\"later\"), under which RSpec " \
                        "reports it pending whatever its claim found, and passes the run; skip only other examples " \
                        "(those whose metadata has no :nmax)")]
      ), "#{hook}: #{run.out}"
    end
  end

  # RSpec files whatever fails an example marked pending as its pending
  # exception, so each of these would pass the run with a red claim pending.
  it "fails the example, not pending, when real, the probe, a control, a body, a factory or close calls skip " \
     "or pending" do
    paths = <<~RUBY
      Geo = GeoSupport::Geo
      # RSpec's own skip and pending, on the running example, as a consumer's helper would reach them.
      def later_skip = RSpec.current_example.example_group_instance.skip("later")
      Closing = Struct.new(:status) do
        def close = later_skip
      end
      COMMON = { statement: "the status is 200", scope: "a toy", version: :any }.freeze
      def asserted(g, t) = t.asserting { expect(g.status).to eq(200) }

      R = Nmax.subject(about: "toy:r", real: -> { later_skip }, unreachable: -> { Geo.new(503) })
      Nmax.claim(R, :real_skips, **COMMON, control: :none, faithful: [Nmax.stand_in(R, :r_ok) { Geo.new(200) }],
                                 fails_if: [Nmax.perturbation(R, :r_down) { |_r| Geo.new(500) }]) { |g, t| asserted(g, t) }

      P = Nmax.subject(about: "toy:p", real: -> { Geo.new(200) }, unreachable: -> { Geo.new(503) },
                       version_probe: ->(_v) { later_skip })
      Nmax.claim(P, :probe_skips, **COMMON, control: :none, faithful: [Nmax.stand_in(P, :p_ok) { Geo.new(200) }],
                                  fails_if: [Nmax.perturbation(P, :p_down) { |_r| Geo.new(500) }]) { |g, t| asserted(g, t) }

      K = Nmax.subject(about: "toy:k", real: -> { Geo.new(200) }, unreachable: -> { Geo.new(503) })
      K_OK = Nmax.stand_in(K, :k_ok) { Geo.new(200) }
      K_DOWN = Nmax.stand_in(K, :k_down) { Geo.new(500) }
      SKIPPING_CONTROL = Nmax.claim(K, :skipping_control, **COMMON, control: :none, faithful: [K_OK],
                                                         fails_if: [K_DOWN]) do |g, t|
        skip("later") if RSpec.current_example.metadata[:nmax] == :real
        asserted(g, t)
      end
      Nmax.claim(K, :control_skips, **COMMON, control: SKIPPING_CONTROL, faithful: [K_OK],
                                    fails_if: [Nmax.perturbation(K, :k_p) { |_r| Geo.new(500) }]) { |g, t| asserted(g, t) }

      B = Nmax.subject(about: "toy:b", real: -> { Geo.new(200) }, unreachable: -> { Geo.new(503) })
      Nmax.claim(B, :body_pends, **COMMON, control: :none, faithful: [Nmax.stand_in(B, :b_ok) { Geo.new(200) }],
                                 fails_if: [Nmax.perturbation(B, :b_same) { |r| Geo.new(r.status) }]) do |g, t|
        pending("later") if RSpec.current_example.metadata[:nmax] == :real
        asserted(g, t)
      end

      F = Nmax.subject(about: "toy:f", real: -> { Geo.new(200) }, unreachable: -> { Geo.new(503) })
      Nmax.claim(F, :factory_skips, **COMMON, control: :none, faithful: [Nmax.stand_in(F, :f_ok) { Geo.new(200) }],
                                    fails_if: [Nmax.perturbation(F, :f_down) { |_r| later_skip }]) { |g, t| asserted(g, t) }

      C = Nmax.subject(about: "toy:c", real: -> { Closing.new(200) }, unreachable: -> { Geo.new(503) })
      Nmax.claim(C, :close_skips, **COMMON, control: :none, faithful: [Nmax.stand_in(C, :c_ok) { Geo.new(200) }],
                                  fails_if: [Nmax.perturbation(C, :c_down) { |_r| Geo.new(500) }]) { |g, t| asserted(g, t) }
    RUBY
    ChildRSpec.project(base.merge("spec/a_spec.rb" => paths)) do |dir|
      run = ChildRSpec.rspec(dir, listing: true, env: real)
      names = %w[real_skips probe_skips control_skips body_pends factory_skips close_skips]
      got = names.map { |n| [n, *failure(run, "#{n} nmax_real").first(2)] }
      expect(got).to eq(names.map { |n| [n, "failed", "Nmax::Error"] }), run.out
      expect(run.success?).to be(false)
      names.each do |n|
        how = n == "body_pends" ? "pending" : "skip"
        expect(failure(run, "#{n} nmax_real").last).to start_with(
          "nmax: #{n} nmax_real: its runs called #{how} (\"later\") (in real, its version probe, a factory, a body " \
          "or close), under which RSpec reports a red claim as pending and the run passes; a claim can't be " \
          "skipped from its runs\n\n"
        )
      end
    end
  end
end
