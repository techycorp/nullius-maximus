# frozen_string_literal: true

require_relative "errors"

module Nmax
  # The one config module: the environment variables nmax reads.
  module Config
    module_function

    # Whether the real tier's `nmax_real` examples are defined (writer's
    # call 5): NMAX_REAL unset or "" is the fast tier only, "1" the real
    # tier too; any other value is refused, so a typo can't silently drop
    # the real tier.
    def real_tier?(env = ENV)
      value = env["NMAX_REAL"]
      return false if value.nil? || value.empty?
      return true if value == "1"

      raise DeclarationError, "nmax: NMAX_REAL is #{value.inspect}; it must be unset, \"\" (the fast tier only) " \
                              "or \"1\" (the real tier too)"
    end

    # The file nmax-real-guard reads its record of the run from, which it
    # sets for the run it starts (TS's name), or nil.
    def guard_report(env = ENV)
      value = env["NMAX_GUARD_REPORT"]
      value.nil? || value.empty? ? nil : value
    end
  end
end
