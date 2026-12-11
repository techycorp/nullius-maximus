# frozen_string_literal: true

require_relative "../support/child_rspec"

# RSpec's behaviours registration relies on (the archive's ruby-wrapper plan,
# RB3's trusted claims), each through a spawned child rspec on a fixture
# project, with this bundle's rspec-core (3.13.7) under Ruby 3.3.5. Each
# block's `form` or `mode` local is the setup as nmax uses it; a clause's
# red is the block run with it set to its Fails-if world (a patch, reverted).

# Claim:    `RSpec.describe` called while a group's body is evaluated raises "Creating an isolated context
#           from within a context is not allowed" (REFUSED); with this thread's
#           `RSpec::Support.thread_local_data[:in_example_group]` removed around the call, it defines a
#           top-level group instead, whose example's full description doesn't carry the enclosing group's
#           (TOP_LEVEL).
# Scope:    real use: rspec-core 3.13.7 (`ExampleGroup.define_example_group_method`), a spec file loaded
#           by `rspec`, listed by `--dry-run`; the flag removed and put back as Nmax::RSpecIntegration.top_level does.
# Relied on by: Nmax::RSpecIntegration.define: a declaration inside a describe gets a top-level group
#           (Registration, case E), so the enclosing group's lets and hooks never reach a claim's body.
#           The plan assumed `RSpec.describe` there simply defines a top-level group; REFUSED shows it doesn't.
# Fails if: (REFUSED) rspec stops guarding top-level groups (form TOP_LEVEL's, the flag removed: no
#           error); (TOP_LEVEL) the guard reads something else than that flag, so the call still raises
#           (form REFUSED's, the flag kept: no listing), or the group nests under the enclosing one, as
#           the group's own `describe` does (form `describe`: "outer inner x").
# Control:  the enclosing group's own example is listed as "outer y" in the TOP_LEVEL run.
RSpec.describe "RSpec.describe inside a group's body" do
  lift = "d = RSpec::Support.thread_local_data; n = d.delete(:in_example_group)\n  "
  put_back = "\n  d[:in_example_group] = n\n"
  refused = ["", ""]
  top_level = [lift, put_back]

  def listing(around)
    spec = "RSpec.describe(\"outer\") do\n  #{around[0]}RSpec.describe(\"inner\") { it(\"x\") { nil } }#{around[1]}" \
           "\n  it(\"y\") { nil }\nend\n"
    ChildRSpec.project("spec/a_spec.rb" => spec) { |dir| ChildRSpec.rspec(dir, "--dry-run", listing: true) }
  end

  before(:context) do
    @refused = listing(refused)
    @listed = listing(top_level).examples&.map { |e| e["full_description"] }
  end

  it "raises its own error as it stands (REFUSED)" do
    expect(@refused.out).to include("Creating an isolated context from within a context is not allowed")
    expect(@refused.success?).to be(false)
  end

  it "lists the enclosing group's example with the flag lifted (control)" do
    expect(@listed).to include("outer y")
  end

  it "defines a top-level group with the flag lifted (TOP_LEVEL)" do
    expect(@listed&.sort).to eq(["inner x", "outer y"])
  end
end

# Claim:    an example given `caller: ["FILE:LINE"]` metadata, in a group given the same, has FILE
#           (relative to the working directory) as its file_path and LINE as its line_number, and the
#           rerun line rspec prints when it fails names FILE:LINE.
# Scope:    real use: rspec-core 3.13.7; the group is defined from a helper in another file, as
#           nmax/rspec defines it from nmax's lib, and FILE is a spec file rspec loads.
# Relied on by: Nmax::RSpecIntegration.define: a claim's examples are located at its declaration's line,
#           and their rerun lines run them (Registration, cases A, E and F).
# Fails if: rspec ignores `caller:` and locates them by their blocks (form "": no `caller:`): file_path,
#           line_number and the rerun line all name the helper's line 2 (FILE, LINE and RERUN).
# Control:  the example ran and failed on its own raise in the same run.
RSpec.describe "caller: metadata" do
  form = ", caller: [at]"

  before(:context) do
    helper = "def define_group(at)\n  RSpec.describe(\"g\"#{form}) { it(\"x\"#{form}) { raise \"red\" } }\nend\n"
    # FILE is the spec file's own path as Ruby has it, as nmax takes a site's from its frame.
    spec = "require_relative \"../helper/define\"\n\n\ndefine_group(\"\#{__FILE__}:7\")\n"
    ChildRSpec.project("helper/define.rb" => helper, "spec/a_spec.rb" => spec) do |dir|
      @run = ChildRSpec.rspec(dir, listing: true)
    end
    @example = @run.examples&.first
  end

  it "runs the example, which fails (control)" do
    expect(@run.examples&.length).to eq(1)
    expect(@example["status"]).to eq("failed")
  end

  it "sets file_path (FILE)" do
    expect(@example&.fetch("file_path")).to eq("./spec/a_spec.rb")
  end

  it "sets line_number (LINE)" do
    expect(@example&.fetch("line_number")).to eq(7)
  end

  it "names FILE:LINE in the rerun line (RERUN)" do
    expect(@run.out.lines.grep(/\Arspec /)).to eq(["rspec ./spec/a_spec.rb:7 # g x\n"])
  end
end

# Claim:    `rspec --dry-run` runs no example and no `before(:suite)` hook.
# Scope:    real use: rspec-core 3.13.7, a `before(:suite)` hook in a file `.rspec` requires.
# Relied on by: nmax/rspec's loading-ended marker (a `before(:suite)` hook) is never set in a dry run, and
#           no declaration can be late there since no example runs; nmax-ratchet's listing (RB6).
# Fails if: the hook or the example runs (mode [], a run without --dry-run: HOOK's and EXAMPLE's markers exist).
# Control:  the spec file loaded in the same run (its marker exists).
RSpec.describe "rspec --dry-run" do
  mode = ["--dry-run"]

  before(:context) do
    files = {
      ".rspec" => "--require spec_helper\n",
      "spec/spec_helper.rb" => "RSpec.configure { |c| c.before(:suite) { File.write(\"suite_ran\", \"\") } }\n",
      "spec/a_spec.rb" => "File.write(\"a_loaded\", \"\")\n" \
                          "RSpec.describe(\"g\") { it(\"x\") { File.write(\"example_ran\", \"\") } }\n"
    }
    ChildRSpec.project(files) do |dir|
      ChildRSpec.rspec(dir, *mode)
      @made = %w[a_loaded suite_ran example_ran].to_h { |f| [f, File.exist?(File.join(dir, f))] }
    end
  end

  it "loads the spec file (control)" do
    expect(@made["a_loaded"]).to be(true)
  end

  it "runs no before(:suite) hook (HOOK)" do
    expect(@made["suite_ran"]).to be(false)
  end

  it "runs no example (EXAMPLE)" do
    expect(@made["example_ran"]).to be(false)
  end
end

# Claim:    a `before(:suite)` hook registered with `prepend_before(:suite)` runs after every spec file
#           given to rspec has loaded.
# Scope:    real use: rspec-core 3.13.7, the hook in a file `.rspec` requires, as nmax/rspec registers its own.
# Relied on by: nmax/rspec's loading-ended marker: no declaration made while the files load is refused as late.
# Fails if: the hook's body runs when the configure block does (form: the body called in the configure
#           block itself): "suite" comes before the loads.
# Control:  the log holds both loads, the hook and the example, each once.
RSpec.describe "before(:suite)" do
  form = "c.prepend_before(:suite) { log(\"suite\") }"

  before(:context) do
    log = "def log(line) = File.write(\"log\", \"\#{line}\\n\", mode: \"a\")\n"
    files = {
      ".rspec" => "--require spec_helper\n",
      "spec/spec_helper.rb" => "#{log}RSpec.configure { |c| #{form} }\n",
      "spec/a_spec.rb" => "log(\"load a\")\nRSpec.describe(\"g\") { it(\"x\") { log(\"example\") } }\n",
      "spec/z_spec.rb" => "log(\"load z\")\n"
    }
    ChildRSpec.project(files) do |dir|
      ChildRSpec.rspec(dir)
      @log = File.read(File.join(dir, "log")).lines.map(&:chomp)
    end
  end

  it "logs each load, the hook and the example once (control)" do
    expect(@log.sort).to eq(["example", "load a", "load z", "suite"])
  end

  it "runs after every file loaded" do
    expect(@log.index("suite")).to be > [@log.index("load a"), @log.index("load z")].max
  end
end

# Claim:    `RSpec.current_example`, read in the thread rspec runs the example in, is nil while rspec loads
#           the spec files (LOAD), and is the running example in its `before` hook and its body (RUNS).
# Scope:    real use: rspec-core 3.13.7. Another thread the example starts sees nil (it is thread-local):
#           a declaration made there is refused as made after loading ended, not while running.
# Relied on by: Nmax::RSpecIntegration.refusal: a declaration while an example runs is refused naming
#           the example; one while the files load is not.
# Fails if: (LOAD) the file is loaded from inside an example (mode: loaded by the example, not by rspec):
#           the load read is "g x"; (RUNS) the reads come from a thread the example starts (form: in a
#           Thread): the before and body reads are "nil".
# Control:  every read was logged in the same run.
RSpec.describe "RSpec.current_example" do
  read = "RSpec.current_example&.full_description.inspect"
  form = read
  mode = ["spec/probe_spec.rb", "spec/a_spec.rb"]

  before(:context) do
    log = "def log(where, what) = File.write(\"log\", \"\#{where} \#{what}\\n\", mode: \"a\")\n"
    files = {
      ".rspec" => "--require spec_helper\n",
      "spec/spec_helper.rb" => log,
      "spec/probe_spec.rb" => "log(\"load\", #{read})\n",
      "spec/a_spec.rb" => "RSpec.describe(\"g\") do\n  before { log(\"before\", #{form}) }\n  it(\"x\") do\n    " \
                          "log(\"body\", #{form})\n    load(\"spec/probe_spec.rb\") if ARGV.length == 1\n  end\nend\n"
    }
    ChildRSpec.project(files) do |dir|
      ChildRSpec.rspec(dir, *mode)
      @log = File.read(File.join(dir, "log")).lines.map(&:chomp)
    end
  end

  it "logs the load, the before hook and the body (control)" do
    expect(@log.map { |l| l.split.first }.sort).to eq(%w[before body load])
  end

  it "is nil while rspec loads the spec files (LOAD)" do
    expect(@log.grep(/\Aload /)).to eq(["load nil"])
  end

  it "is the running example in its before hook and body (RUNS)" do
    expect(@log.grep(/\A(before|body) /)).to eq(["before \"g x\"", "body \"g x\""])
  end
end

# Claim:    rspec-core's load_spec_files evaluates a spec file given to rspec again when it was already required.
# Scope:    real use: rspec-core 3.13.7 (Configuration#load_spec_files `load`s each file to run), the spec
#           file required by the helper `.rspec` requires.
# Relied on by: Registration's idempotent re-evaluation (cases B, C, F, G and H): a file both required and
#           loaded declares twice, and the second evaluation gives the first objects back.
# Fails if: rspec skips a file already required (mode: the helper doesn't require it, so it is evaluated
#           once): the count is 1.
# Control:  the count file exists, so the file was evaluated at least once.
RSpec.describe "load_spec_files on a spec file already required" do
  mode = "require_relative \"a_spec\"\n"

  before(:context) do
    files = {
      ".rspec" => "--require spec_helper\n",
      "spec/spec_helper.rb" => mode,
      "spec/a_spec.rb" => "$evaluated = ($evaluated || 0) + 1\nFile.write(\"count\", $evaluated.to_s)\n"
    }
    ChildRSpec.project(files) do |dir|
      ChildRSpec.rspec(dir, "--dry-run")
      count = File.join(dir, "count")
      @count = File.exist?(count) ? File.read(count) : nil
    end
  end

  it "evaluates the file (control)" do
    expect(@count).not_to be_nil
  end

  it "evaluates it again" do
    expect(@count).to eq("2")
  end
end

# Claim:    RSpec numbers a top-level group one past the top-level groups it has recorded for its file, and
#           records a group only after its body ran, so a top-level group defined inside another's body (the
#           in-group flag lifted) takes the enclosing group's number (SHARED); with
#           `RSpec.world.example_group_counts_by_spec_file[file]` raised by one first, it takes the next number,
#           and every example's ID in the file is distinct (BUMPED).
# Scope:    real use: rspec-core 3.13.7 (`ExampleGroup.next_runnable_index_for`, `World#record`), the file
#           key the absolute path RSpec makes from the group's location, as Nmax::RSpecIntegration.top_level does.
# Relied on by: Nmax::RSpecIntegration.top_level: a claim declared inside a group's body (case E) gets an
#           example ID of its own, so status persistence, --only-failures and `rspec file[id]` see both.
# Fails if: (SHARED) RSpec records a group before its body (form: the inner group defined after the outer
#           one's body, so it is recorded after it): the inner group's number differs from the outer's;
#           (BUMPED) the count isn't what RSpec numbers by (form: not raised): the IDs repeat.
# Control:  the three examples are listed, the outer one as `[1:1]`.
RSpec.describe "RSpec's numbering of a top-level group defined inside another's body" do
  lift = "d = RSpec::Support.thread_local_data; n = d.delete(:in_example_group)\n  "
  bump = "RSpec.world.example_group_counts_by_spec_file[File.expand_path(\"spec/a_spec.rb\")] += 1\n  "
  inner = "RSpec.describe(\"inner\") { it(\"x\") { nil } }"
  put_back = "\n  d[:in_example_group] = n\n"
  shared = "#{lift}#{inner}#{put_back}"
  after = ""
  bumped = "#{lift}#{bump}#{inner}#{put_back}"

  # `after` is code after the outer group's body (SHARED's red puts the inner group there).
  define_method(:ids) do |body|
    spec = "RSpec.describe(\"outer\") do\n  #{body}  it(\"y\") { nil }\nend\n#{after}\n" \
           "RSpec.describe(\"later\") { it(\"z\") { nil } }\n"
    ChildRSpec.project("spec/a_spec.rb" => spec) do |dir|
      run = ChildRSpec.rspec(dir, "--dry-run", listing: true)
      run.examples&.to_h { |e| [e["full_description"], e["id"]] }
    end
  end

  before(:context) do
    @shared = ids(shared)
    @bumped = ids(bumped)
  end

  it "lists the three examples, the outer one first in its file (control)" do
    expect(@bumped&.keys&.sort).to eq(["inner x", "later z", "outer y"])
    expect(@bumped["outer y"]).to eq("./spec/a_spec.rb[1:1]")
  end

  it "gives the inner group the enclosing group's number (SHARED)" do
    expect(@shared&.fetch("inner x", nil)).to eq("./spec/a_spec.rb[1:1]")
    expect(@shared["outer y"]).to eq("./spec/a_spec.rb[1:1]")
  end

  it "gives it the next number with the count raised, every ID distinct (BUMPED)" do
    expect(@bumped&.fetch("inner x", nil)).to eq("./spec/a_spec.rb[2:1]")
    expect(@bumped.values.uniq.length).to eq(3)
  end
end
