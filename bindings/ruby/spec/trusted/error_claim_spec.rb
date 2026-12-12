# frozen_string_literal: true

require_relative "../support/native"

# Claim:    an export of bindings/ruby/ext/nmax (magnus 0.8.2's `function!`) returning `Err(magnus::Error::new(c, m))`,
#           where c is the class the extension's init defines with magnus's `define_error("Error", <StandardError>)`
#           under the module `Nmax`, raises in Ruby an exception whose class is exactly `Nmax::Error`, a subclass of
#           `StandardError`, and whose message is exactly m.
# Scope:    real use: the gate's build (lib/nmax/nmax.bundle; nmax.so on Linux), Ruby 3.3.5, rb-sys 0.9.126,
#           darwin-arm64 (macOS 15), and linux-x64 and linux-arm64 (ubuntu-24.04, glibc 2.39) on a green CI run, reds
#           seen on darwin-arm64 (Q110 a); the binding's run-table refusal (`verdict_table` given a row twice).
# Relied on by: every binding call that refuses its input (bindings/ruby/ext/nmax/src/lib.rs's `refused`, and every
#           refusal of read.rs): the Ruby side sees a raised exception, never a value it might take for a result;
#           and, since it is a StandardError and not an assertion failure, a refusal raised inside a clause errors
#           the run (writer's call 3, RB4).
# Fails if: magnus hands the error back as a value (the call returns: RAISES' assertion), raises another class
#           than the one given (CLASS' assertion), `define_error` bases the class outside StandardError (BASE's
#           assertion), or the message arrives changed, such as prefixed (MESSAGE's assertion). Considered, not
#           modelled: magnus raising the class given with the message as a cause of another exception; CLASS and
#           MESSAGE both see that.
# Control:  the same call with the row given once returns a green verdict.
RSpec.describe "a binding refusal arrives as Nmax::Error" do
  before(:context) { NativeSupport.load! }

  row = { claim: "c0", clause: "k0", outcome: :pass }.freeze
  raw = { kind: :raw, claim: { id: "c0", about: "a0", clauses: ["k0"], needs: [], evidence: { kind: :source } } }.freeze
  refusal = "nmax: run table: real row claim c0, clause k0 given twice"

  define_method(:table) { |real| { stand_in: [], unreachable: [], real: real, ctl: [], proc: [] } }
  define_method(:refused) { NativeSupport.raised { Nmax::Native.verdict_table(table([row, row]), raw, :real) } }

  it "returns the verdict when the row is given once (control)" do
    expect(Nmax::Native.verdict_table(table([row]), raw, :real)).to eq(green: true, reasons: [])
  end

  it "raises (RAISES)" do
    expect(refused).to be_a(Exception)
  end

  it "raises exactly Nmax::Error (CLASS)" do
    expect(refused.class).to equal(Nmax::Error)
  end

  it "makes Nmax::Error a StandardError (BASE)" do
    expect(Nmax::Error.ancestors).to include(StandardError)
  end

  it "keeps the message exactly (MESSAGE)" do
    expect(refused&.message).to eq(refusal)
  end
end
