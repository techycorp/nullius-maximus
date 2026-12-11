# frozen_string_literal: true

require_relative "../support/child_rspec"

# Ruby's behaviours registration relies on (the archive's ruby-wrapper plan,
# RB3's trusted claims), each in a spawned plain Ruby 3.3.5 with no gem set
# up. Each block's `form` local is the call as nmax's relying code meets it;
# a clause's red is the block run with it set to its Fails-if world (a
# patch, reverted).

# Claim:    `require` evaluates a file once per realpath: requiring it by its path, then through a symlink
#           to it, evaluates it once.
# Scope:    real use: Ruby 3.3.5, absolute paths, the symlink in the same directory.
# Relied on by: Registration: a support file required through two paths registers once before any key
#           is compared (case G's support file, required by spec_helper, then loaded by rspec as the
#           symlinked spec, is a re-evaluation by `load`, which this claim doesn't cover).
# Fails if: each path evaluates it (form `load`, which evaluates every time): the count is 2.
# Control:  the file was evaluated (the count is at least 1).
RSpec.describe "require through a symlink" do
  form = "require"

  before(:context) do
    ChildRSpec.project("real.rb" => "$count = ($count || 0) + 1\n") do |dir|
      File.symlink(File.join(dir, "real.rb"), File.join(dir, "link.rb"))
      code = "#{form} File.join(Dir.pwd, \"real.rb\"); #{form} File.join(Dir.pwd, \"link.rb\"); print $count"
      @run = ChildRSpec.ruby(dir, "-e", code)
    end
  end

  it "evaluates the file (control)" do
    expect([@run.success?, @run.err]).to eq([true, ""])
    expect(@run.out.to_i).to be >= 1
  end

  it "evaluates it once" do
    expect(@run.out).to eq("1")
  end
end

# Claim:    for code `eval` runs without a file argument, `caller_locations`' frame has a path that isn't a
#           file's ("(eval at FILE:LINE)" under 3.3.5, LINE the eval call's: PATH) and no absolute_path (ABSOLUTE).
# Scope:    real use: Ruby 3.3.5, `Kernel#eval` of a string in a script file.
# Relied on by: Registration.site, which takes `absolute_path || path`: a declaration evaluated from a
#           string is refused as having no file, with that path in its message.
# Fails if: (PATH) eval names a real file (form: eval given the script's own path as its file): the path
#           is the script's; (ABSOLUTE, and PATH) eval'd code is located like the script's own (form: the
#           call outside eval): absolute_path is the script's path.
# Control:  a frame was read: its line is an Integer.
RSpec.describe "caller_locations inside eval" do
  form = "eval(\"caller_locations(0, 1).first\", binding)"

  before(:context) do
    script = "require \"json\"\nl = #{form}\n" \
             "print JSON.generate([l.path, l.absolute_path, l.lineno, File.file?(l.path)])\n"
    ChildRSpec.project("probe.rb" => script) do |dir|
      @script = File.join(dir, "probe.rb")
      run = ChildRSpec.ruby(dir, @script)
      @path, @absolute, @line, @file = run.success? ? JSON.parse(run.out) : []
    end
  end

  it "reads a frame (control)" do
    expect(@line).to be_a(Integer)
  end

  it "gives a path that isn't a file's (PATH)" do
    expect(@path).to eq("(eval at #{@script}:2)")
    expect(@file).to be(false)
  end

  it "gives no absolute_path (ABSOLUTE)" do
    expect(@line).not_to be_nil
    expect(@absolute).to be_nil
  end
end
