# frozen_string_literal: true

require "open3"

# Open3.capture3 for the specs' child processes, with a limit: the child runs
# in a process group of its own, and past the limit the whole group is
# killed and Overrun raised, so a hung child fails the example instead of
# blocking the suite. A process the child leaves holding its output still
# 10 s after it ended fails it the same way.
module BoundedCapture
  class Overrun < StandardError; end

  # Seconds a child may run.
  LIMIT = 120
  # Whether the child ended within `limit` s.
  WAIT = ->(waiter, limit) { waiter.join(limit) }

  module_function

  # Open3.capture3(*cmd, **opts) within `limit` s: [stdout, stderr, status].
  # `wait` gives whether the child ended within the limit (tests pass one
  # that runs out on a state they await, not on the clock).
  def capture3(*cmd, limit: LIMIT, wait: WAIT, **opts)
    name = cmd.find { |arg| arg.is_a?(String) }
    Open3.popen3(*cmd, pgroup: true, **opts) do |stdin, out, err, waiter|
      stdin.close
      readers = [out, err].map { |io| Thread.new { io.read } }
      unless wait.call(waiter, limit)
        kill_group(waiter.pid)
        waiter.join
        raise Overrun, "#{name} ran past #{limit} s and was killed"
      end
      unless readers.all? { |reader| reader.join(10) }
        kill_group(waiter.pid)
        raise Overrun, "#{name} left a process holding its output 10 s after it ended"
      end

      [readers[0].value, readers[1].value, waiter.value]
    end
  end

  def kill_group(pid)
    Process.kill("KILL", -pid)
  rescue Errno::ESRCH, Errno::EPERM
    nil
  end
end
