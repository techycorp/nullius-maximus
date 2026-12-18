# frozen_string_literal: true

module Nmax
  VERSION = "0.6.0"

  # The rspec-core nmax runs under: the gemspec's runtime dependency, and
  # what loading nmax/rspec checks.
  RSPEC_CORE = [">= 3.13", "< 4"].freeze
end
