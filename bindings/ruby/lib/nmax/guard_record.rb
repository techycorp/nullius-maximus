# frozen_string_literal: true

require "json"

module Nmax
  # nmax-real-guard's record of the run: a reporter listener, not a
  # formatter, so the project's formatters stay as they are
  # (spec/trusted/rspec_listener_claim_spec.rb). nmax/rspec's `before(:suite)`
  # hook registers it when NMAX_GUARD_REPORT names a file; each nmax example
  # that finishes appends `{ id, status, pid }` to it as one JSON line, so
  # what ran before a run stopped early is kept, and the guard can tell its
  # own rspec's lines from a nested run's.
  class GuardRecord
    def self.install(reporter, path)
      reporter.register_listener(new(path), :example_finished)
    end

    def initialize(path)
      @path = path
    end

    def example_finished(notification)
      e = notification.example
      return unless e.metadata[:nmax]

      line = JSON.generate("id" => e.id, "status" => e.execution_result.status.to_s, "pid" => Process.pid)
      File.open(@path, "a") { |f| f.puts(line) }
    end
  end
end
