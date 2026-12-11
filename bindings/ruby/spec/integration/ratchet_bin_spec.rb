# frozen_string_literal: true

require_relative "../support/child_rspec"

# `nmax-ratchet [--file F] [-- rspec args]` (exe/nmax-ratchet; the plan's
# "The ratchet and the guard"), run as a child process on throwaway projects
# as tests/ratchet.rs runs cargo's: it lists the project's examples with
# `rspec --dry-run` at the project's root (the nearest directory holding a
# Gemfile, where the count file sits by default), counts the generated
# `nmax_assumption` examples by their metadata, and judges the count against
# the count file through the core. A failed or empty listing never passes.
# Reds: the archive's ruby-wrapper plan, "As built: RB6".
RSpec.describe "nmax-ratchet" do
  def assumption(name) = "Nmax.assumption(:#{name}, about: \"geo\", statement: \"#{name} holds\", context: \"seen\")\n"

  base = { "Gemfile" => "", ".rspec" => "--require spec_helper\n", "spec/spec_helper.rb" => "require \"nmax/rspec\"\n" }
  define_method(:base) { base }

  def two
    base.merge("spec/a_spec.rb" => assumption(:a) + assumption(:b),
               "spec/b_spec.rb" => "RSpec.describe(\"plain\") { it(\"x\") {} }\n")
  end

  def ratchet(files, *args, vars: {}, from: ".")
    ChildRSpec.project(files) { |dir| ChildRSpec.bin(File.join(dir, from), "nmax-ratchet", *args, vars: vars) }
  end

  def ok(run, line)
    expect([run.status.exitstatus, run.out, run.err]).to eq([0, "nmax-ratchet: #{line}\n", ""])
  end

  def refused(run, text)
    expect(run.status.exitstatus).to eq(1), run.out + run.err
    expect(run.out).to eq("")
    expect(run.err).to include("nmax-ratchet: #{text}")
  end

  it "passes when the count file holds the count, from the root and from a subdirectory" do
    ok(ratchet(two.merge("nmax-assumptions" => "2\n")), "ok (2 assumptions)")
    ok(ratchet(two.merge("nmax-assumptions" => "2\n"), from: "spec"), "ok (2 assumptions)")
  end

  it "fails when the count file holds one too many or one too few, naming both" do
    { "3" => "3", "1" => "1" }.each do |text, said|
      refused(ratchet(two.merge("nmax-assumptions" => "#{text}\n")),
              "2 assumptions declared, nmax-assumptions says #{said}: set it to 2 in this change")
    end
  end

  it "reads a missing count file as 0" do
    ok(ratchet(base.merge("spec/b_spec.rb" => "RSpec.describe(\"plain\") { it(\"x\") {} }\n")), "ok (0 assumptions)")
    refused(ratchet(two), "2 assumptions declared, nmax-assumptions says 0")
  end

  it "takes --file and gives rspec the arguments after --" do
    files = two.merge("counts/mine" => "1\n")
    ok(ratchet(files, "--file", "counts/mine", "--", "spec/a_spec.rb", "-e", "a nmax_assumption"),
       "ok (1 assumption)")
  end

  it "counts a support file's assumption once, however many spec files require it" do
    support = "module Shared\n  QUOTA = #{assumption(:quota)}end\n"
    requiring = ->(group) { "require_relative \"support/shared\"\nRSpec.describe(\"#{group}\") { it(\"x\") {} }\n" }
    files = base.merge("spec/support/shared.rb" => support, "nmax-assumptions" => "1\n",
                       "spec/a_spec.rb" => requiring["a"], "spec/b_spec.rb" => requiring["b"])
    ok(ratchet(files), "ok (1 assumption)")
  end

  it "counts by nmax's metadata, never an ordinary example named \"… nmax_assumption\"" do
    files = two.merge("nmax-assumptions" => "2\n",
                      "spec/c_spec.rb" => "RSpec.describe(\"x\") { it(\"nmax_assumption\") {} }\n")
    ok(ratchet(files), "ok (2 assumptions)")
  end

  it "fails on a spec file that doesn't load, showing rspec's error, even under failure_exit_code 0" do
    ["", "RSpec.configure { |c| c.failure_exit_code = 0 }\n"].each do |config|
      files = two.merge("nmax-assumptions" => "2\n", "spec/c_spec.rb" => "raise \"boom while loading\"\n",
                        "spec/spec_helper.rb" => "require \"nmax/rspec\"\n#{config}")
      run = ratchet(files)
      expect(run.status.exitstatus).to eq(1), run.out + run.err
      expect(run.err).to include("boom while loading")
      expect(run.err).to match(/^nmax-ratchet: rspec --dry-run (exited 1|reported 1 error outside examples)/)
    end
  end

  it "fails when rspec lists no example at all" do
    refused(ratchet(base.merge("nmax-assumptions" => "0\n")), "rspec listed no test at all")
  end

  it "fails when the listing's rspec is ended by a signal, naming it" do
    files = two.merge("spec/c_spec.rb" => "Process.kill(\"KILL\", Process.pid)\n")
    refused(ratchet(files), "rspec --dry-run exited on SIGKILL")
  end

  it "refuses a count file that isn't one number, an argument before --, and a project with no Gemfile" do
    refused(ratchet(two.merge("nmax-assumptions" => "two\n")), "nmax-assumptions must hold one number, not \"two\"")
    refused(ratchet(two, "spec"), "unexpected argument \"spec\" before --; give rspec's arguments after --")
    no_gemfile = two.except("Gemfile")
    ChildRSpec.project(no_gemfile) do |dir|
      refused(ChildRSpec.bin(dir, "nmax-ratchet"), "no Gemfile in #{File.realpath(dir)} or above")
    end
  end
end
