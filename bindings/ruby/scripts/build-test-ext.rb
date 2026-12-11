# frozen_string_literal: true

# Builds the test bundle (the archive's ruby-wrapper plan, "The test
# bundle"): ext/nmax with the local-network feature, as nmax_test.bundle
# defining NmaxTest::Native.source_real_local, installed to
# lib/nmax_test/nmax_test.bundle (gitignored, never in the gem). extconf and
# make run in bindings/ruby/tmp/test-ext, where cargo keeps its own target dir between
# runs (the panic probe's pattern), with NMAX_RB_TEST_BUILD=1, which makes
# extconf name the target nmax_test and turn the feature on.
#
# rb_sys's Makefile copies $(RUSTLIB), named after the target
# (libnmax_test.dylib), but cargo names the library after the crate
# (libnmax.dylib): make failed with "cp: target/release/libnmax_test.dylib:
# No such file or directory" (rb_sys 0.9.126, 2026-12-10). So make is given
# RUSTLIB naming the crate's library; the bundle is still nmax_test.bundle,
# whose Init_nmax_test magnus defines (`#[magnus::init(name = "nmax_test")]`).
#
# Run from bindings/ruby/: `mise exec -- bundle exec ruby scripts/build-test-ext.rb`.

require "fileutils"
require "open3"
require "rbconfig"

rb = File.expand_path("..", __dir__)
dir = File.join(rb, "tmp", "test-ext")
dlext = RbConfig::CONFIG["DLEXT"]
built = File.join(dir, "nmax_test.#{dlext}")
installed = File.join(rb, "lib", "nmax_test", "nmax_test.#{dlext}")

FileUtils.mkdir_p(dir)
# make writes a new file, and the old install is removed before the copy: a
# bundle rewritten in place was killed by SIGKILL on load (the panic probe's
# finding, RB5).
FileUtils.rm_f([built, installed])
steps = [
  [RbConfig.ruby, File.join(rb, "ext", "nmax", "extconf.rb")],
  ["make", "RUSTLIB=$(RUSTLIBDIR)/$(SOEXT_PREFIX)nmax.$(SOEXT)"]
]
steps.each do |cmd|
  out, status = Open3.capture2e({ "NMAX_RB_TEST_BUILD" => "1" }, *cmd, chdir: dir)
  abort "build-test-ext: #{cmd.join(' ')} failed:\n#{out}" unless status.success?
end
abort "build-test-ext: no #{built} after make" unless File.file?(built)

FileUtils.mkdir_p(File.dirname(installed))
FileUtils.cp(built, installed)
warn "build-test-ext: #{installed.delete_prefix("#{rb}/")}"
