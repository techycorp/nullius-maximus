# nmax for RSpec

nmax checks what your tests believe about hosted services you can't run yourself, such as a payments
API or a public data feed. You write each belief as a claim in your RSpec suite. nmax then checks
the evidence for it: a test against the real system, exact quotes from the system's own docs, or a
plain note that the belief is only an assumption.

## Install

`gem install techycorp-nmax`, or in the `Gemfile` `gem "techycorp-nmax", group: :test`. It ships gems for
`arm64-darwin`, `x86_64-linux` and `aarch64-linux` (glibc), for Ruby 3.1 to 4.0, and declares rspec-core
`>= 3.13, < 4` as its dependency, so rspec-core installs with it.
`just gem-build` in this repository builds the arm64-darwin gem instead.

## Example

```ruby
# spec/spec_helper.rb
require "nmax/rspec"
```

```ruby
# spec/geo_spec.rb
Geo = Struct.new(:kind) do
  def geocode(address)
    raise "connection refused" if kind == :down

    kind == :always_zero || address == "nowhere" ? "ZERO_RESULTS" : "OK"
  end
end

GEO = Nmax.subject(about: "toy:geocoder", real: -> { Geo.new(:faithful) }, unreachable: -> { Geo.new(:down) })
FAITHFUL_GEO = Nmax.stand_in(GEO, :faithful_geo) { Geo.new(:faithful) }
ALWAYS_ZERO_GEO = Nmax.stand_in(GEO, :always_zero_geo) { Geo.new(:always_zero) }

Nmax.claim(GEO, :known_address,
           statement: "a known address returns OK",
           scope: "a toy subject in this test process: no real subject",
           version: :any,
           control: :none,
           faithful: [FAITHFUL_GEO],
           fails_if: [ALWAYS_ZERO_GEO]) do |g, t|
  status = g.geocode("1600 Amphitheatre Parkway")
  t.asserting { expect(status).to eq("OK") }
end
```

The claim's test must pass on `faithful_geo` and fail on `always_zero_geo`. `rspec` runs
`known_address nmax_fast`. `NMAX_REAL=1 rspec` adds `known_address nmax_real`, which also runs the
test on the subject's `real` value.

## More

Everything else is in the repository's README: https://github.com/techycorp/nullius-maximus#readme.
The Ruby guide covers webmock, the gate's executables and where to declare claims:
https://github.com/techycorp/nullius-maximus/blob/master/docs/ruby.md.

## License

MIT, copyright 2026 TechyCorp: https://github.com/techycorp/nullius-maximus/blob/master/LICENSE.
