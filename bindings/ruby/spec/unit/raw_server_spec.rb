# frozen_string_literal: true

require "open3"
require "socket"
require "timeout"
require "uri"

require_relative "../support/raw_server"

# RawServer (spec/support/raw_server.rb): a server that hangs is killed and
# fails the example that waits for it, instead of blocking the suite. The
# hung servers are shells that never print the line awaited, or never end, so
# each limit runs out whatever the clock.
RSpec.describe RawServer do
  # Yields the pipes and waiter of a shell running `script`, killed at the end if the block left it running.
  def shell(script)
    stdin, stdout, waiter = Open3.popen2("/bin/sh", "-c", script)
    yield stdin, stdout, waiter
  ensure
    Process.kill("KILL", waiter.pid) if waiter.alive?
    waiter.join
    [stdin, stdout].each(&:close)
  end

  listening = "echo 'listening http://127.0.0.1:1/x'; exec sleep 300"

  it "gives the lines awaited, answers a held request once released, and tallies the hits (the control)" do
    server = RawServer.start("/up" => { status: 200, type: "text/plain", body: "the words", hold: true })
    uri = URI(server.url("/up"))
    TCPSocket.open(uri.host, uri.port) do |socket|
      socket.write("GET #{uri.path} HTTP/1.1\r\n\r\n")
      server.wait_for("held /up")
      server.release!
      reply = Timeout.timeout(BoundedCapture::LIMIT) { socket.read }
      expect(reply).to end_with("\r\n\r\nthe words")
    end
    expect(server.stop).to eq("/up" => 1)
  ensure
    server&.stop
  end

  it "kills a server that never gives its address, and raises" do
    shell("exec sleep 300") do |stdin, stdout, waiter|
      expect { RawServer.new(stdin, stdout, waiter, limit: 1) }
        .to raise_error(BoundedCapture::Overrun, "raw server gave no address within 1 s and was killed")
      expect(waiter.alive?).to be(false)
    end
  end

  it "kills a server that never gives the line awaited, and raises" do
    shell(listening) do |stdin, stdout, waiter|
      server = RawServer.new(stdin, stdout, waiter)
      expect { server.wait_for("hit /a", limit: 1) }
        .to raise_error(BoundedCapture::Overrun, "raw server gave no \"hit /a\" within 1 s and was killed")
      expect(waiter.alive?).to be(false)
    end
  end

  it "kills a server that doesn't end once its stdin closes, and raises" do
    shell(listening) do |stdin, stdout, waiter|
      server = RawServer.new(stdin, stdout, waiter)
      expect { server.stop(limit: 1) }
        .to raise_error(BoundedCapture::Overrun, "raw server gave no end within 1 s and was killed")
      expect(waiter.alive?).to be(false)
    end
  end
end
