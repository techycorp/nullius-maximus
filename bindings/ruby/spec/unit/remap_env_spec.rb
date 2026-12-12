# frozen_string_literal: true

require_relative "../../scripts/remap_env"

# RemapEnv (scripts/remap_env.rb): the variables that would drop or beat the
# path remap in rb_sys's build, refused by extconf.rb and scripts/compile.rb.
RSpec.describe RemapEnv, :pure do
  it "finds nothing in an environment without them, an inherited RUSTFLAGS without a remap included" do
    expect(described_class.problems({ "PATH" => "/usr/bin", "RUSTFLAGS" => "-D warnings" })).to eq([])
  end

  it "refuses CARGO_ENCODED_RUSTFLAGS, which cargo reads in place of RUSTFLAGS" do
    expect(described_class.problems({ "CARGO_ENCODED_RUSTFLAGS" => "" })).to eq(
      ["CARGO_ENCODED_RUSTFLAGS is set, and cargo would read it in place of RUSTFLAGS, dropping the path remap; " \
       "unset it"]
    )
  end

  it "refuses CARGO_BUILD_RUSTFLAGS and CARGO_TARGET_<triple>_RUSTFLAGS, which RUSTFLAGS makes cargo ignore" do
    vars = { "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS" => "-g", "CARGO_BUILD_RUSTFLAGS" => "-g" }
    expect(described_class.problems(vars)).to eq(
      %w[CARGO_BUILD_RUSTFLAGS CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS].map do |name|
        "#{name} is set, and the RUSTFLAGS rb_sys sets would make cargo ignore it; unset it, or move its flags " \
          "into RUSTFLAGS"
      end
    )
  end

  it "refuses RB_SYS_EXTRA_RUSTFLAGS, which replaces the remap in rb_sys's Makefile" do
    expect(described_class.problems({ "RB_SYS_EXTRA_RUSTFLAGS" => "-g" })).to eq(
      ["RB_SYS_EXTRA_RUSTFLAGS is set, and it would replace the path remap in rb_sys's Makefile; unset it"]
    )
  end

  it "refuses an inherited RUSTFLAGS holding --remap-path-prefix, which rb_sys puts after the remap" do
    expect(described_class.problems({ "RUSTFLAGS" => "-g --remap-path-prefix=/a=/b" })).to eq(
      ["RUSTFLAGS holds --remap-path-prefix, which rb_sys's Makefile puts after the path remap, so it would " \
       "win; unset it"]
    )
  end
end
