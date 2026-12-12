# frozen_string_literal: true

require "fileutils"
require "json"
require "rbconfig"
require "tmpdir"

require_relative "bounded_capture"

# Child rspec runs on throwaway fixture projects (spawned, never forked:
# lessons 22 and 24). Each project is a temp dir holding the files given;
# rspec-core is this bundle's (the child inherits `bundle exec`'s
# environment), nmax is bindings/ruby/lib on the load path, and the child's HOME is the
# project, so no ~/.rspec or SPEC_OPTS reaches it. Each run has a limit
# (BoundedCapture).
module ChildRSpec
  LIB = File.expand_path("../../lib", __dir__)
  EXE = File.expand_path("../../exe", __dir__)

  # The result of one child run: its exit status, output and, for a run
  # given `listing: true`, the JSON formatter's examples.
  Run = Struct.new(:status, :out, :err, :examples, keyword_init: true) do
    def success?
      status.success?
    end

    # Each example as `[full_description, file:line]`, the file relative to the project.
    def listed
      examples.map { |e| [e["full_description"], "#{e['file_path']}:#{e['line_number']}"] }
    end
  end

  module_function

  # Writes `files` (path => text) into a new project dir and yields it.
  def project(files)
    Dir.mktmpdir("nmax-child-") do |dir|
      files.each do |path, text|
        full = File.join(dir, path)
        FileUtils.mkdir_p(File.dirname(full))
        File.write(full, text)
      end
      yield dir
    end
  end

  # rspec in `dir` with `args`; with `listing`, through the JSON formatter
  # into a file, whose examples the result carries.
  def rspec(dir, *args, listing: false, env: {})
    out_file = File.join(dir, "listing.json")
    format = listing ? ["--format", "json", "--out", out_file, "--format", "progress"] : []
    child_env = { "HOME" => dir, "SPEC_OPTS" => nil, "XDG_CONFIG_HOME" => nil, "NMAX_REAL" => nil }.merge(env)
    rspec = Gem.bin_path("rspec-core", "rspec")
    out, err, status = BoundedCapture.capture3(child_env, RbConfig.ruby, "-I", LIB, rspec, *format, *args, chdir: dir)
    # An aborted child leaves the listing empty: no examples, not a parse error.
    examples = listing && File.size?(out_file) ? JSON.parse(File.read(out_file))["examples"] : nil
    Run.new(status: status, out: out, err: err, examples: examples)
  end

  # One of the gem's bins (exe/<name>) under this Ruby in `dir`, as rspec is
  # run above: HOME the project, no SPEC_OPTS, NMAX_REAL and
  # NMAX_GUARD_REPORT unset unless `vars` sets them.
  def bin(dir, name, *args, vars: {})
    out, err, status = BoundedCapture.capture3(bin_vars(dir, vars), RbConfig.ruby, File.join(EXE, name), *args,
                                               chdir: dir)
    Run.new(status: status, out: out, err: err, examples: nil)
  end

  def bin_vars(dir, vars)
    { "HOME" => dir, "SPEC_OPTS" => nil, "XDG_CONFIG_HOME" => nil, "NMAX_REAL" => nil,
      "NMAX_GUARD_REPORT" => nil }.merge(vars)
  end

  # A plain Ruby in `dir` with bindings/ruby/lib on the load path, in the environment
  # from before this run's Bundler, so no gem is set up, and with this Ruby's own gem
  # paths: a Bundler that installed its locked version and restarted (a Ruby whose
  # default Bundler is older than Gemfile.lock's) records the bundle's GEM_HOME and
  # GEM_PATH as that environment's.
  def ruby(dir, *args)
    plain = Bundler.unbundled_env.except("GEM_HOME", "GEM_PATH")
    out, err, status = BoundedCapture.capture3(plain, RbConfig.ruby, "-I", LIB, *args,
                                               chdir: dir, unsetenv_others: true)
    Run.new(status: status, out: out, err: err, examples: nil)
  end
end
