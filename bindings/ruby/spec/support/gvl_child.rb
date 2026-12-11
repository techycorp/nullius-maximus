# frozen_string_literal: true

require "json"
require "rbconfig"
require "tmpdir"

# The GVL cases (writer's call 9; outpunch's bounded pattern, lessons 22 and
# 24): each runs in a spawned child Ruby (never forked) that loads the test
# bundle and calls NmaxTest::Native.source_real_local against a spawned
# RawServer, then prints "result <json>". The parent reads that within a
# deadline and kills the child after it, so a call that holds the GVL or
# never returns fails the parent's assertion instead of hanging the suite.
module GvlChild
  SCRIPT = __FILE__

  module_function

  # The child's result for `name`, or { "no result" => what it printed } when
  # none came within `deadline` seconds.
  def run(name, deadline: 20)
    io = IO.popen([RbConfig.ruby, SCRIPT, name], err: %i[child out])
    out = read_within(io, deadline)
    line = out.lines.find { |l| l.start_with?("result ") }
    line ? JSON.parse(line.delete_prefix("result ")) : { "no result" => "within #{deadline} s: #{out}" }
  ensure
    stop(io) if io
  end

  # All of `io` up to EOF, or what arrived when `seconds` ran out.
  def read_within(io, seconds)
    deadline = Process.clock_gettime(Process::CLOCK_MONOTONIC) + seconds
    data = +""
    loop do
      left = deadline - Process.clock_gettime(Process::CLOCK_MONOTONIC)
      return data unless left.positive? && io.wait_readable(left)

      chunk = io.read_nonblock(4096, exception: false)
      return data if chunk.nil?

      data << chunk unless chunk == :wait_readable
    end
  end

  def stop(io)
    Process.kill(:KILL, io.pid)
  rescue Errno::ESRCH
    nil
  ensure
    io.close
  end

  # The child's side.
  module Cases
    HELD = { status: 200, type: "text/plain", body: "the words, a", hold: true }.freeze
    PLAIN = { status: 200, type: "text/plain", body: "the words, b" }.freeze

    module_function

    def claim(urls)
      { id: "gvl", about: "toy:docs",
        header: { stated: { kind: :statement, statement: "the words are there" }, scope: "a local server",
                  version: { kind: :any }, depends_on: [] },
        sources: urls.map { |u| { url: u, quote: "the words" } } }
    end

    # source_real_local on `paths` of `server`, from a directory in no git repository.
    def call(server, paths)
      Dir.mktmpdir("nmax-gvl-") do |dir|
        NmaxTest::Native.source_real_local(claim(paths.map { |p| server.url(p) }), dir, server.url(""))
      end
    end

    # Another thread ticks three times while the call waits for its answer.
    def released
      server = RawServer.start("/a" => HELD)
      caller = Thread.new { call(server, ["/a"]) }
      server.wait_for("held /a")
      ticks = Queue.new
      ticker = Thread.new do
        loop do
          ticks << :tick
          sleep 0.01
        end
      end
      3.times { ticks.pop }
      server.release!
      judged = caller.value
      ticker.kill
      { ticked: 3, green: judged[:green], hits: server.stop }
    end

    # Thread#raise (or #wakeup) on the calling thread while its first fetch
    # waits; then the answer is released.
    def interrupted(how)
      server = RawServer.start("/a" => HELD, "/b" => PLAIN)
      caller = Thread.new do
        Thread.current.report_on_exception = false
        call(server, ["/a", "/b"])
      end
      server.wait_for("held /a")
      how == :raise ? caller.raise(RuntimeError, "stop") : caller.wakeup
      server.release!
      outcome(server) { caller.value }
    end

    # The call inside Thread.handle_interrupt(RuntimeError => :never), an
    # exception pending on this (the main) thread.
    def deferred
      server = RawServer.start("/b" => PLAIN)
      judged = nil
      raised = begin
        Thread.handle_interrupt(RuntimeError => :never) do
          Thread.current.raise(RuntimeError, "deferred")
          judged = call(server, ["/b"])
        end
        nil
      rescue RuntimeError => e
        e.message
      end
      { green: judged&.fetch(:green), raised: raised, judged: !judged.nil?, hits: server.stop }
    end

    # The call on the main thread, where git's exit (SIGCHLD) interrupts it.
    def main_thread
      server = RawServer.start("/b" => PLAIN)
      outcome(server) { call(server, ["/b"]) }
    end

    def outcome(server)
      judged = nil
      raised = begin
        judged = yield
        nil
      rescue RuntimeError => e
        e.message
      end
      { green: judged&.fetch(:green), raised: raised, judged: !judged.nil?, hits: server.stop }
    end

    def run(name)
      result = case name
               when "released" then released
               when "raise" then interrupted(:raise)
               when "wakeup" then interrupted(:wakeup)
               when "deferred" then deferred
               when "main_thread" then main_thread
               else raise "no GVL case #{name}"
               end
      $stdout.write("result #{JSON.generate(result)}\n")
      $stdout.flush
    end
  end
end

if $PROGRAM_NAME == __FILE__
  require_relative "raw_server"
  require_relative "test_bundle"
  TestBundle.load!
  GvlChild::Cases.run(ARGV.fetch(0))
end
