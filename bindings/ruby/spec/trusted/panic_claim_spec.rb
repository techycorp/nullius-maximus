# frozen_string_literal: true

require "json"
require "rbconfig"

require_relative "../support/bounded_capture"
require_relative "../support/panic_probe"

# Claim:    an export made as bindings/ruby/ext/nmax's are (magnus 0.8.2's `function!` and `define_module_function`),
#           panicking with message m, raises in Ruby an exception of class `fatal` with message m, which a
#           `rescue Exception` outside a `begin … ensure … end` around the call catches (RAISES); a
#           `rescue Exception` directly around the call doesn't catch it, and the process ends with status 1,
#           printing "m (fatal)" (UNRESCUED); and in the first case the process goes on and exits 0, never killed by
#           a signal (LIVES).
# Scope:    the panic probe (spec/fixtures/panic_probe: one export, built with rb_sys's mkmf, `--locked` on
#           bindings/ruby/Cargo.lock and MACOSX_DEPLOYMENT_TARGET 11.0, as the extension is, but without the extension's
#           rb-sys `stable-api-compiled-fallback` feature and its `-include stdbool.h` bindgen argument), not the
#           extension itself, since no known input makes an export of the extension panic; Ruby 3.3.5 only,
#           rb-sys 0.9.126, darwin-arm64 (macOS 15), and linux-x64 and linux-arm64 (ubuntu-24.04, glibc 2.39), each
#           world's red below seen on each (Linux in CI run 48912661476, 2026-12-12; the abort world (SIGABRT) there,
#           and in the 2026-12-11 macOS re-run, was the probe built with panic=abort
#           (CARGO_PROFILE_RELEASE_PANIC=abort), not the stand-in named below, where the panic aborts at once instead
#           of unwinding into a C frame); each case in a spawned child Ruby. That a `rescue` outside an `ensure`
#           catches what magnus raises is undocumented CRuby behaviour,
#           observed here on 3.3.5 only.
# Why:      magnus raises a panic with `rb_exc_fatal`, which skips every `rescue` on the way out, not because
#           its class is `fatal` (a plain `raise` of class `fatal` is caught by `rescue Exception`: an assumption,
#           observed in a one-off run on Ruby 3.3.5, 2026-12-09). Source claim
#           (magnus 0.8.2 from crates.io, commit bca4ea7afe6870f27c16f5ca68f2106a6390840a, src/error.rs): "The
#           Ruby Exception will be `fatal`, terminating the Ruby process, but" / "allowing cleanup code to run."
#           (lines 290-291) and "unsafe { rb_exc_fatal(e.exception().as_rb_value()) }" (line 546).
# Relied on by: every export of Nmax::Native: a panic in the binding or the core (a bug) never aborts the
#           process, and arrives with its text. Since `rb_exc_fatal` skips the `rescue` around the call, the
#           runner (RB4) can't rescue a panic where it calls the binding. What an RSpec example does with one is
#           RB4's to test, not assume: RSpec runs examples inside `ensure` frames, so it may catch it.
# Fails if: magnus doesn't guard the export, so the panic unwinds into a C frame and the process aborts (SIGABRT:
#           LIVES' assertion, and RAISES'); magnus swallows the panic and returns (RAISES' assertion); magnus
#           raises an ordinary exception, such as RuntimeError, which the direct `rescue` catches (UNRESCUED's
#           assertion, and RAISES' class).
#           Considered, not modelled: a panic payload that isn't a string (magnus then says "panic"): our code
#           panics only with strings.
# Control:  UNRESCUED's example also runs RAISES' child in the same run and asserts the panic was caught there,
#           with its message.
RSpec.describe "a panic in an export" do
  ensured = <<~'RUBY'
    require "json"
    require ARGV[0]
    got = begin
      begin
        NmaxPanicProbe.panic_with("boom")
        "returned"
      ensure
        nil
      end
    rescue Exception => e # rubocop:disable Lint/RescueException
      [e.class.to_s, e.message]
    end
    print JSON.generate(got)
    print "\nalive"
  RUBY
  direct = <<~'RUBY'
    require ARGV[0]
    begin
      NmaxPanicProbe.panic_with("boom")
      print "returned"
    rescue Exception => e # rubocop:disable Lint/RescueException
      print "rescued #{e.class}"
    end
    print "\nalive"
  RUBY

  before(:context) { @bundle = PanicProbe.build! }

  define_method(:child) do |code|
    BoundedCapture.capture3({ "RUST_BACKTRACE" => "0" }, RbConfig.ruby, "-e", code, @bundle)
  end

  it "raises fatal with the panic's message, caught outside an ensure (RAISES)" do
    out, = child(ensured)
    expect(out.lines.first&.chomp).to eq(JSON.generate(%w[fatal boom]))
  end

  it "isn't caught by a rescue directly around the call, and ends the process (UNRESCUED)" do
    caught, = child(ensured)
    expect(caught.lines.first.to_s).to match(/\A\["\w+","boom"\]$/)
    out, err, status = child(direct)
    expect([out, status.exitstatus, err.lines.grep(/boom \(fatal\)/).length]).to eq(["", 1, 1])
  end

  it "lets the process go on (LIVES)" do
    out, _, status = child(ensured)
    expect([status.termsig, status.exitstatus, out.lines.last]).to eq([nil, 0, "alive"])
  end
end
