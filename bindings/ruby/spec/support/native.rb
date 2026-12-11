# frozen_string_literal: true

# The native extension through `require "nmax"` (the gate's local build,
# lib/nmax/nmax.bundle). Specs call it from a `before(:context)` hook, never
# at load time, so the :pure runs under other Rubies, whose ABI the local
# build isn't, load every spec file without it.
module NativeSupport
  module_function

  # nmax with its runner (`require "nmax/runner"`), so the specs' claims
  # have something to run them, as nmax requires of every claim.
  def load!
    require_relative "../../lib/nmax/runner"
  end

  # What `block` raised (any Exception), or nil when it returned.
  def raised
    yield
    nil
  rescue Exception => e # rubocop:disable Lint/RescueException
    e
  end
end
