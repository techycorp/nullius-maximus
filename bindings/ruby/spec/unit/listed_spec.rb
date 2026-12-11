# frozen_string_literal: true

require "json"

require_relative "../../lib/nmax/listed"

# The bins' logic (nmax-ratchet and nmax-real-guard; no native code): their
# arguments, the listing Nmax::Listing writes, the names the core counts,
# the real-tier examples, and the guard's verdict on what ran. Reds:
# the archive's ruby-wrapper plan, "As built: RB6".
RSpec.describe Nmax::Listed, :pure do
  def entry(id, name, nmax = nil) = { "id" => id, "name" => name, "nmax" => nmax }

  def listing(examples, errors = 0) = JSON.generate("examples" => examples, "errors_outside_examples" => errors)

  describe ".args" do
    it "takes no arguments as no count file and no rspec arguments" do
      expect(described_class.args([], file: true)).to eq(file: nil, rspec: [])
    end

    it "takes --file before -- and everything after -- for rspec, a --file there included" do
      expect(described_class.args(["--file", "counts", "--", "spec", "--file", "x"], file: true))
        .to eq(file: "counts", rspec: ["spec", "--file", "x"])
    end

    it "refuses --file without a path, twice, or where it isn't taken" do
      expect { described_class.args(["--file"], file: true) }
        .to raise_error(Nmax::BinError, "--file needs a path")
      expect { described_class.args(["--file", "--"], file: true) }
        .to raise_error(Nmax::BinError, "--file needs a path")
      expect { described_class.args(%w[--file a --file b], file: true) }
        .to raise_error(Nmax::BinError, "--file given twice")
      expect { described_class.args(%w[--file a], file: false) }
        .to raise_error(Nmax::BinError, "unexpected argument \"--file\" before --; give rspec's arguments after --")
    end

    it "refuses an argument before -- that isn't --file, naming it" do
      expect { described_class.args(%w[spec], file: true) }
        .to raise_error(Nmax::BinError, "unexpected argument \"spec\" before --; give rspec's arguments after --")
    end
  end

  describe ".listing" do
    it "reads each example's ID, name and nmax tier, and the errors outside examples" do
      text = listing([entry("./a_spec.rb[1:1]", "q nmax_assumption", "assumption"), entry("./a_spec.rb[2:1]", "x")],
                     2)
      expect(described_class.listing(text)).to eq(
        examples: [{ id: "./a_spec.rb[1:1]", name: "q nmax_assumption", nmax: "assumption" },
                   { id: "./a_spec.rb[2:1]", name: "x", nmax: nil }],
        errors: 2
      )
    end

    it "refuses text that isn't the listing's JSON" do
      ["", "not json", "[]", JSON.generate("examples" => []), JSON.generate("examples" => [{}],
                                                                            "errors_outside_examples" => 0),
       JSON.generate("examples" => [{ "id" => 1, "name" => "x", "nmax" => nil }], "errors_outside_examples" => 0),
       JSON.generate("examples" => [], "errors_outside_examples" => "0")].each do |text|
        expect { described_class.listing(text) }
          .to raise_error(Nmax::BinError, /\Acan't read rspec's listing: /), text.inspect
      end
    end
  end

  describe ".ratchet_names" do
    it "gives an assumption's name and any other example's ID, which never ends in \" nmax_assumption\"" do
      examples = [{ id: "./a[1:1]", name: "q nmax_assumption", nmax: "assumption" },
                  { id: "./a[2:1]", name: "x nmax_assumption", nmax: nil },
                  { id: "./a[3:1]", name: "c nmax_fast", nmax: "fast" }]
      expect(described_class.ratchet_names(examples)).to eq(["q nmax_assumption", "./a[2:1]", "./a[3:1]"])
    end

    it "gives nothing for an empty listing, for the core's refusal" do
      expect(described_class.ratchet_names([])).to eq([])
    end

    it "refuses an assumption-tier example not named as nmax names it" do
      examples = [{ id: "./a[1:1]", name: "q", nmax: "assumption" }]
      expect { described_class.ratchet_names(examples) }.to raise_error(
        Nmax::BinError, "./a[1:1] (\"q\") carries nmax: :assumption metadata but its name doesn't end in " \
                        "\" nmax_assumption\"; nmax sets that metadata only on its own examples"
      )
    end
  end

  describe ".real" do
    it "keeps the real-tier examples, claims' and source claims', each ID once" do
      examples = [{ id: "./a[1:2]", name: "c nmax_real", nmax: "real" },
                  { id: "./a[1:1]", name: "c nmax_fast", nmax: "fast" },
                  { id: "./a[2:2]", name: "s nmax_real", nmax: "source_real" },
                  { id: "./a[1:2]", name: "c nmax_real", nmax: "real" },
                  { id: "./a[3:1]", name: "x nmax_real", nmax: nil }]
      expect(described_class.real(examples).map { |e| e[:id] }).to eq(["./a[1:2]", "./a[2:2]"])
    end

    it "refuses a real-tier example not named as nmax names it, either tier" do
      { "real" => "x", "source_real" => "x nmax_fast" }.each do |tier, name|
        examples = [{ id: "./a[1:2]", name: "c nmax_real", nmax: "real" }, { id: "./b[1:1]", name: name, nmax: tier }]
        expect { described_class.real(examples) }.to raise_error(
          Nmax::BinError, "./b[1:1] (#{name.inspect}) carries nmax: :#{tier} metadata but its name doesn't end in " \
                          "\" nmax_real\"; nmax sets that metadata only on its own examples"
        )
      end
    end
  end

  describe ".records" do
    it "reads one JSON object per line, each an ID, a status and its process, keeping the given process's" do
      text = "#{JSON.generate('id' => './a[1:2]', 'status' => 'passed', 'pid' => 7)}\n" \
             "#{JSON.generate('id' => './a[2:2]', 'status' => 'passed', 'pid' => 8)}\n" \
             "#{JSON.generate('id' => './a[2:2]', 'status' => 'pending', 'pid' => 7)}\n"
      expect(described_class.records(text, pid: 7)).to eq([{ id: "./a[1:2]", status: "passed" },
                                                           { id: "./a[2:2]", status: "pending" }])
      expect(described_class.records(text, pid: 9)).to eq([])
      expect(described_class.records("", pid: 7)).to eq([])
    end

    it "counts the lines from processes other than the given one" do
      text = "#{JSON.generate('id' => './a[1:2]', 'status' => 'passed', 'pid' => 7)}\n" \
             "#{JSON.generate('id' => './a[2:2]', 'status' => 'passed', 'pid' => 8)}\n" \
             "#{JSON.generate('id' => './a[2:2]', 'status' => 'passed', 'pid' => 9)}\n"
      expect([described_class.others(text, pid: 7), described_class.others(text, pid: 8),
              described_class.others("", pid: 7)]).to eq([2, 2, 0])
    end

    it "refuses a line that isn't a record" do
      ["x\n", "{}\n", "#{JSON.generate('id' => './a', 'status' => 3, 'pid' => 7)}\n",
       "#{JSON.generate('id' => './a', 'status' => 'passed')}\n"].each do |text|
        expect { described_class.records(text, pid: 7) }
          .to raise_error(Nmax::BinError, /\Acan't read nmax's record of the run: /), text.inspect
      end
    end
  end

  describe ".judge_run" do
    real = [{ id: "./a[1:2]", name: "c nmax_real", nmax: "real" },
            { id: "./b[1:2]", name: "s nmax_real", nmax: "source_real" }]
    define_method(:real) { real }

    def rec(id, status) = { id: id, status: status }

    it "counts the real-tier examples that ran when every listed one passed" do
      expect(described_class.judge_run(real, [rec("./x[1:1]", "passed"), rec("./b[1:2]", "passed"),
                                              rec("./a[1:2]", "passed")])).to eq(2)
    end

    it "refuses when a listed one didn't run or was left pending, naming each" do
      [[rec("./a[1:2]", "passed")], [rec("./a[1:2]", "passed"), rec("./b[1:2]", "pending")]].each do |records|
        expect { described_class.judge_run(real, records) }.to raise_error(
          Nmax::BinError, "1 of 2 listed real-tier examples didn't run (skipped, filtered out, or left out when " \
                          "the run stopped early): s nmax_real"
        )
      end
      expect do
        described_class.judge_run(real, [])
      end.to raise_error(Nmax::BinError, /\A2 of 2 .*: c nmax_real, s nmax_real\z/)
    end

    it "says so when nothing ran in the guard's own rspec but other processes recorded lines" do
      expect { described_class.judge_run(real, [], others: 3) }.to raise_error(
        Nmax::BinError, "none of the 2 listed real-tier examples ran in the rspec nmax-real-guard started, but 3 " \
                        "nmax records came from other processes: does a wrapper start rspec as a child, or a spec " \
                        "run rspec? The guard must start the rspec that runs them: c nmax_real, s nmax_real"
      )
      # control: with a line of its own, what didn't run is named as before
      expect { described_class.judge_run(real, [rec("./a[1:2]", "passed")], others: 3) }.to raise_error(
        Nmax::BinError, /\A1 of 2 listed real-tier examples didn't run \(skipped, .*: s nmax_real\z/
      )
    end

    it "refuses when a listed one failed, though rspec exited 0, naming it" do
      expect { described_class.judge_run(real, [rec("./a[1:2]", "failed"), rec("./b[1:2]", "passed")]) }
        .to raise_error(Nmax::BinError, "the real tier is red: c nmax_real failed")
    end

    it "refuses a run rspec ended red, naming how, and then names what didn't run, not what failed" do
      records = [rec("./a[1:2]", "failed")]
      expect { described_class.judge_run(real, records, red: "exited 1") }.to raise_error(
        Nmax::BinError, "the real tier is red (rspec exited 1)\n1 of 2 listed real-tier examples didn't run " \
                        "(skipped, filtered out, or left out when the run stopped early): s nmax_real"
      )
      all = [rec("./a[1:2]", "failed"), rec("./b[1:2]", "passed")]
      expect { described_class.judge_run(real, all, red: "exited on SIGKILL") }
        .to raise_error(Nmax::BinError, "the real tier is red (rspec exited on SIGKILL)")
    end

    it "reads an example recorded twice by its worst status" do
      [%w[passed failed], %w[failed passed]].each do |statuses|
        records = statuses.map { |s| rec("./a[1:2]", s) } + [rec("./b[1:2]", "passed")]
        expect { described_class.judge_run(real, records) }
          .to raise_error(Nmax::BinError, "the real tier is red: c nmax_real failed")
      end
    end
  end
end
