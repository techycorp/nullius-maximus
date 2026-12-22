# frozen_string_literal: true

require "fileutils"
require "rbconfig"

require_relative "bounded_capture"

# The panic probe (spec/fixtures/panic_probe): built with rb_sys's mkmf in
# bindings/ruby/tmp/panic-probe, where cargo keeps its own target dir between runs, so
# only the first build compiles magnus and rb-sys.
module PanicProbe
  DIR = File.expand_path("../../tmp/panic-probe", __dir__)
  EXTCONF = File.expand_path("../fixtures/panic_probe/extconf.rb", __dir__)

  module_function

  # The built bundle's path; a failed build raises with its output. The
  # old bundle is removed first, so make writes a new file: after a source
  # change, a child loading the bundle make rewrote in place was killed by
  # SIGKILL (observed at RB5, Ruby 3.3.5, macOS darwin-arm64, reverting a
  # probe perturbation; a fresh file loaded).
  def build!
    FileUtils.mkdir_p(DIR)
    FileUtils.rm_f(File.join(DIR, "nmax_panic_probe.#{RbConfig::CONFIG['DLEXT']}"))
    [[RbConfig.ruby, EXTCONF], ["make"]].each do |cmd|
      out, status = BoundedCapture.capture2e(*cmd, chdir: DIR, limit: BoundedCapture::BUILD_LIMIT)
      raise "panic probe: #{cmd.join(' ')} failed:\n#{out}" unless status.success?
    end
    bundle = File.join(DIR, "nmax_panic_probe.#{RbConfig::CONFIG['DLEXT']}")
    raise "panic probe: no #{bundle} after make" unless File.file?(bundle)

    bundle
  end
end
