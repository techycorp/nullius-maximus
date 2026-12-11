# frozen_string_literal: true

# docs/product.md §5's example (crates/nmax/tests/claims.rs, abridged) in
# Ruby: the same subject, stand-ins, perturbation, assumption and claims.
# spec/claims/product_example_spec.rb requires it under nmax/rspec, so each
# claim registers `<name> nmax_fast` there like a consumer's, and
# `answers_are_stateless nmax_assumption` (counted by the gate's ratchet,
# bindings/ruby/nmax-assumptions); spec/integration/product_example_spec.rb requires
# it under nmax/runner and checks what §5's "What this declares and runs"
# says of each claim. The bodies call `expect`: they run on an example.
module ProductExample
  # A toy geocoder answering as its kind says; `:down` raises.
  Geo = Struct.new(:kind) do
    def geocode(address)
      case kind
      when :faithful, :faithful_cached then address == "nowhere" ? "ZERO_RESULTS" : "OK"
      when :always_ok then "OK"
      when :always_zero then "ZERO_RESULTS"
      when :denied then "REQUEST_DENIED"
      when :down then raise "connection refused"
      end
    end
  end

  GEO = Nmax.subject(about: "toy:geocoder", real: -> { Geo.new(:faithful) }, unreachable: -> { Geo.new(:down) })

  FAITHFUL_GEO = Nmax.stand_in(GEO, :faithful_geo) { Geo.new(:faithful) }
  CACHED_GEO = Nmax.stand_in(GEO, :cached_geo) { Geo.new(:faithful_cached) }
  ALWAYS_OK_GEO = Nmax.stand_in(GEO, :always_ok_geo) { Geo.new(:always_ok) }
  ALWAYS_ZERO_GEO = Nmax.stand_in(GEO, :always_zero_geo) { Geo.new(:always_zero) }
  DENIED_GEO = Nmax.stand_in(GEO, :denied_geo) { Geo.new(:denied) }

  SCOPE = "a toy subject in this test process: no real subject"

  KNOWN_ADDRESS = Nmax.claim(GEO, :known_address,
                             statement: "a known address returns OK", scope: SCOPE, version: :any, control: :none,
                             faithful: [FAITHFUL_GEO, CACHED_GEO], fails_if: [ALWAYS_ZERO_GEO, DENIED_GEO]) do |g, t|
    status = g.geocode("1600 Amphitheatre Parkway")
    t.asserting { expect(status).to eq("OK") }
  end

  IMPOSSIBLE_ADDRESS = Nmax.claim(GEO, :impossible_address,
                                  statement: "an impossible address returns ZERO_RESULTS", scope: SCOPE,
                                  version: :any, control: KNOWN_ADDRESS, faithful: [FAITHFUL_GEO, CACHED_GEO],
                                  fails_if: [ALWAYS_OK_GEO, DENIED_GEO]) do |g, t|
    status = g.geocode("nowhere")
    t.asserting { expect(status).to eq("ZERO_RESULTS") }
  end

  BOTH = { KNOWN: "a known address returns OK", IMPOSSIBLE: "an impossible address returns ZERO_RESULTS" }.freeze

  # A helper that asserts a clause takes the run handle (Rust's helper
  # names `both_addresses::IMPOSSIBLE`); `example` is what `expect` runs on.
  def self.impossible_clause(example, geo, run)
    status = geo.geocode("nowhere")
    run.clause(:IMPOSSIBLE) { example.expect(status).to example.eq("ZERO_RESULTS") }
  end

  # Two clauses; the second needs the first, and a helper asserts it.
  BOTH_BODY = proc do |g, t|
    status = g.geocode("1600 Amphitheatre Parkway")
    next unless t.clause(:KNOWN) { expect(status).to eq("OK") }.passed?

    ProductExample.impossible_clause(self, g, t)
  end

  BOTH_ADDRESSES = Nmax.claim(GEO, :both_addresses,
                              clauses: BOTH, scope: SCOPE, version: :any, needs: { IMPOSSIBLE: [:KNOWN] },
                              control: :none, faithful: [FAITHFUL_GEO, CACHED_GEO],
                              fails_if: { KNOWN: [ALWAYS_ZERO_GEO], IMPOSSIBLE: [ALWAYS_OK_GEO] }, &BOTH_BODY)

  # The real geocoder set up to answer every address OK; it reads the real
  # value and builds another.
  ANSWERS_OK = Nmax.perturbation(GEO, :answers_ok) do |real|
    raise "answers_ok: the real value is #{real.kind}, not faithful" unless real.kind == :faithful

    Geo.new(:always_ok)
  end

  PERTURBED = Nmax.claim(GEO, :perturbed,
                         clauses: BOTH, scope: SCOPE, version: :any, control: :none, faithful: [FAITHFUL_GEO],
                         fails_if: { KNOWN: [ALWAYS_ZERO_GEO], IMPOSSIBLE: [ANSWERS_OK] }) do |g, t|
    known = g.geocode("1600 Amphitheatre Parkway")
    nowhere = g.geocode("nowhere")
    t.clause(:KNOWN) { expect(known).to eq("OK") }
    t.clause(:IMPOSSIBLE) { expect(nowhere).to eq("ZERO_RESULTS") }
  end

  ANSWERS_ARE_STATELESS = Nmax.assumption(
    :answers_are_stateless,
    about: "toy:geocoder",
    statement: "the toy geocoder answers each address the same way every time",
    context: "a toy belief for product.md §5's example in Ruby (2026-12-10); nothing real relies on it"
  )

  # A stand-in that depends on an assumption.
  STATELESS_GEO = Nmax.stand_in(GEO, :stateless_geo, depends_on: [ANSWERS_ARE_STATELESS]) { Geo.new(:faithful) }

  RANGED_OPTIONS = { statement: "a known address returns OK, with a range and a dependency",
                     scope: "the toy geocoder in this process: no network, no quota", version: ">= 1.2, <2",
                     depends_on: [ANSWERS_ARE_STATELESS], control: :none, faithful: [STATELESS_GEO],
                     fails_if: [ALWAYS_ZERO_GEO] }.freeze

  RANGED = Nmax.claim(GEO, :ranged, **RANGED_OPTIONS) do |g, t|
    status = g.geocode("1600 Amphitheatre Parkway")
    t.asserting { expect(status).to eq("OK") }
  end
end
