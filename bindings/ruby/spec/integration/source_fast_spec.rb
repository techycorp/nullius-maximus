# frozen_string_literal: true

require "tmpdir"
require_relative "../support/bounded_capture"
require_relative "../support/child_rspec"

# A source claim's generated `nmax_fast` (RB9; TS T7's source-fast.test.ts),
# in child rspec runs on fixture projects: it refuses a source into the own
# repo of the git repository holding the declaring file, with no network,
# and passes one elsewhere. git runs as nmax runs it, its global and system
# config replaced, so the user's `insteadOf` rules can't change the answer.
RSpec.describe "a source claim's nmax_fast" do
  sha = "d64421a1fcd56d17b6a6347935246fbd22052b74"
  git_env = { "GIT_CONFIG_GLOBAL" => "/dev/null", "GIT_CONFIG_NOSYSTEM" => "1",
              "GIT_CEILING_DIRECTORIES" => File.realpath(Dir.tmpdir) }
  define_method(:git_env) { git_env }

  claims = lambda do |*repos|
    repos.map do |name, repo|
      "Nmax.source(:#{name}, about: \"github:#{repo}\", statement: \"the file says so\", scope: \"a fixture\", " \
        "version: Nmax.exact(\"#{sha}\"), sources: [{ url: \"https://github.com/#{repo}/blob/#{sha}/x.rs\", " \
        "quote: \"the words\" }])\n"
    end.join
  end
  header = "the file says so\n  scope: a fixture\n  version: exact(\"#{sha}\")"
  own = "the claim's sources break a rule:\n  source 1 points into this claim's own repo (github.com/%s): evidence " \
        "we wrote ourselves is circular; write a test, or declare an assumption"
  define_method(:refused) { |repo| "#{header}\n#{format(own, repo)}" }

  def git(dir, *args)
    out, status = BoundedCapture.capture2e(git_env, "git", *args, chdir: dir)
    raise "git #{args.join(' ')}: #{out}" unless status.success?
  end

  def run(files, root = ".")
    ChildRSpec.project({ ".rspec" => "--require spec_helper\n",
                         "spec/spec_helper.rb" => "require \"nmax/rspec\"\n" }.merge(files)) do |dir|
      yield dir if block_given?
      ChildRSpec.rspec(dir, root, listing: true, env: git_env)
    end
  end

  def outcomes(run)
    run.examples&.to_h { |e| [e["full_description"], [e["status"], e.dig("exception", "message").to_s]] }
  end

  it "refuses a source into the own repo, asked of git in the declaring file's repository, and passes one " \
     "elsewhere" do
    result = run("spec/sources_spec.rb" => claims.call(%w[into_own o/r], %w[elsewhere o/r2])) do |dir|
      git(dir, "init", "-q")
      git(dir, "remote", "add", "origin", "git@github.com:o/r.git")
    end
    got = outcomes(result)
    expect(got&.keys).to contain_exactly("into_own nmax_fast", "elsewhere nmax_fast"), result.out + result.err
    expect(got["elsewhere nmax_fast"]).to eq(["passed", ""])
    expect(got["into_own nmax_fast"]).to eq(["failed", refused("o/r")])
  end

  it "refuses nothing where the declaring file is in no repository" do
    result = run("spec/sources_spec.rb" => claims.call(%w[into_own o/r], %w[elsewhere o/r2]))
    expect(outcomes(result)&.values).to eq([["passed", ""], ["passed", ""]]), result.out + result.err
  end

  it "asks git in the declaring file's directory, not rspec's working directory" do
    result = run({ "sub/spec/s_spec.rb" => claims.call(%w[into_sub o/sub], %w[into_root o/root]) },
                 "sub/spec") do |dir|
      git(dir, "init", "-q")
      git(dir, "remote", "add", "origin", "git@github.com:o/root.git")
      git(File.join(dir, "sub"), "init", "-q")
      git(File.join(dir, "sub"), "remote", "add", "origin", "git@github.com:o/sub.git")
    end
    got = outcomes(result)
    expect(got&.keys).to contain_exactly("into_sub nmax_fast", "into_root nmax_fast"), result.out + result.err
    expect(got["into_root nmax_fast"]).to eq(["passed", ""])
    expect(got["into_sub nmax_fast"]).to eq(["failed", refused("o/sub")])
  end
end
