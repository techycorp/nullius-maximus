# frozen_string_literal: true

require "tmpdir"

require_relative "../../scripts/consumer_smoke/setup"

# ConsumerSmoke.run (bindings/ruby/scripts/consumer_smoke/setup.rb), every child of the
# consumer smoke: a child that outlives the limit, or an interrupt of the
# smoke, ends the child's whole process group (SIGTERM, then SIGKILL after
# the grace period) before run returns, so nothing it started outlives the
# smoke. The children are bash leaving a grandchild
# (a subshell, not exec'd) that would sleep 30 s.
RSpec.describe "ConsumerSmoke.run" do
  around do |example|
    Dir.mktmpdir("nmax-smoke-run-") do |dir|
      @dir = dir
      example.run
    end
  end

  define_method(:pid_file) { File.join(@dir, "grandchild.pid") }

  # `delay` s before the PID is written: a slow start, as under load.
  define_method(:grandchild) do |ignore_term: false, delay: 0|
    trap = ignore_term ? "trap '' TERM; " : ""
    ["/bin/bash", "-c", "sleep #{delay}; #{trap}(sleep 30) & echo $! > '#{pid_file}'; wait"]
  end

  define_method(:alive?) do
    pid = File.read(pid_file).strip
    raise "no PID in #{pid_file}" if pid.empty?

    Process.kill(0, Integer(pid))
    true
  rescue Errno::ESRCH
    false
  end

  define_method(:now) { Process.clock_gettime(Process::CLOCK_MONOTONIC) }

  # A wait that runs out once the grandchild's PID is written (at most 60 s),
  # whatever the clock: the limit's expiry, at a state the test awaits.
  define_method(:expiring_once_written) do
    lambda do |_waiter, _limit|
      deadline = now + 60
      sleep 0.02 until File.size?(pid_file) || now > deadline
      nil
    end
  end

  [false, true].each do |ignore_term|
    it "ends the whole group of a child that outlives the limit (TERM ignored: #{ignore_term})" do
      stub_const("ConsumerSmoke::LIMIT", 1)
      stub_const("ConsumerSmoke::GRACE", 1)
      started = now
      run = ConsumerSmoke.run({ "PATH" => "/usr/bin:/bin" }, *grandchild(ignore_term: ignore_term, delay: 2),
                              chdir: @dir, wait: expiring_once_written)
      expect(now - started).to be < 20
      expect(File.size?(pid_file)).to be_truthy, "the child never wrote its grandchild's PID"
      expect(alive?).to be(false)
      expect(run.out).to end_with("(stopped after 1 s)")
    end
  end

  it "ends the child's whole group when the smoke is interrupted, then raises the interrupt" do
    main = Thread.current
    # Interrupts once the child has started; with no PID after 60 s it gives
    # up, and the run (bounded by ConsumerSmoke::LIMIT) returns uninterrupted.
    poller = Thread.new do
      deadline = now + 60
      sleep 0.02 until File.size?(pid_file) || now > deadline
      main.raise(Interrupt) if File.size?(pid_file)
    end
    started = now
    expect do
      ConsumerSmoke.run({ "PATH" => "/usr/bin:/bin" }, *grandchild, chdir: @dir)
    end.to raise_error(Interrupt)
    expect(now - started).to be < 20
    expect(alive?).to be(false)
  ensure
    poller&.kill
  end
end
