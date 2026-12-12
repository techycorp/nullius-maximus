# frozen_string_literal: true

require "open3"
require "tmpdir"

require_relative "../support/bounded_capture"

# BoundedCapture.capture3 (spec/support/bounded_capture.rb), which the specs'
# child runs go through: a child past the limit fails the example, its
# whole process group ended, instead of blocking the suite.
RSpec.describe "BoundedCapture.capture3" do
  define_method(:now) { Process.clock_gettime(Process::CLOCK_MONOTONIC) }

  # `pid`'s ps state (`R`, `S`, `Z`...), or nil when there's no such process.
  define_method(:ps_state) do |pid|
    out, status = Open3.capture2("ps", "-o", "stat=", "-p", pid.to_s)
    status.success? ? out.strip : nil
  end

  # Whether `pid` has ended: no such process, or a zombie (killed, not yet
  # reaped; kill(0) still finds one).
  define_method(:ended?) do |pid|
    state = ps_state(pid)
    state.nil? || state.start_with?("Z")
  end

  # Whether `pid` ends, awaited on its state: SIGKILL's delivery and the
  # orphan's reaping are asynchronous. The bound only catches a hang.
  define_method(:ends?) do |pid|
    deadline = now + 60
    sleep 0.02 until ended?(pid) || now > deadline
    ended?(pid)
  end

  describe "a process's end, as the specs below read it" do
    it "counts a zombie as ended, which kill(0) doesn't" do
      pid = Process.spawn("/bin/sh", "-c", "exit 0")
      # The child exits unreaped: await ps showing Z (the bound only catches a hang).
      deadline = now + 60
      sleep 0.02 until ps_state(pid).to_s.start_with?("Z") || now > deadline
      expect(ps_state(pid)).to start_with("Z")
      expect(ended?(pid)).to be(true)
    ensure
      Process.wait(pid)
    end

    it "counts a running process as not ended (the control)" do
      pid = Process.spawn("sleep", "30")
      expect(ended?(pid)).to be(false)
    ensure
      Process.kill("KILL", pid)
      Process.wait(pid)
    end
  end

  it "returns the child's output and status (the control)" do
    out, err, status = BoundedCapture.capture3("/bin/sh", "-c", "echo out; echo err >&2; exit 3", limit: 10)
    expect([out, err, status.exitstatus]).to eq(["out\n", "err\n", 3])
  end

  it "ends the child's whole group and raises once the limit passes" do
    Dir.mktmpdir("nmax-bounded-") do |dir|
      pid_file = File.join(dir, "grandchild.pid")
      started = now
      expect do
        # The limit runs out once the grandchild's PID is written (at most 60 s), whatever the clock.
        written = lambda do |_waiter, _limit|
          deadline = now + 60
          sleep 0.02 until File.size?(pid_file) || now > deadline
          nil
        end
        # The grandchild outlives `ends?`'s bound, so only the group's kill ends it in time.
        child = "sleep 2; (sleep 300) & echo $! > '#{pid_file}'; wait"
        BoundedCapture.capture3("/bin/sh", "-c", child, limit: 1, wait: written)
      end.to raise_error(BoundedCapture::Overrun, "/bin/sh ran past 1 s and was killed")
      expect(now - started).to be < 20
      expect(File.size?(pid_file)).to be_truthy, "the child never wrote its grandchild's PID"
      pid = Integer(File.read(pid_file))
      ended = ends?(pid)
      Process.kill("KILL", pid) unless ended
      expect(ended).to be(true)
    end
  end

  it "ends the group and raises when a process the child left holds its output" do
    Dir.mktmpdir("nmax-bounded-") do |dir|
      pid_file = File.join(dir, "grandchild.pid")
      started = now
      expect do
        # The grandchild outlives `ends?`'s bound, so only the group's kill ends it in time.
        BoundedCapture.capture3("/bin/sh", "-c", "(sleep 300) & echo $! > '#{pid_file}'; exit 0", limit: 10)
      end.to raise_error(BoundedCapture::Overrun, "/bin/sh left a process holding its output 10 s after it ended")
      expect(now - started).to be < 30
      pid = Integer(File.read(pid_file))
      ended = ends?(pid)
      Process.kill("KILL", pid) unless ended
      expect(ended).to be(true)
    end
  end
end
