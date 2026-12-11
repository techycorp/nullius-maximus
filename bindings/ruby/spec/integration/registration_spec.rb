# frozen_string_literal: true

require_relative "../support/child_rspec"

# Registration (the archive's ruby-wrapper plan, "Registration";
# the plan's RB3 cases A-H), through spawned child rspec runs on fixture
# projects: a declaration registers where it is evaluated, once per key,
# its group top-level and located at its declaration's line.
RSpec.describe "registration through child rspec runs" do
  spec_helper = "require \"nmax/rspec\"\n"
  # The layout nmax supports for shared claims: the support file required before the spec files load.
  helper = "#{spec_helper}require_relative \"support/geo_claims\"\n"
  geo = <<~RUBY
    module GeoClaims
      GEO = Nmax.subject(about: "toy:geo", real: -> { "OK" }, unreachable: -> { "down" })
      ZERO = Nmax.stand_in(GEO, :zero) { "ZERO_RESULTS" }
      OK = Nmax.stand_in(GEO, :ok) { "OK" }
      KNOWN = Nmax.claim(GEO, :known_address, statement: "a known address returns OK", scope: "a toy",
                                              version: :any, control: :none, faithful: [OK], fails_if: [ZERO]) { nil }
    end
  RUBY
  known_line = 5
  ordinary = ->(name) { "RSpec.describe(#{name.inspect}) { it(\"is ordinary\") { expect(1).to eq(1) } }\n" }
  # A claim in a spec file, `name` its ID and constant, `more` its extra options.
  claim_in = lambda do |name, more = ""|
    "#{name.upcase} = Nmax.claim(GeoClaims::GEO, :#{name}, statement: \"s\", scope: \"a toy\", version: :any, " \
      "control: :none, faithful: [GeoClaims::OK], fails_if: [GeoClaims::ZERO]#{more}) { nil }\n"
  end

  def nmax_examples(run)
    expect(run.examples).not_to be_nil, "no listing: #{run.err}"
    run.listed.reject { |(description, _)| description.end_with?("is ordinary") }
  end

  it "(A) lists a claim in a support file spec_helper and two spec files require once, at its declaration's line" do
    files = {
      ".rspec" => "--require spec_helper\n", "spec/spec_helper.rb" => helper, "spec/support/geo_claims.rb" => geo,
      "spec/a_spec.rb" => "require_relative \"support/geo_claims\"\n#{ordinary['a']}",
      "spec/b_spec.rb" => "require_relative \"support/geo_claims\"\n#{ordinary['b']}"
    }
    ChildRSpec.project(files) do |dir|
      run = ChildRSpec.rspec(dir, "--dry-run", listing: true)
      expect(nmax_examples(run)).to eq([["known_address nmax_fast", "./spec/support/geo_claims.rb:#{known_line}"]])
    end
  end

  # The line RSpec prints to rerun the failed example `description`, or nil.
  def rerun_line(run, description)
    run.out.lines.find { |l| l.start_with?("rspec ") && l.end_with?("# #{description}\n") }&.chomp
  end

  persisted = "RSpec.configure { |c| c.example_status_persistence_file_path = \"status.txt\" }\n"

  it "(A2) reruns a claim in a support file only some spec files require, by the line RSpec prints for it" do
    files = {
      ".rspec" => "--require spec_helper\n", "spec/spec_helper.rb" => spec_helper, "spec/support/geo_claims.rb" => geo,
      "spec/a_spec.rb" => "require_relative \"support/geo_claims\"\n#{ordinary['a']}"
    }
    ChildRSpec.project(files) do |dir|
      run = ChildRSpec.rspec(dir)
      expect(rerun_line(run, "known_address nmax_fast")).to eq("rspec ./spec/support/geo_claims.rb:#{known_line} " \
                                                               "# known_address nmax_fast")
    end
  end

  # rspec-rails' default layout: `.rspec` requires only spec_helper; each spec file requires
  # rails_helper, which requires every support file, so they first load while RSpec loads the spec files.
  rails_layout = lambda do |more = {}|
    {
      ".rspec" => "--require spec_helper\n", "spec/spec_helper.rb" => "#{spec_helper}#{persisted}",
      "spec/rails_helper.rb" => "require \"spec_helper\"\n" \
                                "Dir[File.join(__dir__, \"support\", \"**\", \"*.rb\")].sort.each { |f| require f }\n",
      "spec/support/geo_claims.rb" => geo,
      "spec/a_spec.rb" => "require \"rails_helper\"\nRSpec.describe(\"a\") { it(\"fails\") { expect(1).to eq(2) } }\n",
      "spec/b_spec.rb" => "require \"rails_helper\"\n#{ordinary['b']}"
    }.merge(more)
  end

  it "(M) runs a claim in rspec-rails' default layout, prints its rerun line and reruns it under --only-failures" do
    ChildRSpec.project(rails_layout[]) do |dir|
      run = ChildRSpec.rspec(dir, listing: true)
      expect(run.listed&.sort).to eq([["a fails", "./spec/a_spec.rb:2"], ["b is ordinary", "./spec/b_spec.rb:2"],
                                      ["known_address nmax_fast", "./spec/support/geo_claims.rb:#{known_line}"]])
      expect(rerun_line(run, "known_address nmax_fast")).to eq("rspec ./spec/support/geo_claims.rb:#{known_line} " \
                                                               "# known_address nmax_fast")
      again = ChildRSpec.rspec(dir, "--only-failures", listing: true)
      expect(again.examples&.map { |e| e["full_description"] }&.sort).to eq(["a fails", "known_address nmax_fast"])
    end
  end

  it "(O) fails a run loudly under --only-failures when a failed claim's file isn't loaded" do
    files = {
      ".rspec" => "--require spec_helper\n", "spec/spec_helper.rb" => "#{spec_helper}#{persisted}",
      "spec/support/geo_claims.rb" => geo,
      "spec/a_spec.rb" => "RSpec.describe(\"a\") { it(\"fails\") { expect(1).to eq(2) } }\n",
      "spec/b_spec.rb" => "require_relative \"support/geo_claims\"\n#{ordinary['b']}"
    }
    ChildRSpec.project(files) do |dir|
      first = ChildRSpec.rspec(dir)
      expect(rerun_line(first, "known_address nmax_fast")).not_to be_nil, first.out # control: the claim failed
      again = ChildRSpec.rspec(dir, "--only-failures")
      expect(again.success?).to be(false)
      expect(again.out).to include("nmax: --only-failures: ./spec/support/geo_claims.rb[1:1] failed in the last " \
                                   "run, but no spec file this run loads ./spec/support/geo_claims.rb")
    end
  end

  # The O layout: a fails; b requires the support file, whose claim fails.
  o_layout = lambda do
    {
      ".rspec" => "--require spec_helper\n", "spec/spec_helper.rb" => "#{spec_helper}#{persisted}",
      "spec/support/geo_claims.rb" => geo,
      "spec/a_spec.rb" => "RSpec.describe(\"a\") { it(\"fails\") { expect(1).to eq(2) } }\n",
      "spec/b_spec.rb" => "require_relative \"support/geo_claims\"\n#{ordinary['b']}"
    }
  end

  it "(O) leaves a stale failure to RSpec when its file, still required, declares nothing now" do
    ChildRSpec.project(o_layout[]) do |dir|
      expect(rerun_line(ChildRSpec.rspec(dir), "known_address nmax_fast")).not_to be_nil
      # The claims moved out; a comment and a string still name the call.
      File.write(File.join(dir, "spec/support/geo_claims.rb"), "# Nmax.claim moved\nGEO = \"Nmax.claim\"\n")
      File.write(File.join(dir, "spec/a_spec.rb"), ordinary["a"])
      expect(ChildRSpec.rspec(dir).success?).to be(true)
      expect(File.read(File.join(dir, "status.txt"))).to include("./spec/support/geo_claims.rb[1:1] | failed")
      again = ChildRSpec.rspec(dir, "--only-failures")
      expect(again.out).not_to include("nmax:")
      expect(again.success?).to be(true)
    end
  end

  it "(O) names the status file's line as a remedy when a failed claim's file isn't evaluated at all" do
    ChildRSpec.project(o_layout[]) do |dir|
      expect(rerun_line(ChildRSpec.rspec(dir), "known_address nmax_fast")).not_to be_nil
      File.write(File.join(dir, "spec/b_spec.rb"), ordinary["b"])
      again = ChildRSpec.rspec(dir, "--only-failures")
      expect(again.success?).to be(false)
      expect(again.out).to include("if it no longer declares a claim, delete ./spec/support/geo_claims.rb[1:1]'s " \
                                   "line from status.txt")
    end
  end

  it "(O) counts a file as declaring by each call form of each declaration that defines a group" do
    ChildRSpec.project(o_layout[]) do |dir|
      expect(rerun_line(ChildRSpec.rspec(dir), "known_address nmax_fast")).not_to be_nil
      File.write(File.join(dir, "spec/b_spec.rb"), ordinary["b"])
      forms = %w[. :: &.].product(%w[claim source assumption]).map { |op, call| "Nmax#{op}#{call}" }
      loud = forms.to_h do |form|
        # Never evaluated: only its source is read.
        File.write(File.join(dir, "spec/support/geo_claims.rb"), "KNOWN = #{form}(GEO, :known_address)\n")
        [form, ChildRSpec.rspec(dir, "--only-failures").out.include?("nmax: --only-failures: ")]
      end
      expect(loud).to eq(forms.to_h { |form| [form, true] })
    end
  end

  it "(O) leaves a run narrowed to some files to RSpec under --only-failures" do
    ChildRSpec.project(o_layout[]) do |dir|
      expect(rerun_line(ChildRSpec.rspec(dir), "known_address nmax_fast")).not_to be_nil
      narrowed = ChildRSpec.rspec(dir, "--only-failures", "spec/a_spec.rb")
      expect(narrowed.out).to include("1 example, 1 failure") # a's
      expect(narrowed.out).not_to include("nmax:")
    end
  end

  it "(B) lists a claim once when another spec file names it as a control" do
    files = {
      ".rspec" => "--require spec_helper\n", "spec/spec_helper.rb" => helper,
      "spec/support/geo_claims.rb" => geo,
      "spec/a_spec.rb" => "require_relative \"support/geo_claims\"\n#{claim_in['a_claim']}",
      "spec/b_spec.rb" => "require_relative \"a_spec\"\n#{claim_in['b_claim', ', control: A_CLAIM']}"
    }
    ChildRSpec.project(files) do |dir|
      run = ChildRSpec.rspec(dir, "--dry-run", listing: true)
      expect(nmax_examples(run).map(&:first).sort).to eq(["a_claim nmax_fast", "b_claim nmax_fast",
                                                          "known_address nmax_fast"])
    end
  end

  it "(B) runs B's layout whole, by the requiring spec file alone, and under --only-failures" do
    files = {
      ".rspec" => "--require spec_helper\n", "spec/spec_helper.rb" => "#{spec_helper}#{persisted}",
      "spec/support/geo_claims.rb" => geo,
      "spec/a_spec.rb" => "require_relative \"support/geo_claims\"\n#{claim_in['a_claim']}",
      "spec/b_spec.rb" => "require_relative \"a_spec\"\n#{claim_in['b_claim', ', control: A_CLAIM']}"
    }
    names = ->(run) { nmax_examples(run).map(&:first).sort }
    claims = ["a_claim nmax_fast", "b_claim nmax_fast", "known_address nmax_fast"]
    ChildRSpec.project(files) do |dir|
      expect(names[ChildRSpec.rspec(dir, "spec/b_spec.rb", listing: true)]).to eq(claims)
      whole = ChildRSpec.rspec(dir, listing: true)
      expect(names[whole]).to eq(claims)
      expect(rerun_line(whole, "known_address nmax_fast")).to eq("rspec ./spec/support/geo_claims.rb:#{known_line} " \
                                                                 "# known_address nmax_fast")
      expect(names[ChildRSpec.rspec(dir, "--only-failures", listing: true)]).to eq(claims)
    end
  end

  it "(C) registers a spec file both required and loaded once, its constants holding the first objects" do
    files = {
      ".rspec" => "--require spec_helper\n", "spec/spec_helper.rb" => helper,
      "spec/support/geo_claims.rb" => geo,
      "spec/c_spec.rb" => "require_relative \"support/geo_claims\"\n#{claim_in['c_claim']}" \
                          "($c_claims ||= []) << C_CLAIM\n",
      "spec/d_spec.rb" => "require_relative \"c_spec\"\n",
      "spec/z_spec.rb" => "File.write(\"identity.txt\", " \
                          "[$c_claims.length, $c_claims.uniq(&:__id__).length].join(\" \"))\n"
    }
    ChildRSpec.project(files) do |dir|
      run = ChildRSpec.rspec(dir, "--dry-run", "spec/c_spec.rb", "spec/d_spec.rb", "spec/z_spec.rb", listing: true)
      expect(nmax_examples(run).map(&:first).sort).to eq(["c_claim nmax_fast", "known_address nmax_fast"])
      expect(File.read(File.join(dir, "identity.txt"))).to eq("2 1")
    end
  end

  it "(D) refuses one ID twice from one line with other options, and lists two IDs from one loop" do
    loop_ids = "require_relative \"support/geo_claims\"\n" \
               "%i[loop_a loop_b].each { |id| Nmax.claim(GeoClaims::GEO, id, statement: \"s\", scope: \"a toy\", " \
               "version: :any, control: :none, fails_if: [GeoClaims::ZERO]) { nil } }\n"
    twice = "require_relative \"support/geo_claims\"\n" \
            "%w[s t].each { |s| Nmax.claim(GeoClaims::GEO, :twice, statement: s, scope: \"a toy\", " \
            "version: :any, control: :none, fails_if: [GeoClaims::ZERO]) { nil } }\n"
    files = { ".rspec" => "--require spec_helper\n", "spec/spec_helper.rb" => helper,
              "spec/support/geo_claims.rb" => geo, "spec/loop_spec.rb" => loop_ids, "spec/twice_spec.rb" => twice }
    ChildRSpec.project(files) do |dir|
      listed = ChildRSpec.rspec(dir, "--dry-run", "spec/loop_spec.rb", listing: true)
      expect(nmax_examples(listed).map(&:first)).to eq(["known_address nmax_fast", "loop_a nmax_fast",
                                                        "loop_b nmax_fast"])
      refused = ChildRSpec.rspec(dir, "--dry-run", "spec/twice_spec.rb")
      expect(refused.success?).to be(false)
      expect(refused.out).to include("Nmax.claim `twice`: ").and include("/spec/twice_spec.rb:2 declared it before " \
                                                                         "with other options or blocks")
    end
  end

  it "(E) gives a declaration inside a describe a top-level group" do
    files = {
      ".rspec" => "--require spec_helper\n", "spec/spec_helper.rb" => helper,
      "spec/support/geo_claims.rb" => geo,
      "spec/e_spec.rb" => "require_relative \"support/geo_claims\"\nRSpec.describe(\"outer\") do\n  " \
                          "#{claim_in['e_claim']}  it(\"is ordinary\") { nil }\nend\n"
    }
    ChildRSpec.project(files) do |dir|
      run = ChildRSpec.rspec(dir, "--dry-run", "spec/e_spec.rb", listing: true)
      expect(nmax_examples(run)).to include(["e_claim nmax_fast", "./spec/e_spec.rb:3"])
    end
  end

  # E's layout with a failing ordinary example, a later group and status persistence.
  e_layout = lambda do |claim|
    {
      ".rspec" => "--require spec_helper\n",
      "spec/spec_helper.rb" => "#{helper}RSpec.configure { |c| c.example_status_persistence_file_path = " \
                               "\"status.txt\" }\n",
      "spec/support/geo_claims.rb" => geo,
      "spec/e_spec.rb" => "RSpec.describe(\"outer\") do\n  #{claim}  it(\"fails\") { expect(1).to eq(2) }\nend\n" \
                          "RSpec.describe(\"second\") { it(\"x\") { nil } }\n"
    }
  end

  it "(E) gives every example of E's layout its own ID" do
    ChildRSpec.project(e_layout[claim_in["e_claim"]]) do |dir|
      ids = ChildRSpec.rspec(dir, "--dry-run", "spec/e_spec.rb", listing: true).examples&.map { |e| e["id"] }
      expect(ids&.length).to eq(4)
      expect(ids.uniq).to eq(ids)
    end
  end

  it "(E) reruns the enclosing group's failed example under --only-failures" do
    ChildRSpec.project(e_layout[claim_in["e_claim"]]) do |dir|
      # The claim's examples left out of the first run, as a consumer's filter may.
      first = ChildRSpec.rspec(dir, "--tag", "~nmax", "spec/e_spec.rb")
      expect(first.out).to include("rspec ./spec/e_spec.rb:3 # outer fails")
      rerun = ChildRSpec.rspec(dir, "--only-failures", "spec/e_spec.rb", listing: true)
      expect(rerun.examples&.map { |e| e["full_description"] }).to include("outer fails")
    end
  end

  it "(E) leaves RSpec's guard on a top-level group inside a group's body after a claim there" do
    inner = "#{claim_in['e_claim']}  RSpec.describe(\"inner\") { it(\"y\") { nil } }\n"
    ChildRSpec.project(e_layout[inner]) do |dir|
      run = ChildRSpec.rspec(dir, "--dry-run", "spec/e_spec.rb")
      expect(run.out).to include("Creating an isolated context from within a context is not allowed")
    end
  end

  it "(E) leaves RSpec's guard on after a claim whose group's definition raised" do
    raising = "RSpec.configure { |c| c.on_example_group_definition { |g| raise \"boom\" if g.description == " \
              "\"e_claim\" } }\n"
    inner = "begin\n    #{claim_in['e_claim']}  rescue RuntimeError => e\n    raise unless e.message == \"boom\"\n  " \
            "end\n  RSpec.describe(\"inner\") { it(\"y\") { nil } }\n"
    files = e_layout[inner].merge("spec/raising.rb" => raising)
    ChildRSpec.project(files) do |dir|
      control = ChildRSpec.rspec(dir, "--dry-run", "spec/e_spec.rb")
      expect(control.out).to include("Creating an isolated context from within a context is not allowed")
      run = ChildRSpec.rspec(dir, "--dry-run", "--require", "./spec/raising.rb", "spec/e_spec.rb")
      expect(run.out).not_to include("boom")
      expect(run.out).to include("Creating an isolated context from within a context is not allowed")
    end
  end

  it "(I) lists a claim declared before nmax/rspec loaded, at its line, run whole or by its file" do
    files = {
      ".rspec" => "--require spec_helper\n",
      "spec/spec_helper.rb" => "require \"nmax\"\nrequire_relative \"support/geo_claims\"\nrequire \"nmax/rspec\"\n",
      "spec/support/geo_claims.rb" => geo, "spec/o_spec.rb" => ordinary["o"]
    }
    ChildRSpec.project(files) do |dir|
      whole = ChildRSpec.rspec(dir, "--dry-run", listing: true)
      expect(nmax_examples(whole)).to eq([["known_address nmax_fast", "./spec/support/geo_claims.rb:#{known_line}"]])
      by_file = ChildRSpec.rspec(dir, "--dry-run", "spec/support/geo_claims.rb", listing: true)
      expect(nmax_examples(by_file)).to eq([["known_address nmax_fast", "./spec/support/geo_claims.rb:#{known_line}"]])
    end
  end

  it "(F) reruns exactly a claim in a support file .rspec's --require rails_helper requires, once, by its rerun line" do
    files = {
      ".rspec" => "--require rails_helper\n", "spec/spec_helper.rb" => helper,
      "spec/rails_helper.rb" => "require_relative \"spec_helper\"\n" \
                                "Dir[File.join(__dir__, \"support\", \"**\", \"*.rb\")].sort.each { |f| require f }\n",
      "spec/support/geo_claims.rb" => geo,
      "spec/geo_spec.rb" => ordinary["geo"]
    }
    ChildRSpec.project(files) do |dir|
      failed = ChildRSpec.rspec(dir)
      rerun = failed.out.lines.find { |l| l.start_with?("rspec ") && l.include?("# known_address nmax_fast") }
      expect(rerun).not_to be_nil, "no rerun line for known_address nmax_fast in:\n#{failed.out}"
      argument = rerun[/\Arspec (\S+)/, 1].delete("'")
      run = ChildRSpec.rspec(dir, "--dry-run", argument, listing: true)
      expect([run.success?, run.listed]).to eq([true, [["known_address nmax_fast",
                                                        "./spec/support/geo_claims.rb:#{known_line}"]]])
    end
  end

  it "(G) keys a support file reached through a symlink by its realpath, so it registers once" do
    files = {
      ".rspec" => "--require spec_helper\n",
      "spec/spec_helper.rb" => helper,
      "spec/support/geo_claims.rb" => geo
    }
    ChildRSpec.project(files) do |dir|
      File.symlink(File.join(dir, "spec/support/geo_claims.rb"), File.join(dir, "spec/linked_spec.rb"))
      run = ChildRSpec.rspec(dir, "--dry-run", listing: true)
      expect(nmax_examples(run).map(&:first)).to eq(["known_address nmax_fast"])
    end
  end

  it "(H) gives a re-evaluated support file's subject once in the neighbourhood of a claim naming it" do
    files = {
      ".rspec" => "--require spec_helper\n",
      "spec/spec_helper.rb" => helper,
      "spec/support/geo_claims.rb" => geo,
      "spec/h_spec.rb" => claim_in["h_claim", ", control: GeoClaims::KNOWN"],
      "spec/z_spec.rb" => "File.write(\"validated.txt\", " \
                          "Nmax::Native.validate(Nmax::Plain.neighbourhood(H_CLAIM)).inspect)\n"
    }
    ChildRSpec.project(files) do |dir|
      run = ChildRSpec.rspec(dir, "--dry-run", "spec/support/geo_claims.rb", "spec/h_spec.rb", "spec/z_spec.rb",
                             listing: true)
      expect(run.success?).to be(true), run.out
      expect(File.read(File.join(dir, "validated.txt"))).to eq({ violations: [], failure: nil }.inspect)
    end
  end
end
