# frozen_string_literal: true

require "json"
require "rspec/core"
require_relative "rspec"

module Nmax
  # The listing nmax-ratchet and nmax-real-guard read: an RSpec formatter
  # for `rspec --dry-run --require nmax/listing --format Nmax::Listing --out
  # <file>`, which writes every example the run would run (its ID, full
  # description and nmax tier) and the count of errors outside examples, as
  # JSON, when the run closes (spec/trusted/rspec_dry_run_listing_claim_spec.rb).
  # Loading it loads nmax/rspec, so every declaration registers its group
  # even where spec_helper would load nmax/rspec late or not at all.
  class Listing
    RSpec::Core::Formatters.register self, :example_started, :dump_summary, :close

    def initialize(output)
      @output = output
      @examples = []
      @errors = nil
    end

    def example_started(notification)
      e = notification.example
      @examples << { "id" => e.id, "name" => e.full_description, "nmax" => e.metadata[:nmax]&.to_s }
    end

    def dump_summary(notification)
      @errors = notification.errors_outside_of_examples_count
    end

    def close(_notification)
      @output.write(JSON.generate("examples" => @examples, "errors_outside_examples" => @errors))
    end
  end
end
