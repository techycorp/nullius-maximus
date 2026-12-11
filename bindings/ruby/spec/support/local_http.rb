# frozen_string_literal: true

require "socket"

# A local HTTP server for tests that need a real connection: it answers every
# request with 200 and `body`, Connection: close, until the block returns.
module LocalHTTP
  module_function

  # Yields the server's base URL (http://127.0.0.1:<port>/); stops it after.
  def serve(body = "from the local server")
    server = TCPServer.new("127.0.0.1", 0)
    thread = Thread.new { answer(server, body) }
    yield "http://127.0.0.1:#{server.addr[1]}/"
  ensure
    server&.close
    thread&.kill
    thread&.join
  end

  def answer(server, body)
    loop do
      client = server.accept
      while (line = client.gets) && line != "\r\n"; end
      client.write("HTTP/1.1 200 OK\r\nContent-Length: #{body.bytesize}\r\nConnection: close\r\n\r\n#{body}")
      client.close
    end
  rescue IOError, SystemCallError
    nil
  end
end
