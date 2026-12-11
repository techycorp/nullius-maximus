# frozen_string_literal: true

require "rbconfig"
require "tmpdir"
require_relative "listed"

module Nmax
  # The bins' I/O (nmax-ratchet, nmax-real-guard): the project's root, the
  # consumer's own rspec run as a child process, temp files, and SIGINT and
  # SIGTERM. The logic is in Listed.
  module RSpecCLI
    # A bin stopped by SIGINT or SIGTERM, once its rspec ended.
    class Stopped < StandardError
      attr_reader :signal

      def initialize(signal)
        @signal = signal
        super("stopped by SIG#{signal}")
      end

      def code
        128 + Signal.list.fetch(signal)
      end
    end

    # nmax's lib, put first on the child's load path, so the child's
    # `--require nmax/listing` loads the nmax this bin is.
    LIB = File.expand_path("..", __dir__)

    @child = nil
    @stopped = nil

    module_function

    # On SIGINT or SIGTERM: remembers it and ends the rspec running, with
    # SIGTERM, which Ruby raises as an exception so its `ensure` blocks run
    # (rspec ignores a first SIGINT until its example ends). The bin then
    # waits for it, removes its temp files and exits 128 + the signal's
    # number, as a shell reports a process the signal ended.
    def on_signals
      %w[INT TERM].each do |name|
        Signal.trap(name) do
          @stopped ||= name
          end_child
        end
      end
    end

    def end_child
      Process.kill("TERM", @child) if @child
    rescue Errno::ESRCH
      nil
    end

    def stopped!
      raise Stopped, @stopped if @stopped
    end

    # Runs a bin's body, which gives its verdict line, prints the outcome as
    # "<bin>: …" and gives the exit code: 0, a refusal's own code (1 unless
    # it carries one), or 128 + the signal's number when a signal came at
    # any point before the print, in place of either.
    def finish(bin, out, err)
      stream, text, code = begin
        [out, yield, 0]
      rescue BinError => e
        [err, e.message, e.respond_to?(:code) ? e.code : 1]
      end
      stopped!
      stream.puts("#{bin}: #{text}")
      code
    rescue Stopped => e
      err.puts("#{bin}: #{e.message}")
      e.code
    end

    # The nearest directory from `cwd` up holding a Gemfile: the project's
    # root, where rspec runs and the count file sits by default.
    def project_root(cwd)
      dir = File.expand_path(cwd)
      loop do
        return dir if File.file?(File.join(dir, "Gemfile"))
        raise BinError, "no Gemfile in #{File.expand_path(cwd)} or above" if File.dirname(dir) == dir

        dir = File.dirname(dir)
      end
    end

    def rspec_bin
      Gem.bin_path("rspec-core", "rspec")
    rescue Gem::GemNotFoundException => e
      raise BinError, "can't find rspec-core's rspec: #{e.message}"
    end

    # Runs rspec in `root` with `args` under this Ruby, its environment ours
    # plus `vars`, and gives its exit status once it ends. `io` is passed to
    # `Process.spawn` (its streams). Stops the bin if a signal came.
    def run(root, args, vars, **io)
      stopped!
      @child = Process.spawn(vars, RbConfig.ruby, "-I", LIB, rspec_bin, *args, chdir: root, **io)
      end_child if @stopped
      _, status = Process.wait2(@child)
      @child = nil
      stopped!
      status
    end

    # How a run ended, unless it exited 0: "exited N" or "exited on SIG<name>".
    def ended(status)
      return nil if status.success?

      status.exitstatus ? "exited #{status.exitstatus}" : "exited on SIG#{Signal.signame(status.termsig)}"
    end

    # The exit code a bin gives for a run that ended so: rspec's own, or 1
    # for a signal.
    def code(status)
      status.exitstatus.nil? || status.exitstatus.zero? ? 1 : status.exitstatus
    end

    # Calls the block with a fresh temp directory, removed after, also when
    # a signal stops the bin.
    def with_temp_dir(&)
      Dir.mktmpdir("nmax-", &)
    end

    # The examples `rspec --dry-run` lists in `root` with `args` (`{
    # examples:, errors: }`), through Nmax::Listing; a run that fails, ends
    # on a signal or reports an error outside examples (a spec file that
    # didn't load) is refused, with the last lines of its output.
    def list(root, args, vars)
      with_temp_dir do |dir|
        listing = File.join(dir, "listing.json")
        output = File.join(dir, "output.txt")
        status = run(root, ["--dry-run", *args, "--require", "nmax/listing", "--format", "progress",
                            "--format", "Nmax::Listing", "--out", listing], vars,
                     in: File::NULL, out: output, err: %i[child out])
        problem = ended(status)
        raise BinError, "rspec --dry-run #{problem}; its last lines:\n#{tail(output)}" if problem
        raise BinError, "rspec --dry-run wrote no listing to #{listing} (does nmax/listing load?)" unless
          File.file?(listing)

        read = Listed.listing(File.read(listing))
        if read[:errors].positive?
          raise BinError, "rspec --dry-run reported #{read[:errors]} error#{'s' unless read[:errors] == 1} outside " \
                          "examples (a spec file that didn't load?); its last lines:\n#{tail(output)}"
        end
        read
      end
    end

    # The last `count` lines of the file at `path`.
    def tail(path, count = 20)
      File.file?(path) ? File.read(path).lines.last(count).join.chomp : "(no output)"
    end
  end
end
