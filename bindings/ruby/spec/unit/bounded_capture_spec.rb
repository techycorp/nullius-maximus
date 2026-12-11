# frozen_string_literal: true

require "tmpdir"

require_relative "../support/bounded_capture"

# BoundedCapture.capture3 (spec/support/bounded_capture.rb), which the specs'
# child runs go through: a child past the limit fails the example, its
# whole process group ended, instead of blocking the suite.
RSpec.describe "BoundedCapture.capture3" do
  define_method(:now) { Process.clock_gettime(Process::CLOCK_MONOTONIC) }

  define_method(:alive?) do |pid|
    Process.kill(0, pid)
    true
  rescue Errno::ESRCH
    false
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
        child = "sleep 2; (sleep 30) & echo $! > '#{pid_file}'; wait"
        BoundedCapture.capture3("/bin/sh", "-c", child, limit: 1, wait: written)
      end.to raise_error(BoundedCapture::Overrun, "/bin/sh ran past 1 s and was killed")
      expect(now - started).to be < 20
      expect(File.size?(pid_file)).to be_truthy, "the child never wrote its grandchild's PID"
      pid = Integer(File.read(pid_file))
      alive = alive?(pid)
      Process.kill("KILL", pid) if alive
      expect(alive).to be(false)
    end
  end

  it "ends the group and raises when a process the child left holds its output" do
    Dir.mktmpdir("nmax-bounded-") do |dir|
      pid_file = File.join(dir, "grandchild.pid")
      started = now
      expect do
        BoundedCapture.capture3("/bin/sh", "-c", "(sleep 60) & echo $! > '#{pid_file}'; exit 0", limit: 10)
      end.to raise_error(BoundedCapture::Overrun, "/bin/sh left a process holding its output 10 s after it ended")
      expect(now - started).to be < 30
      pid = Integer(File.read(pid_file))
      alive = alive?(pid)
      Process.kill("KILL", pid) if alive
      expect(alive).to be(false)
    end
  end
end
