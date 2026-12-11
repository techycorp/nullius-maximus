# frozen_string_literal: true

# A toy geocoder for the red corpus, crates/nmax-negative/src/toy.rs's
# counterpart: one value per kind, and the subject GEO.
module Toy
  # A geocoder answering as its kind says; `:down` raises.
  Geo = Struct.new(:kind) do
    def geocode(address)
      case kind
      when :faithful then address == "nowhere" ? "ZERO_RESULTS" : "OK"
      when :always_ok then "OK"
      when :always_zero then "ZERO_RESULTS"
      when :denied then "REQUEST_DENIED"
      when :down then raise "connection refused"
      end
    end
  end

  def self.geo(kind) = Geo.new(kind)

  GEO = Nmax.subject(about: "toy:geocoder", real: -> { Toy.geo(:faithful) }, unreachable: -> { Toy.geo(:down) })
end
