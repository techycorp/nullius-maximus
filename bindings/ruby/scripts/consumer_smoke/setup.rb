# frozen_string_literal: true

require "fileutils"
require "open3"
require "rbconfig"
require "rubygems/package"

module ConsumerSmoke
  RB = File.expand_path("../..", __dir__)
  ROOT = File.expand_path("../..", RB)
  LIMIT = 300
  GRACE = 10
  # Whether the child ended within `limit` s.
  WAIT = ->(waiter, limit) { waiter.join(limit) }
  Run = Struct.new(:out, :status)

  module_function

  def ok(text)
    puts "consumer-smoke: ok: #{text}"
  end

  def fail!(text, run = nil)
    warn "consumer-smoke: FAILED: #{text}"
    warn run.out.lines.last(40).join if run
    exit 1
  end

  def ruby_bin(name)
    File.join(File.dirname(RbConfig.ruby), name)
  end

  # Runs `cmd` in `chdir` with `vars` alone, stdin closed, output merged, for
  # at most LIMIT s, in a process group of its own: when it runs out, or the
  # smoke is interrupted, the whole group is ended (stop_group) before run
  # returns or re-raises. The rescue covers everything from the block's
  # first line; an interrupt inside Open3 itself, before it yields, isn't
  # covered. `wait` gives whether the child ended within the limit (tests
  # pass one that runs out on a state they await, not on the clock).
  def run(vars, *cmd, chdir:, wait: WAIT)
    Open3.popen2e(vars, *cmd, chdir: chdir, unsetenv_others: true, in: File::NULL, pgroup: true) do |_in, out, waiter|
      reader = nil
      begin
        reader = Thread.new { out.read }
        stopped = !wait.call(waiter, LIMIT)
      rescue SignalException
        stop_group(waiter.pid)
        waiter.join
        reader&.join
        raise
      end
      next Run.new(reader.value, waiter.value) unless stopped

      stop_group(waiter.pid)
      Run.new("#{reader.value}\n(stopped after #{LIMIT} s)", waiter.value)
    end
  end

  # Sends the process group `pgid` SIGTERM (and SIGCONT, so a stopped member
  # sees it), then SIGKILL if any member is left after GRACE s; returns once
  # no process of the group is left.
  def stop_group(pgid)
    signal_group("TERM", pgid)
    signal_group("CONT", pgid)
    deadline = Process.clock_gettime(Process::CLOCK_MONOTONIC) + GRACE
    killed = false
    while signal_group(0, pgid)
      if !killed && Process.clock_gettime(Process::CLOCK_MONOTONIC) >= deadline
        signal_group("KILL", pgid)
        killed = true
      end
      sleep 0.02
    end
  end

  # Signals the group; false once it has no process left. macOS answers
  # EPERM, not ESRCH, while the group holds only a zombie (its leader before
  # Open3's waiter reaps it), so EPERM counts as a member left.
  def signal_group(signal, pgid)
    Process.kill(signal, -pgid)
    true
  rescue Errno::EPERM
    true
  rescue Errno::ESRCH
    false
  end

  # The throwaway consumer: its own HOME (so mise's RubyGems plugin can
  # reshim in an empty data dir), GEM_HOME (GEM_PATH holding it alone),
  # Bundler dirs and TMPDIR, all inside `dir`; no token.
  module Setup
    RSPEC_GEMS = %w[diff-lcs rspec rspec-core rspec-expectations rspec-mocks rspec-support].freeze
    DIRS = %w[home gemhome bundle-user bundle-config bundle-cache tmp app].freeze

    module_function

    # The directory holding mise, which mise's RubyGems plugin calls after an install.
    def mise_dir
      dir = ENV.fetch("PATH").split(File::PATH_SEPARATOR).find { |d| File.executable?(File.join(d, "mise")) }
      ConsumerSmoke.fail!("no mise on PATH") unless dir
      dir
    end

    def vars(dir)
      gemhome = File.join(dir, "gemhome")
      {
        "PATH" => [File.join(gemhome, "bin"), File.dirname(RbConfig.ruby), mise_dir, "/usr/bin", "/bin",
                   "/usr/sbin", "/sbin"].join(":"),
        "HOME" => File.join(dir, "home"), "GEM_HOME" => gemhome, "GEM_PATH" => gemhome,
        "BUNDLE_USER_HOME" => File.join(dir, "bundle-user"), "BUNDLE_APP_CONFIG" => File.join(dir, "bundle-config"),
        "BUNDLE_USER_CACHE" => File.join(dir, "bundle-cache"), "TMPDIR" => File.join(dir, "tmp"),
        "LANG" => "en_US.UTF-8"
      }
    end

    def dirs(dir)
      DIRS.each { |d| FileUtils.mkdir_p(File.join(dir, d)) }
    end

    # Installs the local .gem and rspec's cached gems offline, then `bundle install --local`; gives the version.
    def local(dir, vars, gem, rspec_gems)
      files = RSPEC_GEMS.map do |name|
        found = Dir.glob(File.join(rspec_gems, "#{name}-[0-9]*.gem"))
        ConsumerSmoke.fail!("#{rspec_gems} holds #{found.length} #{name} gems, not 1") unless found.length == 1
        found.first
      end
      installed = ConsumerSmoke.run(vars, ConsumerSmoke.ruby_bin("gem"), "install", "--local", "--no-document",
                                    "--ignore-dependencies", "--install-dir", File.join(dir, "gemhome"), gem, *files,
                                    chdir: dir)
      ConsumerSmoke.fail!("gem install --local", installed) unless installed.status.success?
      version = Gem::Package.new(gem).spec.version.to_s
      gemfile = "source \"https://rubygems.org\"\ngem \"techycorp-nmax\", \"= #{version}\"\n" \
                "gem \"rspec\", \"~> 3.13\"\n"
      File.write(File.join(dir, "app", "Gemfile"), gemfile)
      bundle_install(dir, vars, ConsumerSmoke.ruby_bin("bundle"), "install", "--local")
      version
    end

    def bundle_install(dir, vars, *cmd)
      app = File.join(dir, "app")
      installed = ConsumerSmoke.run(vars, *cmd, chdir: app)
      ConsumerSmoke.fail!("bundle install (#{cmd.last(2).join(' ')})", installed) unless installed.status.success?
      bundler = ConsumerSmoke.run(vars, ConsumerSmoke.ruby_bin("bundle"),
                                  "--version", chdir: app)
      ConsumerSmoke.ok("installed techycorp-nmax in a throwaway consumer (#{bundler.out.strip}, Ruby #{RUBY_VERSION})")
    end
  end
end
