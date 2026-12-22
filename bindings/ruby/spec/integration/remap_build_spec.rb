# frozen_string_literal: true

require "rbconfig"
require "tmpdir"

require_relative "../support/bounded_capture"

# The Ruby extension's remapped build (P2's plan, 2.6): extconf.rb puts
# scripts/remap-rustflags' flags in the Makefile's RB_SYS_EXTRA_RUSTFLAGS,
# which rb_sys exports into RUSTFLAGS for cargo; it refuses
# CARGO_ENCODED_RUSTFLAGS, which cargo reads in place of RUSTFLAGS; and the
# Rakefile sends rake's build to bindings/ruby/target/remapped, apart from
# the plain cargo runs' bindings/ruby/target.
RSpec.describe "the remapped Ruby build" do
  rb = File.expand_path("../..", __dir__)
  root = File.expand_path("../..", rb)

  around do |example|
    Dir.mktmpdir("nmax-extconf-") do |dir|
      @dir = dir
      example.run
    end
  end

  def extconf(extra = {})
    BoundedCapture.capture2e({ "CARGO_ENCODED_RUSTFLAGS" => nil }.merge(extra), RbConfig.ruby,
                             File.join(File.expand_path("../..", __dir__), "ext", "nmax", "extconf.rb"),
                             chdir: @dir, limit: BoundedCapture::BUILD_LIMIT)
  end

  it "writes the remap flags, the repo root's to /nmax among them, into RB_SYS_EXTRA_RUSTFLAGS" do
    log, status = extconf
    expect(status.success?).to be(true), log
    line = File.readlines(File.join(@dir, "Makefile")).find { |l| l.start_with?("RB_SYS_EXTRA_RUSTFLAGS") }
    expect(line).not_to be_nil
    expect(line).to include("--remap-path-prefix=#{File.realpath(root)}=/nmax")
    expect(line).to include("=/cargo", "=/rustup")
  end

  it "refuses CARGO_ENCODED_RUSTFLAGS, naming it, and writes no Makefile" do
    log, status = extconf("CARGO_ENCODED_RUSTFLAGS" => "-Copt-level=1")
    expect(status.success?).to be(false)
    expect(log).to include("extconf: CARGO_ENCODED_RUSTFLAGS is set, and cargo would read it in place of RUSTFLAGS")
    expect(File.exist?(File.join(@dir, "Makefile"))).to be(false)
  end

  it "refuses RB_SYS_EXTRA_RUSTFLAGS, which would replace the remap, and writes no Makefile" do
    log, status = extconf("RB_SYS_EXTRA_RUSTFLAGS" => "-g")
    expect(status.success?).to be(false)
    expect(log).to include("extconf: RB_SYS_EXTRA_RUSTFLAGS is set, and it would replace the path remap")
    expect(File.exist?(File.join(@dir, "Makefile"))).to be(false)
  end

  it "refuses an inherited RUSTFLAGS holding --remap-path-prefix, and writes no Makefile" do
    log, status = extconf("RUSTFLAGS" => "--remap-path-prefix=/a=/b")
    expect(status.success?).to be(false)
    expect(log).to include("extconf: RUSTFLAGS holds --remap-path-prefix")
    expect(File.exist?(File.join(@dir, "Makefile"))).to be(false)
  end

  it "has scripts/compile.rb refuse RB_SYS_EXTRA_RUSTFLAGS before rake runs, so a configured build can't skip it" do
    log, status = BoundedCapture.capture2e({ "RB_SYS_EXTRA_RUSTFLAGS" => "-g" }, RbConfig.ruby,
                                           File.join(rb, "scripts", "compile.rb"),
                                           chdir: rb, limit: BoundedCapture::BUILD_LIMIT)
    expect(status.success?).to be(false)
    expect(log).to include("compile: RB_SYS_EXTRA_RUSTFLAGS is set, and it would replace the path remap")
    expect(log).not_to include("cargo")
  end

  it "has rake build into bindings/ruby/target/remapped when RB_SYS_CARGO_TARGET_DIR is unset" do
    code = 'require "rake"; load "Rakefile"; Rake::Task["rb_sys:env:default"].invoke; ' \
           'print ENV.fetch("RB_SYS_CARGO_TARGET_DIR")'
    out, status = BoundedCapture.capture2e({ "RB_SYS_CARGO_TARGET_DIR" => nil }, RbConfig.ruby, "-e", code,
                                           chdir: rb, limit: BoundedCapture::BUILD_LIMIT)
    expect(status.success?).to be(true), out
    expect(out).to eq(File.join(rb, "target", "remapped"))
  end
end
