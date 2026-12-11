# frozen_string_literal: true

# The gate's Ruby is mise.toml's pin (lesson 10): every rb-check step runs
# through `mise exec --`, so a suite on another Ruby means a step escaped it.
RSpec.describe "the toolchain" do
  it "runs on the Ruby mise.toml pins" do
    pin = File.read(File.expand_path("../../../../mise.toml", __dir__))[/^ruby = "([^"]+)"$/, 1]
    expect(pin).not_to be_nil
    expect(RUBY_VERSION).to eq(pin)
  end
end
