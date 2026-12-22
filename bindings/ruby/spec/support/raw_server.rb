# frozen_string_literal: true

require "json"
require "open3"
require "rbconfig"
require "securerandom"
require "socket"

require_relative "bounded_capture"

# A local HTTP server in a spawned process (lessons 22 and 24: never a thread
# of a process whose GVL a call under test may hold, never forked), for the
# source claims' local-network tests. It serves `routes` (paths under its own
# random prefix, since the test bundle's fetcher keeps every URL's result for
# the life of its process) and 404 otherwise, each with Connection: close.
# It prints "hit <path>" when a request arrives, before answering. A route
# with `hold: true` then prints "held <path>" and answers only once `release!`
# writes a byte to its stdin. Closing its stdin (`stop`) ends it. A server that
# hangs is killed past a limit, and BoundedCapture::Overrun raised.
class RawServer
  SCRIPT = __FILE__
  Reply = Struct.new(:status, :type, :body, :location, :hold, keyword_init: true)

  # Starts a server for `routes` ({ "/path" => { status:, type:, body:, location:, hold: } }).
  def self.start(routes)
    stdin, stdout, waiter = Open3.popen2(RbConfig.ruby, SCRIPT, JSON.generate(routes))
    new(stdin, stdout, waiter)
  end

  def initialize(stdin, stdout, waiter, limit: BoundedCapture::LIMIT)
    @stdin = stdin
    @stdout = stdout
    @waiter = waiter
    @lines = []
    first = within(limit, "address") { @stdout.gets }
    raise "raw server: no address (#{first.inspect})" unless first&.start_with?("listening ")

    @base = first.chomp.delete_prefix("listening ")
  end

  # The URL of `path` under this server's prefix.
  def url(path)
    "#{@base}#{path}"
  end

  # Reads the server's lines until `line` arrives; raises if it ends first.
  def wait_for(line, limit: BoundedCapture::LIMIT)
    found = within(limit, line.inspect) { arrives?(line) }
    raise "raw server ended before #{line.inspect}: #{@lines.inspect}" unless found
  end

  # Answers the request held now.
  def release!
    @stdin.write("r")
    @stdin.flush
  end

  # Ends the server (once); gives how many requests each path got.
  def stop(limit: BoundedCapture::LIMIT)
    @stop ||= begin
      @stdin.close
      rest = within(limit, "end") { @stdout.read.tap { @waiter.join } }
      @lines.concat(rest.lines.map(&:chomp))
      @stdout.close
      @lines.grep(/\Ahit /).map { |l| l.delete_prefix("hit ") }.tally
    end
  end

  private

  # Whether `line` arrived, its lines kept up to there, or else to the server's end.
  def arrives?(line)
    while (got = @stdout.gets)
      @lines << got.chomp
      return true if got.chomp == line
    end
    false
  end

  # The block's value, read from the server. Past `limit` s (a hang catch) the
  # server is killed and BoundedCapture::Overrun raised, naming `what` never came.
  def within(limit, what, &)
    reader = Thread.new(&)
    return reader.value if reader.join(limit)

    reader.kill
    kill_server
    @waiter.join
    raise BoundedCapture::Overrun, "raw server gave no #{what} within #{limit} s and was killed"
  end

  def kill_server
    Process.kill("KILL", @waiter.pid) if @waiter.alive?
  rescue Errno::ESRCH
    nil
  end

  # The server process itself.
  module Main
    REASONS = { 200 => "OK", 302 => "Found", 404 => "Not Found" }.freeze

    module_function

    def run(routes)
      $stdout.sync = true
      server = TCPServer.new("127.0.0.1", 0)
      prefix = "/#{SecureRandom.uuid}"
      releases = Queue.new
      Thread.new do
        releases << :release while $stdin.read(1)
        exit!(0)
      end
      puts "listening http://127.0.0.1:#{server.addr[1]}#{prefix}"
      loop { answer(server.accept, routes, prefix, releases) }
    end

    def answer(client, routes, prefix, releases)
      path, reply = route(client, routes, prefix)
      puts "hit #{path}"
      if reply.hold
        puts "held #{path}"
        releases.pop
      end
      client.write(response(reply, prefix))
    rescue IOError, SystemCallError
      nil
    ensure
      client.close
    end

    # The request's path (its prefix taken off) and its route's reply.
    def route(client, routes, prefix)
      target = client.gets.to_s.split[1].to_s
      while (line = client.gets) && line != "\r\n"; end
      ours = target.start_with?(prefix)
      path = ours ? target.delete_prefix(prefix) : target
      [path, (ours && routes[path]) || Reply.new(status: 404)]
    end

    def response(reply, prefix)
      body = reply.body.to_s
      head = ["HTTP/1.1 #{reply.status} #{REASONS.fetch(reply.status, 'Status')}", "Connection: close",
              "Content-Length: #{body.bytesize}"]
      head << "Content-Type: #{reply.type}" if reply.type
      head << "Location: #{prefix}#{reply.location}" if reply.location
      "#{head.join("\r\n")}\r\n\r\n#{body}"
    end
  end
end

if $PROGRAM_NAME == __FILE__
  routes = JSON.parse(ARGV.fetch(0), symbolize_names: true).to_h do |path, reply|
    [path.to_s, RawServer::Reply.new(**reply)]
  end
  RawServer::Main.run(routes)
end
