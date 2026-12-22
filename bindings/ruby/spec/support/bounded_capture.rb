# frozen_string_literal: true

require "open3"

# Open3.capture3 and capture2e for the specs' child processes, with a limit:
# the child runs in a process group of its own, and past the limit the whole
# group is killed and Overrun raised, so a hung child fails the example
# instead of blocking the suite. A process the child leaves holding its output
# still 10 s after it ended fails it the same way.
module BoundedCapture
  class Overrun < StandardError; end

  # Seconds a child may run: a hang catch, never a check on how fast it is.
  LIMIT = 120
  # The same for a child that compiles an extension, or builds or installs a gem.
  BUILD_LIMIT = 600
  # Whether the child ended within `limit` s.
  WAIT = ->(waiter, limit) { waiter.join(limit) }

  module_function

  # Open3.capture3(*cmd, **opts) within `limit` s: [stdout, stderr, status].
  # `wait` gives whether the child ended within the limit (tests pass one
  # that runs out on a state they await, not on the clock).
  def capture3(*cmd, limit: LIMIT, wait: WAIT, **opts)
    Open3.popen3(*cmd, pgroup: true, **opts) do |stdin, out, err, waiter|
      stdin.close
      collect(cmd, [out, err], waiter, limit, wait)
    end
  end

  # Open3.capture2e(*cmd, **opts) within `limit` s: [stdout and stderr as one
  # stream, status]. `wait` is capture3's.
  def capture2e(*cmd, limit: LIMIT, wait: WAIT, **opts)
    Open3.popen2e(*cmd, pgroup: true, **opts) do |stdin, out, waiter|
      stdin.close
      collect(cmd, [out], waiter, limit, wait)
    end
  end

  # What each of `outputs` gave, then the status, of the child `waiter` waits for.
  def collect(cmd, outputs, waiter, limit, wait)
    name = cmd.find { |arg| arg.is_a?(String) }
    readers = outputs.map { |io| Thread.new { io.read } }
    unless wait.call(waiter, limit)
      kill_group(waiter.pid)
      waiter.join
      raise Overrun, "#{name} ran past #{limit} s and was killed"
    end
    unless readers.all? { |reader| reader.join(10) }
      kill_group(waiter.pid)
      raise Overrun, "#{name} left a process holding its output 10 s after it ended"
    end

    [*readers.map(&:value), waiter.value]
  end

  def kill_group(pid)
    Process.kill("KILL", -pid)
  rescue Errno::ESRCH, Errno::EPERM
    nil
  end
end
