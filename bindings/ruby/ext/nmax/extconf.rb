# frozen_string_literal: true

require "mkmf"
require "open3"
require "rb_sys/mkmf"

# Cargo reads CARGO_ENCODED_RUSTFLAGS in place of RUSTFLAGS, which would drop the remap below.
if ENV.key?("CARGO_ENCODED_RUSTFLAGS")
  abort "extconf: CARGO_ENCODED_RUSTFLAGS is set, and cargo would read it in place of RUSTFLAGS, dropping the " \
        "path remap; unset it"
end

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
  # rb_sys exports these into RUSTFLAGS for cargo, so they reach a build in rb-sys-dock too.
  r.extra_rustflags = remap.lines(chomp: true).reject(&:empty?)
  # Builds only from the committed bindings/ruby/Cargo.lock.
  r.extra_cargo_args << "--locked"
  r.features = ["local-network"] if test_build
end
