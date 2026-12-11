# frozen_string_literal: true

# Builds the panic probe the way ext/nmax/extconf.rb builds the extension
# (rb_sys's mkmf, the committed bindings/ruby/Cargo.lock), into the directory it runs
# in: spec/support/panic_probe.rb runs it in bindings/ruby/tmp/panic-probe.

require "mkmf"
require "rb_sys/mkmf"

create_rust_makefile("nmax_panic_probe") do |r|
  r.env = { "MACOSX_DEPLOYMENT_TARGET" => "11.0" }
  r.extra_cargo_args << "--locked"
end
