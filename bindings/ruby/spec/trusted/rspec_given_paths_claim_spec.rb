# frozen_string_literal: true

require_relative "../support/child_rspec"

# Where RSpec keeps the paths a run was given, as
# Nmax::OnlyFailures.narrowed? relies on it
# (the archive's ruby-wrapper plan, As built: RB3), through spawned
# child rspec runs on a fixture project, with this bundle's rspec-core
# (3.13.7) under Ruby 3.3.5. The block's `ivar`, `none` and `given` locals
# are the setup as nmax uses it; a clause's red is the block run with one set
# to its Fails-if world (a patch, reverted).

# Claim:    under `rspec --only-failures`, in a `prepend_before(:suite)` hook, `RSpec.configuration`'s
#           `@files_or_directories_to_run` is an Array (ARRAY); with no paths given it is `["spec"]`, the default
#           path (DEFAULT); with `spec/a_spec.rb` given it is `["spec/a_spec.rb"]` (GIVEN).
# Scope:    real use: rspec-core 3.13.7, `rspec` then `rspec --only-failures` in the project, with and without a
#           path, the probe a `prepend_before(:suite)` hook in spec_helper, as nmax's own hook is.
# Relied on by: Nmax::OnlyFailures.narrowed?: a run given paths of its own skips the --only-failures check.
# Fails if: (ARRAY) RSpec keeps the paths under another name (ivar: one RSpec doesn't set): the value is nil,
#           not an Array; (DEFAULT) it holds the files RSpec found rather than the default path (none: both
#           spec files given, as such a list would read): it isn't `["spec"]`; (GIVEN) a given path isn't kept
#           (given: none): it is `["spec"]`.
#           Not modelled: a run started other than through the `rspec` command, where RSpec adds no default
#           path and the value is `[]`, which nmax also reads as not narrowed.
# Control:  both spec files' failures ran again with no path given; only a's with a's path given.
RSpec.describe "The paths an RSpec run was given" do
  ivar = :@files_or_directories_to_run
  none = []
  given = ["spec/a_spec.rb"]

  before(:context) do
    probe = "RSpec.configure { |c| c.prepend_before(:suite) { File.write(\"probe.json\", JSON.generate(" \
            "RSpec.configuration.instance_variable_get(:#{ivar}))) if RSpec.configuration.only_failures? } }\n"
    files = {
      ".rspec" => "--require spec_helper\n",
      "spec/spec_helper.rb" => "require \"json\"\nRSpec.configure { |c| c.example_status_persistence_file_path = " \
                               "\"status.txt\" }\n#{probe}",
      "spec/a_spec.rb" => "RSpec.describe(\"a\") { it(\"x\") { expect(1).to eq(2) } }\n",
      "spec/b_spec.rb" => "RSpec.describe(\"b\") { it(\"x\") { expect(1).to eq(2) } }\n"
    }
    ChildRSpec.project(files) do |dir|
      json = File.join(dir, "probe.json")
      read = lambda do
        value = File.file?(json) ? JSON.parse(File.read(json)) : :missing
        File.delete(json) if File.file?(json)
        value
      end
      ChildRSpec.rspec(dir)
      @none = ChildRSpec.rspec(dir, "--only-failures", *none, listing: true)
      @none_probe = read[]
      @given = ChildRSpec.rspec(dir, "--only-failures", *given, listing: true)
      @given_probe = read[]
    end
  end

  def ran(run)
    run.examples&.map { |e| e["full_description"] }&.sort
  end

  it "reruns both failures with no path, and only a's with a's path (control)" do
    expect(ran(@none)).to eq(["a x", "b x"])
    expect(ran(@given)).to eq(["a x"])
  end

  it "keeps the paths in an Array (ARRAY)" do
    expect([@none_probe, @given_probe]).not_to include(:missing)
    expect([@none_probe, @given_probe]).to all(be_an(Array))
  end

  it "holds the default path when given none (DEFAULT)" do
    expect(@none_probe).to eq(["spec"])
  end

  it "holds the path given (GIVEN)" do
    expect(@given_probe).to eq(["spec/a_spec.rb"])
  end
end
