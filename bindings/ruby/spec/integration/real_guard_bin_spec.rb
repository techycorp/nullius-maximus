# frozen_string_literal: true

require_relative "../support/child_rspec"

# `nmax-real-guard [-- rspec args]` (exe/nmax-real-guard; the plan's "The
# ratchet and the guard"), run as a child process on throwaway projects: with
# NMAX_REAL=1, the dry-run listing must hold a real-tier example; then the
# run, its output the consumer's own, must exit 0 and every listed real-tier
# example must have finished passed, as nmax's record (a reporter listener,
# not a formatter) says. A claim defined but not run, whatever the reason,
# fails. Reds: the archive's ruby-wrapper plan, "As built: RB6".
RSpec.describe "nmax-real-guard" do
  geo = <<~RUBY
    module GeoSupport
      Geo = Struct.new(:status)
      GEO = Nmax.subject(about: "toy:geo", real: -> { Geo.new(200) }, unreachable: -> { Geo.new(503) })
      OK = Nmax.stand_in(GEO, :ok) { Geo.new(200) }
      DOWN = Nmax.perturbation(GEO, :down) { |_real| Geo.new(500) }
      SAME = Nmax.perturbation(GEO, :same) { |real| Geo.new(real.status) }
      COMMON = { statement: "the status is 200", scope: "a toy", version: :any, control: :none,
                 faithful: [OK] }.freeze
    end
  RUBY
  helper = "require \"nmax/rspec\"\nrequire_relative \"support/geo\"\n"
  base = { "Gemfile" => "", ".rspec" => "--require spec_helper\n", "spec/spec_helper.rb" => helper,
           "spec/support/geo.rb" => geo }
  define_method(:base) { base }
  define_method(:helper) { helper }

  # A claim on GEO, its wrong world `world`; `options` extra Nmax.claim options.
  def claim(name, world = "DOWN")
    "Nmax.claim(GeoSupport::GEO, :#{name}, **GeoSupport::COMMON, fails_if: [GeoSupport::#{world}]) do |g, t|\n  " \
      "t.asserting { expect(g.status).to eq(200) }\nend\n"
  end

  def plain(name = "plain", code = "") = "RSpec.describe(\"#{name}\") { it(\"x\") { #{code} } }\n"

  def guard(files, *args)
    ChildRSpec.project(files) { |dir| ChildRSpec.bin(dir, "nmax-real-guard", *args) }
  end

  def refused(run, text, code: 1)
    expect(run.status.exitstatus).to eq(code), run.out + run.err
    expect(run.err).to include("nmax-real-guard: #{text}")
  end

  it "passes a real-green claim, the run's output shown, counting each real-tier example once" do
    run = guard(base.merge("spec/a_spec.rb" => claim(:green) + plain, "spec/b_spec.rb" => claim(:other)))
    expect(run.status.exitstatus).to eq(0), run.out + run.err
    expect(run.out).to include("5 examples, 0 failures")
      .and end_with("nmax-real-guard: ok (2 real-tier examples ran)\n")
  end

  it "fails before running anything when no real-tier example is listed: filtered by a tag, or a focused " \
     "example elsewhere" do
    text = "rspec lists no real-tier example (<claim> nmax_real) with these arguments"
    run = guard(base.merge("spec/a_spec.rb" => claim(:green) + plain), "--", "--tag", "nothing")
    refused(run, text)
    expect(run.out).to eq("")
    focused = "RSpec.configure { |c| c.filter_run_when_matching :focus }\n"
    files = base.merge("spec/spec_helper.rb" => helper + focused,
                       "spec/a_spec.rb" => "#{claim(:green)}RSpec.describe(\"f\") { fit(\"x\") {} }\n")
    run = guard(files)
    refused(run, text)
    expect(run.out).to eq("")
  end

  it "fails on a spec file that doesn't load, before running anything" do
    run = guard(base.merge("spec/a_spec.rb" => claim(:green), "spec/b_spec.rb" => "raise \"boom while loading\"\n"))
    refused(run, "rspec --dry-run exited 1")
    expect(run.err).to include("boom while loading")
  end

  it "fails after the run when a listed claim didn't run: an earlier example exits 0 and ends rspec" do
    files = base.merge("spec/a_spec.rb" => plain("first", "exit(0)") + claim(:green))
    run = guard(files, "--", "--order", "defined")
    refused(run, "1 of 1 listed real-tier examples didn't run (skipped, filtered out, or left out when the run " \
                 "stopped early): green nmax_real")
  end

  it "counts only its own rspec's record: a nested rspec run of the same claim, which inherits " \
     "NMAX_GUARD_REPORT, doesn't stand in for the guarded run's" do
    nest = "lib = $LOAD_PATH.find { |p| File.file?(File.join(p, \"nmax/rspec.rb\")) }; " \
           "system(RbConfig.ruby, \"-I\", lib, Gem.bin_path(\"rspec-core\", \"rspec\"), chdir: \"nested\"); " \
           "puts \"NESTED exited \#{$?.exitstatus}\"; exit(0)"
    nested = base.to_h { |path, text| ["nested/#{path}", text] }.merge("nested/spec/b_spec.rb" => claim(:green))
    files = base.merge(nested, "spec/a_spec.rb" => plain("first", nest), "spec/b_spec.rb" => claim(:green))
    run = guard(files, "--", "--order", "defined")
    expect(run.out).to include("NESTED exited 0") # control: the nested run ran the same claim, green
    refused(run, "none of the 1 listed real-tier examples ran in the rspec nmax-real-guard started, but 2 nmax " \
                 "records came from other processes: does a wrapper start rspec as a child, or a spec run rspec? " \
                 "The guard must start the rspec that runs them: green nmax_real")
  end

  it "fails when a claim is skipped at group level, naming it, and when skipped as xit would, by nmax's refusal" do
    { context: "c.before(:context) { skip(\"no credentials\") }",
      xit: "c.define_derived_metadata(nmax: :real) { |m| m[:skip] = \"Temporarily skipped with xit\" }" }
      .each do |how, config|
      files = base.merge("spec/spec_helper.rb" => "#{helper}RSpec.configure { |c| #{config} }\n",
                         "spec/a_spec.rb" => claim(:green))
      run = guard(files)
      expect([how, run.status.exitstatus]).to eq([how, 1])
      red = "nmax-real-guard: the real tier is red (rspec exited 1)"
      expect([how, run.err]).to match([how, a_string_including(red)])
      said = { context: "1 of 1 listed real-tier examples didn't run (skipped, filtered out, or left out when the " \
                        "run stopped early): green nmax_real",
               xit: "green nmax_real carries :skip metadata" }.fetch(how)
      expect([how, run.out + run.err]).to match([how, a_string_including(said)])
    end
  end

  it "fails a red claim with rspec's own exit code" do
    run = guard(base.merge("spec/a_spec.rb" => claim(:red, "SAME")))
    refused(run, "the real tier is red (rspec exited 1)")
    run = guard(base.merge("spec/a_spec.rb" => claim(:red, "SAME")), "--", "--failure-exit-code", "7")
    refused(run, "the real tier is red (rspec exited 7)", code: 7)
  end

  it "fails with exit 1 when rspec is ended by a signal, naming it" do
    run = guard(base.merge("spec/a_spec.rb" => claim(:green) + plain("kill", "Process.kill(\"KILL\", Process.pid)")))
    refused(run, "the real tier is red (rspec exited on SIGKILL)")
  end

  it "keeps the project's formatter, here .rspec's documentation formatter" do
    files = base.merge(".rspec" => "--require spec_helper\n--format documentation\n", "spec/a_spec.rb" => claim(:green))
    run = guard(files)
    expect(run.status.exitstatus).to eq(0), run.out + run.err
    expect(run.out.lines.map(&:rstrip)).to include("green", "  nmax_fast", "  nmax_real")
  end

  it "refuses a consumer's own example carrying nmax: :real, before running anything" do
    own = "RSpec.describe(\"own\") { it(\"x\", nmax: :real) { puts \"OWN RAN\" } }\n"
    run = guard(base.merge("spec/a_spec.rb" => claim(:green) + own))
    refused(run, "./spec/a_spec.rb[2:1] (\"own x\") carries nmax: :real metadata but its name doesn't end in " \
                 "\" nmax_real\"; nmax sets that metadata only on its own examples")
    expect(run.out).not_to include("OWN RAN")
  end

  it "refuses an argument before --" do
    refused(guard(base.merge("spec/a_spec.rb" => claim(:green)), "spec"),
            "unexpected argument \"spec\" before --; give rspec's arguments after --")
  end
end
