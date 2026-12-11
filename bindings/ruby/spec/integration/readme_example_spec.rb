# frozen_string_literal: true

require_relative "../support/child_rspec"

# README.md's Ruby example, run as written: each fenced `ruby` block whose
# first line names a file (`# spec/spec_helper.rb`) is written to that path
# in a throwaway project, and rspec runs there as a consumer's would, with
# nmax on the load path (ChildRSpec). Editing the README's example edits
# what runs here. The gem's own README.md (bindings/ruby/README.md) shows the same
# blocks, checked equal.
RSpec.describe "README.md's Ruby example" do
  readme = File.expand_path("../../../../README.md", __dir__)
  define_method(:readme) { readme }

  # The README's Ruby blocks that name their file: path => text.
  def files
    files_of(File.read(readme))
  end

  def files_of(markdown)
    named = markdown.scan(/^ *```ruby\n(.*?)^ *```$/m).flatten.filter_map do |block|
      lines = block.lines.map { |l| l.sub(/\A {2}/, "") }
      path = lines.first[%r{\A# (spec/\S+\.rb)$}, 1]
      [path, lines.join] if path
    end
    twice = named.map(&:first).tally.select { |_, n| n > 1 }.keys
    raise "README.md names #{twice.join(', ')} in more than one ruby block" unless twice.empty?

    named.to_h
  end

  it "refuses two blocks naming the same file, rather than keep the last" do
    markdown = "```ruby\n# spec/a_spec.rb\nfirst\n```\n\n```ruby\n# spec/a_spec.rb\nsecond\n```\n"
    expect { files_of(markdown) }
      .to raise_error(RuntimeError, "README.md names spec/a_spec.rb in more than one ruby block")
  end

  it "names a spec_helper and a spec file" do
    expect(files.keys).to include("spec/spec_helper.rb").and(include(a_string_matching(%r{\Aspec/.+_spec\.rb\z})))
  end

  it "is the gem's README.md example too, block for block" do
    expect(files_of(File.read(File.expand_path("../../README.md", __dir__)))).to eq(files)
  end

  it "runs green as written: each claim's nmax_fast, and nmax_real too under NMAX_REAL=1" do
    ChildRSpec.project(files.merge(".rspec" => "--require spec_helper\n")) do |dir|
      fast = ChildRSpec.rspec(dir, listing: true)
      expect(fast.examples&.map { |e| [e["full_description"], e["status"]] })
        .to eq([["known_address nmax_fast", "passed"]]), fast.out + fast.err
      real = ChildRSpec.rspec(dir, listing: true, env: { "NMAX_REAL" => "1" })
      expect(real.examples&.map { |e| [e["full_description"], e["status"]] }&.sort)
        .to eq([["known_address nmax_fast", "passed"], ["known_address nmax_real", "passed"]]), real.out + real.err
    end
  end
end
