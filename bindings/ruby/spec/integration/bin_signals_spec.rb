# frozen_string_literal: true

require "fileutils"

require_relative "../support/child_rspec"

# SIGINT and SIGTERM to nmax-ratchet and nmax-real-guard while their rspec
# runs (TS's bin-signals.test.ts): the bin ends its rspec, waits for it,
# removes its temp directory, says "stopped by SIG…" and exits 128 + the
# signal's number. The fixture blocks while rspec lists (the ratchet: a
# spec file sleeps while it loads) or runs (the guard: an example sleeps),
# after writing rspec's pid to a marker; the signal goes once the marker and
# the bin's `nmax-*` temp directory exist, under the test's own TMPDIR.
# Nothing is timed: each wait is for a condition, with a deadline that only
# catches a hang. Reds: the archive's ruby-wrapper plan, "As built: RB6".
RSpec.describe "the bins on SIGINT and SIGTERM" do
  # A deadline for each wait, in seconds: it only catches a hang.
  def wait_for(what, seconds = 60)
    deadline = Process.clock_gettime(Process::CLOCK_MONOTONIC) + seconds
    until (found = yield)
      raise "no #{what} after #{seconds} s" if Process.clock_gettime(Process::CLOCK_MONOTONIC) > deadline

      sleep 0.05
    end
    found
  end

  def alive?(pid)
    Process.kill(0, pid)
    true
  rescue Errno::ESRCH
    false
  end

  def files(bin)
    block = "File.write(File.join(Dir.pwd, \"rspec.pid\"), Process.pid.to_s)\nsleep\n"
    claim = <<~RUBY
      GEO = Nmax.subject(about: "toy:geo", real: -> { 1 }, unreachable: -> { 0 })
      ZERO = Nmax.stand_in(GEO, :zero) { 0 }
      Nmax.claim(GEO, :one, statement: "it is one", scope: "a toy", version: :any, control: :none, faithful: [],
                            fails_if: [ZERO]) { |v, t| t.asserting { expect(v).to eq(1) } }
    RUBY
    spec = bin == "nmax-ratchet" ? block : "#{claim}RSpec.describe(\"blocks\") { it(\"x\") {\n#{block}} }\n"
    { "Gemfile" => "", ".rspec" => "--require spec_helper\n", "spec/spec_helper.rb" => "require \"nmax/rspec\"\n",
      "spec/a_spec.rb" => spec }
  end

  %w[nmax-ratchet nmax-real-guard].product(%w[INT TERM]).each do |bin, signal|
    it "#{bin} on SIG#{signal}: ends its rspec, removes its temp directory, exits #{128 + Signal.list[signal]}" do
      ChildRSpec.project(files(bin)) do |dir|
        tmp = File.join(dir, "tmp")
        FileUtils.mkdir_p(tmp)
        log = File.join(dir, "bin.log")
        vars = ChildRSpec.bin_vars(dir, "TMPDIR" => tmp)
        pid = Process.spawn(vars, RbConfig.ruby, File.join(ChildRSpec::EXE, bin), chdir: dir, out: log, err: log)
        rspec = nil
        begin
          marker = File.join(dir, "rspec.pid")
          rspec = wait_for("rspec pid") { File.size?(marker) && File.read(marker).to_i }
          wait_for("nmax-* temp directory") { !Dir.glob(File.join(tmp, "nmax-*")).empty? }
          Process.kill(signal, pid)
          status = wait_for("#{bin} to end") { Process.wait2(pid, Process::WNOHANG)&.last }
          pid = nil
          expect([status.exitstatus, File.read(log)])
            .to match([128 + Signal.list[signal], a_string_ending_with("#{bin}: stopped by SIG#{signal}\n")])
          expect(alive?(rspec)).to be(false)
          expect(Dir.children(tmp)).to eq([])
        ensure
          [pid, rspec].compact.each { |p| Process.kill("KILL", p) if alive?(p) }
          Process.wait(pid) if pid
        end
      end
    end
  end

  # A signal after the last rspec ended, while the bin judges: the bin's own
  # `verdict` is replaced, in a child Ruby running the bin's `main`, by one
  # that signals its own process, waits until the bin's trap has run, then
  # gives a verdict or a refusal. The stop wins over either.
  %w[nmax-ratchet nmax-real-guard].product(%w[verdict refusal]).each do |bin, outcome|
    it "#{bin} on SIGTERM after its last rspec, before its #{outcome} prints: stopped, exits 143" do
      mod = bin == "nmax-ratchet" ? "Ratchet" : "Guard"
      script = <<~RUBY
        require "nmax/#{mod.downcase}"
        Nmax::#{mod}.define_singleton_method(:verdict) do |_argv, _cwd|
          Process.kill("TERM", Process.pid)
          deadline = Process.clock_gettime(Process::CLOCK_MONOTONIC) + 60
          until Nmax::RSpecCLI.instance_variable_get(:@stopped)
            raise "no trap after 60 s" if Process.clock_gettime(Process::CLOCK_MONOTONIC) > deadline

            sleep 0.01
          end
          raise Nmax::BinError, "REFUSED" if #{outcome == 'refusal'}

          #{bin == 'nmax-ratchet' ? '"VERDICT"' : '1'}
        end
        exit Nmax::#{mod}.main([], Dir.pwd)
      RUBY
      ChildRSpec.project({}) do |dir|
        run = ChildRSpec.ruby(dir, "-e", script)
        expect([run.status.exitstatus, run.out, run.err]).to eq([143, "", "#{bin}: stopped by SIGTERM\n"])
      end
    end
  end
end
