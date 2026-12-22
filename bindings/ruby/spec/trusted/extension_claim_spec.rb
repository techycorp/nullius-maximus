# frozen_string_literal: true

require "fileutils"
require "json"
require "rbconfig"
require "tmpdir"

require_relative "../../lib/nmax/platform"
require_relative "../support/bounded_capture"

# Claim:    Ruby 3.3.5, `require "nmax"` on a copy of bindings/ruby/lib holding the gate's build of
#           bindings/ruby/ext/nmax (this platform's bundle, from Nmax::Platform: lib/nmax/nmax.bundle on macOS,
#           lib/nmax/nmax.so on Linux; and build.json) loads that bundle file as an extension (LOADS) whose module
#           `Nmax::Native` has exactly the binding's twenty-three module functions, and which defines `Nmax::Error`,
#           a class (EXPORTS).
# Scope:    magnus 0.8.2, rb-sys 0.9.126, the gate's `rake compile` build; the require runs in a child Ruby (`-I` the
#           copy, no Bundler), so the copy's bundle is the one loaded (asserted by its path); darwin-arm64
#           (macOS 15), and linux-x64 and linux-arm64 (ubuntu-24.04, glibc 2.39), reds seen on each (Linux in CI run
#           48912661476, 2026-12-12).
# Relied on by: every call into the core from the gem's Ruby code goes through `Nmax::Native` (RB3 onward); the
#           loader (lib/nmax/loader.rb) requires the bundle by path.
# Fails if: the file isn't a loadable extension: Ruby's require raises LoadError, and LOADS' assertion shows its
#           message (seen red with a text file written over the copy's bundle: dlopen's "not valid mach-o file" on
#           macOS, "invalid ELF header" on Linux, the latter in CI run 48912661476); or a function is missing or
#           extra (an export not defined, a test-only one defined), or `Nmax::Error` isn't there, and EXPORTS'
#           assertion shows the list (seen red with `table_of_runs` not defined, on each OS above).
# Control:  a positive claim: both clauses assert what was loaded.
RSpec.describe "the extension loads with exactly its exports" do
  lib = File.expand_path("../../lib", __dir__)
  # This platform's bundle file name (nmax.bundle on macOS, nmax.so on Linux).
  bundle = Nmax::Platform.target(ruby_platform: RUBY_PLATFORM).fetch(:bundle)
  functions = %w[
    announce assumption_report check_assumption check_claim check_perturbation check_source check_stand_in
    check_subject judge judge_real plan ratchet_count ratchet_judge real_skip red_text source_fast
    source_real strict_refusal table_of_runs validate validate_model verdict_table version
  ]
  # Requires nmax from the copy and prints the bundle loaded, Nmax::Native's functions and Nmax::Error's kind,
  # or the load's error.
  child = <<~RUBY
    require "json"
    begin
      require "nmax"
    rescue LoadError => e
      print JSON.generate(load_error: e.message)
      exit
    end
    print JSON.generate(
      file: $LOADED_FEATURES.grep(/\\/nmax\\/#{Regexp.escape(bundle)}\\z/),
      exports: Nmax::Native.singleton_methods(false).map(&:to_s).sort,
      error_class: Nmax.const_defined?(:Error, false) ? Nmax.const_get(:Error).class.to_s : nil
    )
  RUBY

  around do |example|
    Dir.mktmpdir("nmax-extension-") do |dir|
      @copy = File.join(dir, "lib")
      FileUtils.cp_r(lib, @copy)
      example.run
    end
  end

  define_method(:loaded) do
    out, err, status = BoundedCapture.capture3(Bundler.unbundled_env, RbConfig.ruby, "-I", @copy, "-e", child,
                                               unsetenv_others: true)
    expect([status.success?, err]).to eq([true, ""])
    JSON.parse(out)
  end

  it "loads the copy's bundle (LOADS)" do
    got = loaded
    expect(got.fetch("load_error", "loaded")).to eq("loaded")
    expect(got["file"]).to eq([File.realpath(File.join(@copy, "nmax", bundle))])
  end

  it "exports exactly the binding's functions and Nmax::Error (EXPORTS)" do
    got = loaded
    expect([got["exports"], got["error_class"]]).to eq([functions, "Class"])
  end
end
