# frozen_string_literal: true

# The red corpus's own setup (scripts/red-check.rb runs each case alone, from
# bindings/ruby/, as `rspec --options red/.rspec red/<file> -E '\A<claim> <example>\z'`,
# so places read `red/<file>:…`): nmax/rspec, then the toy and the two
# assumptions. Both tiers are defined: the script sets NMAX_REAL=1, as
# `--features red,real` does for red.rs.
require "nmax/rspec"
require_relative "toy"
require_relative "assumptions"
