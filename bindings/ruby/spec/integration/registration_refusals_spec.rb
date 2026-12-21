# frozen_string_literal: true

require_relative "../support/child_rspec"

# The load-time refusals that need RSpec (the plan's RB3 refusals_spec,
# its Ruby-only part), each in a spawned child rspec on a fixture project:
# a bad NMAX_REAL, a declaration while an example runs and after loading
# ended, and rspec-core out of range. Each beside its control.
RSpec.describe "the refusals under nmax/rspec" do
  spec_helper = "require \"nmax/rspec\"\n"
  assumption = ->(id) { "Nmax.assumption(:#{id}, about: \"x\", statement: \"s\", context: \"c\")" }

  def project(files, &)
    ChildRSpec.project({ ".rspec" => "--require spec_helper\n" }.merge(files), &)
  end

  it "defines nmax_real only under NMAX_REAL=1, and refuses any value but unset, \"\" and \"1\"" do
    claim = "GEO = Nmax.subject(about: \"g\", real: -> { 1 }, unreachable: -> { 0 })\n" \
            "Nmax.claim(GEO, :c, statement: \"s\", scope: \"t\", version: :any, control: :none, " \
            "fails_if: [Nmax.stand_in(GEO, :zero) { 0 }]) { nil }\n"
    project("spec/spec_helper.rb" => spec_helper, "spec/a_spec.rb" => "#{assumption['a']}\n#{claim}") do |dir|
      names = lambda do |value|
        run = ChildRSpec.rspec(dir, "--dry-run", listing: true, env: { "NMAX_REAL" => value })
        run.examples&.map { |e| e["full_description"] }&.sort
      end
      expect([names[nil], names[""]]).to eq([["a nmax_assumption", "c nmax_fast"]] * 2)
      expect(names["1"]).to eq(["a nmax_assumption", "c nmax_fast", "c nmax_real"])
      refused = ChildRSpec.rspec(dir, "--dry-run", env: { "NMAX_REAL" => "yes" })
      expect(refused.success?).to be(false)
      expect(refused.out).to include("nmax: NMAX_REAL is \"yes\"; it must be unset, \"\" (the fast tier only) or " \
                                     "\"1\" (the real tier too)")
    end
  end

  it "refuses a declaration while an example runs, naming the example" do
    project("spec/spec_helper.rb" => spec_helper,
            "spec/a_spec.rb" => "#{assumption['at_load']}\nRSpec.describe(\"g\") { it(\"declares\") { " \
                                "#{assumption['late']} } }\n") do |dir|
      run = ChildRSpec.rspec(dir)
      # at_load's nmax_assumption is pending on its report; only the declaring example fails.
      expect(run.out).to include("2 examples, 1 failure, 1 pending")
      expect(run.out).to include("rspec ./spec/a_spec.rb:2 # g declares")
      expect(run.out).to include("Nmax.assumption `late`: declared while the example \"g declares\" runs; declare " \
                                 "it when its file loads")
      expect(run.out).not_to include("Nmax.assumption `at_load`:")
    end
  end

  it "refuses a declaration after loading ended, in a before(:suite) hook" do
    late = "RSpec.configure { |c| c.before(:suite) { #{assumption['late']} } }\n"
    project("spec/spec_helper.rb" => "#{spec_helper}#{late}",
            "spec/a_spec.rb" => "#{assumption['at_load']}\n") do |dir|
      run = ChildRSpec.rspec(dir)
      expect(run.success?).to be(false)
      expect(run.out).to include("Nmax.assumption `late`: declared after RSpec finished loading the spec files; " \
                                 "declare it when its file loads")
      expect(ChildRSpec.rspec(dir, "--dry-run").success?).to be(true) # control: a dry run runs no hook
    end
  end

  it "refuses rspec-core out of range, naming both versions" do
    # rspec-core of another version: its version, and the configure nmax/rspec calls.
    fake = "module RSpec; def self.configure; end; module Core; module Version; STRING = \"%s\"; end; end; end\n"
    ChildRSpec.project({}) do |dir|
      runs = %w[3.12.0 3.13.0 4.0.0].to_h do |v|
        FileUtils.mkdir_p(File.join(dir, "fake-#{v}", "rspec"))
        File.write(File.join(dir, "fake-#{v}", "rspec", "core.rb"), format(fake, v))
        [v, ChildRSpec.ruby(dir, "-I", "fake-#{v}", "-e", 'require "nmax/rspec"; print "loaded"')]
      end
      expect(runs["3.13.0"].out).to eq("loaded") # control
      %w[3.12.0 4.0.0].each do |v|
        expect(runs[v].out).to eq("")
        expect(runs[v].err).to include("techycorp-nmax needs rspec-core >= 3.13, < 4; this is rspec-core #{v} " \
                                       "(Nmax::LoadError)")
      end
    end
  end

  # Fail closed: nmax reads two of rspec-core's private APIs; without them it fails loudly, naming why.
  describe "without the rspec-core APIs nmax reads" do
    it "refuses a declaration when RSpec's loaded_spec_files isn't the Set it adds to" do
      helper = ->(change) { "#{spec_helper}#{change}#{assumption['in_helper']}\n" }
      project("spec/spec_helper.rb" => helper[""], "spec/a_spec.rb" => "") do |dir|
        control = ChildRSpec.rspec(dir, "--dry-run", listing: true)
        expect(control.examples&.map { |e| e["full_description"] }).to eq(["in_helper nmax_assumption"])
      end
      # Made private, RSpec's own error report crashes on it, so the world shown is a changed type.
      as_array = "RSpec::Core::Configuration.prepend(Module.new { def loaded_spec_files = super.to_a })\n"
      project("spec/spec_helper.rb" => helper[as_array], "spec/a_spec.rb" => "") do |dir|
        run = ChildRSpec.rspec(dir, "--dry-run")
        expect(run.out).to include("Nmax.assumption `in_helper`: nmax can't give it a rerun line: rspec-core " \
                                   "#{RSpec::Core::Version::STRING} has no public " \
                                   "RSpec::Core::Configuration#loaded_spec_files, an RSpec::Core::Set")
      end
    end

    it "fails an --only-failures run when RSpec's last_run_statuses isn't a Hash" do
      persisted = "RSpec.configure { |c| c.example_status_persistence_file_path = \"status.txt\" }\n"
      failing = "RSpec.describe(\"a\") { it(\"fails\") { expect(1).to eq(2) } }\n"
      # Made private, RSpec itself fails on it, so the world shown is a changed type that still serves
      # RSpec's own two uses (`[id]` and `inject`).
      changed = "if File.file?(\"hide\")\n  RSpec::Core::Configuration.prepend(Module.new do\n    " \
                "def last_run_statuses\n      h = super\n      o = Object.new\n      " \
                "o.define_singleton_method(:[]) { |k| h[k] }\n      " \
                "o.define_singleton_method(:inject) { |*a, &b| h.inject(*a, &b) }\n      o\n    end\n  end)\nend\n"
      project("spec/spec_helper.rb" => "#{spec_helper}#{persisted}#{changed}", "spec/a_spec.rb" => failing) do |dir|
        ChildRSpec.rspec(dir)
        control = ChildRSpec.rspec(dir, "--only-failures")
        expect(control.out).to include("1 example, 1 failure")
        File.write(File.join(dir, "hide"), "")
        run = ChildRSpec.rspec(dir, "--only-failures")
        expect(run.out).to include("nmax: --only-failures: nmax can't read the last run's statuses: rspec-core " \
                                   "#{RSpec::Core::Version::STRING} has no public " \
                                   "RSpec::Core::Configuration#last_run_statuses, a Hash")
      end
    end

    it "fails an --only-failures run when RSpec doesn't keep the paths it was given in an Array" do
      persisted = "RSpec.configure { |c| c.example_status_persistence_file_path = \"status.txt\" }\n"
      failing = "RSpec.describe(\"a\") { it(\"fails\") { expect(1).to eq(2) } }\n"
      # Prepended after nmax's hook, so it runs first; RSpec has read the paths by then.
      changed = "if File.file?(\"hide\")\n  RSpec.configure { |c| c.prepend_before(:suite) { " \
                "c.instance_variable_set(:@files_or_directories_to_run, nil) } }\nend\n"
      project("spec/spec_helper.rb" => "#{spec_helper}#{persisted}#{changed}", "spec/a_spec.rb" => failing) do |dir|
        ChildRSpec.rspec(dir)
        control = ChildRSpec.rspec(dir, "--only-failures")
        expect(control.out).to include("1 example, 1 failure")
        File.write(File.join(dir, "hide"), "")
        run = ChildRSpec.rspec(dir, "--only-failures")
        expect(run.out).to include("nmax: --only-failures: nmax can't tell which paths this run was given: " \
                                   "rspec-core #{RSpec::Core::Version::STRING}'s RSpec::Core::Configuration has no " \
                                   "@files_or_directories_to_run Array")
      end
    end
  end
end
