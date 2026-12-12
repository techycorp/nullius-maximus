# frozen_string_literal: true

require "mkmf"
require "open3"
require "rb_sys/mkmf"
require_relative "../../scripts/remap_env"

# The variables that would drop or beat the remap below (scripts/remap_env.rb).
remap_problems = RemapEnv.problems(ENV.to_h)
abort "extconf: #{remap_problems.join('; ')}" unless remap_problems.empty?

# scripts/remap-rustflags' flags (P2's plan, 2.6), one per line: they map the repo root, cargo home and the
# rustc sysroot to /nmax, /cargo and /rustup, keeping the build machine's paths out of the bundle.
remap_script = File.expand_path("../../../../scripts/remap-rustflags", __dir__)
remap, remap_status = Open3.capture2(remap_script)
abort "extconf: #{remap_script} failed" unless remap_status.success?

# NMAX_RB_TEST_BUILD=1 (scripts/build-test-ext.rb) builds the test bundle:
# nmax_test.bundle with the local-network feature, never shipped.
test_build = ENV.fetch("NMAX_RB_TEST_BUILD", nil) == "1"

create_rust_makefile(test_build ? "nmax_test/nmax_test" : "nmax/nmax") do |r|
  # Ruby 3.2 built in C23 mode (e.g. GCC 15's default) has no HAVE_STDBOOL_H, so its headers leave
  # `bool` undefined for bindgen's libclang, which parses as gnu17: "unknown type name 'bool'"
  # (https://bugs.ruby-lang.org/issues/21340). Including stdbool.h first defines it (outpunch's).
  r.env = {
    "BINDGEN_EXTRA_CLANG_ARGS" => [ENV.fetch("BINDGEN_EXTRA_CLANG_ARGS", nil), "-include stdbool.h"].compact.join(" "),
    # The oldest macOS the bundle loads on, recorded as its minos (LC_BUILD_VERSION).
    "MACOSX_DEPLOYMENT_TARGET" => "11.0"
  }
  # rb_sys's Makefile exports these into RUSTFLAGS for cargo, before any inherited RUSTFLAGS
  # (scripts/remap_env.rb quotes it). That they reach a build in rb-sys-dock the same way is an
  # assumption until part 7's dry run.
  r.extra_rustflags = remap.lines(chomp: true).reject(&:empty?)
  # Builds only from the committed bindings/ruby/Cargo.lock.
  r.extra_cargo_args << "--locked"
  r.features = ["local-network"] if test_build
end
