# frozen_string_literal: true

# docs/product.md §5's example in Ruby (spec/support/product_example.rb),
# loaded under nmax/rspec as a consumer's spec would: each claim registers
# `<name> nmax_fast` (and `<name> nmax_real` under NMAX_REAL=1), and
# `answers_are_stateless nmax_assumption` shows its report, counted by the
# gate's ratchet (bindings/ruby/nmax-assumptions). What §5 says of each claim is checked
# in spec/integration/product_example_spec.rb.
require_relative "../../lib/nmax/rspec"
require_relative "../support/product_example"
