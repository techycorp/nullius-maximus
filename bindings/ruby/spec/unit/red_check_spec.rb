# frozen_string_literal: true

require_relative "../../scripts/red-check"

# scripts/red-check.rb's logic (no I/O): the corpus's `expect:`, `never:`
# and `green:` lines, the corpus's own problems, and the verdict on one
# example's run. Reds: the archive's ruby-wrapper plan, "As built: RB7".
RSpec.describe RedCheck::Logic, :pure do
  # How a child exited, as the logic reads it: `success?` alone.
  status = Struct.new(:success) do
    def success? = success
  end
  define_method(:status) { |success| status.new(success) }

  def one(name = "c nmax_fast", expects: ["the line"], nevers: [], green: false)
    RedCheck::Case.new(name: name, file: "a_spec.rb", expects: expects, nevers: nevers, green: green)
  end

  def example(name, status, message = nil)
    { "full_description" => name, "status" => status, "exception" => message && { "message" => message } }
  end

  def ran(examples, output: "", success: false, hung: false)
    RedCheck::Ran.new(status: status(success), output: output, examples: examples, hung: hung)
  end

  describe ".corpus" do
    it "reads each named example's expect and never lines and its green mark, per file" do
      files = { "a_spec.rb" => "# expect: c nmax_fast | one\n# never: c nmax_fast | two\nx = 1\n" \
                               "# expect: c nmax_fast | three\n# green: g nmax_fast\n",
                "b_spec.rb" => "# expect: d nmax_real |   indented | with a bar\n" }
      cases, malformed = described_class.corpus(files)
      expect(malformed).to eq([])
      expect(cases.map(&:to_h)).to eq(
        [{ name: "c nmax_fast", file: "a_spec.rb", expects: %w[one three], nevers: ["two"], green: false },
         { name: "g nmax_fast", file: "a_spec.rb", expects: [], nevers: [], green: true },
         { name: "d nmax_real", file: "b_spec.rb", expects: ["  indented | with a bar"], nevers: [], green: false }]
      )
    end

    it "names each malformed line: an expect or never with no text, a green with one" do
      files = { "a_spec.rb" => "# expect: c nmax_fast\n# never: c nmax_fast | \n# green: g nmax_fast | x\n" }
      cases, malformed = described_class.corpus(files)
      expect(cases).to eq([])
      expect(malformed).to eq(
        ["a_spec.rb:1: an expect: line needs \" | <text>\": # expect: c nmax_fast",
         "a_spec.rb:2: a never: line needs \" | <text>\": # never: c nmax_fast | ",
         "a_spec.rb:3: a green: line takes no text: # green: g nmax_fast | x"]
      )
    end

    it "refuses an example named in two files" do
      files = { "a_spec.rb" => "# expect: c nmax_fast | one\n", "b_spec.rb" => "# expect: c nmax_fast | two\n" }
      expect { described_class.corpus(files) }
        .to raise_error(RuntimeError, "red-check: c nmax_fast is named in a_spec.rb and b_spec.rb")
    end
  end

  describe ".declared" do
    it "reads the name of each claim and source claim, in every file given" do
      files = { "a_spec.rb" => "X = Nmax.claim(GEO, :one, statement: \"s\")\n  Nmax.claim(Toy::GEO, :two,\n" \
                               "Nmax.stand_in(GEO, :not_a_claim) { 1 }\n",
                "helper.rb" => "  Nmax.source(:three, about: \"a\")\nNmax.assumption(:not_either, about: \"a\")\n" }
      expect(described_class.declared(files)).to eq(%w[one two three])
    end
  end

  describe ".problems" do
    it "has none for a corpus of reds with expect lines and a bare green" do
      found = described_class.problems([one, one("g nmax_fast", expects: [], green: true)], [], "red", %w[c g])
      expect(found).to eq([])
    end

    it "names no red, no green, a green with lines, a red without an expect line, and each malformed line" do
      green = one("g nmax_fast", expects: ["x"], green: true)
      found = described_class.problems([green], ["a_spec.rb:1: bad"], "red", %w[g])
      expect(found).to eq(["a_spec.rb:1: bad", "red names no red example",
                           "g nmax_fast: green, with expect or never lines"])
      found = described_class.problems([one(expects: [], nevers: ["y"])], [], "red", %w[c])
      expect(found).to eq(["red names no green example", "c nmax_fast: never lines and no expect line"])
    end

    it "names each declared claim no line checks, and each claim a line names that isn't declared" do
      found = described_class.problems([one, one("g nmax_fast", expects: [], green: true), one("typo nmax_real")], [],
                                       "red", %w[c g control_only other])
      expect(found).to eq(["red declares claims no expect: or green: line checks: control_only, other",
                           "red's lines name claims it doesn't declare: typo"])
    end

    it "names each case in a file rspec wouldn't load as a spec (not *_spec.rb)" do
      cases = [one, RedCheck::Case.new(name: "g nmax_fast", file: "helper.rb", expects: [], nevers: [], green: true)]
      expect(described_class.problems(cases, [], "red", %w[c g]))
        .to eq(["g nmax_fast: named in helper.rb, which isn't a spec file (*_spec.rb)"])
    end
  end

  describe ".judge" do
    it "passes a red example that ran alone, failed, and whose report holds each expect line and no never line" do
      run = ran([example("c nmax_fast", "failed", "the line\nmore"), example("other", "pending")])
      expect(described_class.judge(one(nevers: ["absent"]), run, "exited 1")).to eq([])
    end

    it "passes a green example that ran alone and passed, rspec exiting 0" do
      run = ran([example("g nmax_fast", "passed")], success: true)
      expect(described_class.judge(one("g nmax_fast", expects: [], green: true), run, "exited 0")).to eq([])
    end

    it "searches the failure's message and the output's lines that start with \"nmax: \", nothing else" do
      output = "nmax: c: a note\n  the line, quoted from the source\nnmax: c: runs\n"
      run = ran([example("c nmax_fast", "failed", "the message")], output: output)
      found = described_class.judge(one(expects: ["the message", "nmax: c: a note", "nmax: c: runs", "the line"]),
                                    run, "exited 1")
      expect(found).to eq(["c nmax_fast: lacks \"the line\""])
    end

    it "names each expect line the report lacks and each never line it holds" do
      run = ran([example("c nmax_fast", "failed", "one\ntwo")])
      found = described_class.judge(one(expects: %w[one three], nevers: %w[two four]), run, "exited 1")
      expect(found).to eq(["c nmax_fast: lacks \"three\"", "c nmax_fast: says \"two\""])
    end

    it "fails an example that didn't run alone: none ran, another ran with it, or another in its place" do
      { [] => "0 examples ran (), wanted it alone",
        [example("c nmax_fast", "failed"), example("cc nmax_fast", "failed")] =>
          "2 examples ran (c nmax_fast, cc nmax_fast), wanted it alone",
        [example("cc nmax_fast", "failed")] => "1 examples ran (cc nmax_fast), wanted it alone" }
        .each do |examples, text|
        expect(described_class.judge(one, ran(examples), "exited 1")).to eq(["c nmax_fast: #{text}"])
      end
    end

    it "fails a red example that passed, a green one that failed, and an exit that disagrees" do
      expect(described_class.judge(one, ran([example("c nmax_fast", "passed")], success: true), "exited 0"))
        .to eq(["c nmax_fast: passed, wanted failed"])
      green = one("g nmax_fast", expects: [], green: true)
      expect(described_class.judge(green, ran([example("g nmax_fast", "failed")]), "exited 1"))
        .to eq(["g nmax_fast: failed, wanted passed"])
      expect(described_class.judge(green, ran([example("g nmax_fast", "passed")]), "exited 1"))
        .to eq(["g nmax_fast: rspec exited 1"])
      expect(described_class.judge(one, ran([example("c nmax_fast", "failed", "the line")], success: true), "exited 0"))
        .to eq(["c nmax_fast: rspec exited 0"])
    end

    it "fails a run with no JSON report, and one killed as hung" do
      expect(described_class.judge(one, ran(nil), "exited on SIGSEGV"))
        .to eq(["c nmax_fast: no JSON report (rspec exited on SIGSEGV)"])
      expect(described_class.judge(one, ran(nil, hung: true), "exited on SIGKILL"))
        .to eq(["c nmax_fast: still running after 60 s, killed"])
    end
  end
end
