# frozen_string_literal: true

require_relative "../support/child_rspec"

# RB3's gap, closed in RB4: a claim, source claim or assumption declared
# with neither `nmax/rspec` nor `nmax/runner` loaded has nothing to run it,
# so it is refused rather than silently never run. A plain Ruby refuses it
# where it is declared; under rspec, where nmax/rspec may still load, the run
# is refused before any example starts. Subjects and stand-ins run nothing
# themselves, so they need neither.
RSpec.describe "a declaration nothing would run" do
  subject_code = "GEO = Nmax.subject(about: \"toy:geo\", real: -> { 1 }, unreachable: -> { 0 })\n" \
                 "ZERO = Nmax.stand_in(GEO, :zero) { 0 }\nONE = Nmax.stand_in(GEO, :one) { 1 }\n"
  claim_code = "Nmax.claim(GEO, :known, statement: \"s\", scope: \"a toy\", version: :any, control: :none, " \
               "faithful: [ONE], fails_if: [ZERO]) do |g, t|\n  " \
               "t.asserting { raise Minitest::Assertion, \"not 1\" unless g == 1 }\nend\n"
  assumption_code = "Nmax.assumption(:stateless, about: \"toy:geo\", statement: \"s\", context: \"c\")\n"
  source_code = "Nmax.source(:quoted, about: \"toy:geo\", statement: \"s\", scope: \"a toy\", version: :any, " \
                "sources: [{ url: \"https://example.com/\", quote: \"q\" }])\n"
  refusal = lambda do |label, at|
    "#{label}: declared at #{at} with neither nmax/rspec nor nmax/runner loaded, so nothing would run it; " \
      "require \"nmax/rspec\" in spec_helper (RSpec runs it) or \"nmax/runner\" (Nmax.run_claim runs it) first"
  end
  # Under RSpec, nmax/runner would leave the claim unrun: 0 examples, exit 0.
  rspec_refusal = lambda do |label, at|
    "#{label}: declared at #{at} with nmax/rspec not loaded, so RSpec would never run it; require \"nmax/rspec\" " \
      "in spec_helper, before the spec files load"
  end

  # A plain Ruby running a script that requires `required`, then `body`;
  # the run, and the script's realpath.
  def script(required, body)
    ChildRSpec.project("script.rb" => "require \"#{required}\"\n#{body}print \"declared\"\n") do |dir|
      [ChildRSpec.ruby(dir, "script.rb"), File.realpath(File.join(dir, "script.rb"))]
    end
  end

  it "accepts a subject and a stand-in under nmax alone (control)" do
    run, = script("nmax", subject_code)
    expect([run.out, run.err]).to eq(["declared", ""])
  end

  [["Nmax.claim `known`", claim_code], ["Nmax.assumption `stateless`", assumption_code],
   ["Nmax.source `quoted`", source_code]].each do |label, code|
    it "refuses #{label} under nmax alone, where it is declared" do
      run, path = script("nmax", subject_code + code)
      expect(run.success?).to be(false)
      expect(run.err).to include(refusal[label, "#{path}:5"])
      expect(run.out).to eq("")
    end
  end

  it "accepts a claim under nmax/runner, and runs it (control)" do
    code = "require \"minitest\"\n#{subject_code}C = #{claim_code}print Nmax.run_claim(C, :fast).green?, \" \"\n"
    run, = script("nmax/runner", code)
    expect([run.err, run.out]).to eq(["", "true declared"])
  end

  it "refuses an rspec run whose claim has neither loaded, before any example starts" do
    files = {
      ".rspec" => "--require spec_helper\n", "spec/spec_helper.rb" => "require \"nmax\"\n",
      "spec/a_spec.rb" => "#{subject_code}#{claim_code}" \
                          "RSpec.describe(\"g\") { it(\"x\") { File.write(\"ran\", \"\") } }\n"
    }
    ChildRSpec.project(files) do |dir|
      run = ChildRSpec.rspec(dir)
      expect(run.success?).to be(false)
      expect(run.out).to include(rspec_refusal["Nmax.claim `known`", "#{File.realpath(dir)}/spec/a_spec.rb:4"])
      expect(File.exist?(File.join(dir, "ran"))).to be(false)
    end
  end

  it "lists the same project's claim with nmax/rspec loaded (control)" do
    files = {
      ".rspec" => "--require spec_helper\n", "spec/spec_helper.rb" => "require \"nmax/rspec\"\n",
      "spec/a_spec.rb" => "#{subject_code}#{claim_code}"
    }
    ChildRSpec.project(files) do |dir|
      run = ChildRSpec.rspec(dir, "--dry-run", listing: true)
      expect(run.examples&.map { |e| e["full_description"] }).to eq(["known nmax_fast"])
    end
  end

  it "runs a claim declared before nmax/rspec loads, once nmax/rspec attaches it, unrefused" do
    claims = "require \"nmax\"\n#{subject_code}" \
             "Nmax.claim(GEO, :early, statement: \"s\", scope: \"a toy\", version: :any, control: :none, " \
             "faithful: [ONE], fails_if: [ZERO]) { |g, t| t.asserting { expect(g).to eq(1) } }\n"
    files = {
      ".rspec" => "--require spec_helper\n", "spec/claims.rb" => claims,
      "spec/spec_helper.rb" => "require_relative \"claims\"\nrequire \"nmax/rspec\"\n",
      "spec/a_spec.rb" => "RSpec.describe(\"g\") { it(\"x\") { nil } }\n"
    }
    ChildRSpec.project(files) do |dir|
      run = ChildRSpec.rspec(dir, listing: true)
      expect(run.examples&.map { |e| [e["full_description"], e["status"]] }&.sort)
        .to eq([["early nmax_fast", "passed"], ["g x", "passed"]]), run.out
    end
  end
end
