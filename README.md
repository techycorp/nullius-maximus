# nullius-maximus

*Nullius in verba*: take nobody's word for it.

nmax checks what your tests believe about hosted services you can't run yourself, such as a payments API or a
public data feed. You write each belief as a [claim](docs/glossary.md#claim) in your test code. nmax then checks
the evidence for it: a test against the real system, exact quotes from the system's own docs, or a plain note that
the belief is only an [assumption](docs/glossary.md#assumption).

The repository is `nullius-maximus`. The library and its binary are `nmax`. It works in Rust, TypeScript, Python
and Ruby.

What you can run yourself (a library, a local program, your own other repository, a database in Docker on localhost)
gets ordinary tests instead, and build and CI infrastructure counts as "works in CI". Not every belief about a hosted
service needs a claim either: [docs/when-to-use-nmax.md](docs/when-to-use-nmax.md) says when one is worth writing,
and what to do instead when it isn't.

## Why

A test that runs against a [stand-in](docs/glossary.md#stand-in), such as a fake or a mock, checks your code only
against your own idea of the real system. If that idea is wrong, the tests still pass and the bug ships.

nmax runs a claim's test several times. On a stand-in that behaves as the claim says, the test must pass. On one
that behaves the wrong way, it must fail. On an [unreachable stand-in](docs/glossary.md#unreachable-stand-in),
which acts like a connection that never works, it must not pass, unless the claim names a control. In the real tier
it also runs against the real system, where it must pass. So a test that can't fail turns red, and so does one that
passes only because its setup is broken.

Each language's package is a thin [wrapper](docs/glossary.md#wrapper) on one Rust core. The core is checked
against fixtures generated from a Lean 4 model of the rules, which carries the proofs.

## Example

Each example below declares a toy geocoder as the [subject](docs/glossary.md#subject), two stand-ins for it, and
one claim. The claim's test must pass on `faithful_geo` and fail on `always_zero_geo`. The
[fast tier](docs/glossary.md#fast-tier) runs in your normal test suite. The [real tier](docs/glossary.md#real-tier)
also runs the test on the subject's `real` value, which in this toy is not a real system either. nmax's own test
suite runs each example as written here.

### Rust

```rust
use nmax::{asserting, claim, stand_in};

pub enum Geo {
    Faithful,
    AlwaysZero,
    Down,
}

impl Geo {
    fn geocode(&self, address: &str) -> &'static str {
        match self {
            Geo::Down => panic!("connection refused"),
            Geo::AlwaysZero => "ZERO_RESULTS",
            Geo::Faithful if address == "nowhere" => "ZERO_RESULTS",
            Geo::Faithful => "OK",
        }
    }
}

nmax::interface! {
    GEO: Geo,
    about = "toy:geocoder",
    real = || Ok(Geo::Faithful),
    unreachable = || Geo::Down,
}

#[stand_in(GEO)]
fn faithful_geo() -> Geo {
    Geo::Faithful
}

#[stand_in(GEO)]
fn always_zero_geo() -> Geo {
    Geo::AlwaysZero
}

#[claim(GEO,
    statement = "a known address returns OK",
    scope = "a toy subject in this test process: no real subject",
    version = any,
    control = none,
    faithful = [faithful_geo],
    fails_if = [always_zero_geo])]
fn known_address(g: &Geo) {
    let status = g.geocode("1600 Amphitheatre Parkway");
    asserting(|| assert_eq!(status, "OK"));
}
```

`cargo test` runs `known_address::nmax_fast`. `cargo test --features real` adds `known_address::nmax_real`, once
your crate declares `[features] real = []`. The test that runs this example:
[crates/nmax/tests/readme_example.rs](crates/nmax/tests/readme_example.rs).

### TypeScript

```ts
import { expect } from "vitest";
import { claim, standIn, subject } from "@techycorp/nmax";

type Geo = { readonly geocode: (address: string) => string };

const geo = (kind: "faithful" | "alwaysZero" | "down"): Geo => ({
  geocode: (address) => {
    if (kind === "down") throw new Error("connection refused");
    return kind === "alwaysZero" || address === "nowhere" ? "ZERO_RESULTS" : "OK";
  },
});

const GEO = subject<Geo>({ about: "toy:geocoder", real: () => geo("faithful"), unreachable: () => geo("down") });
const faithfulGeo = standIn(GEO, "faithful_geo", () => geo("faithful"));
const alwaysZeroGeo = standIn(GEO, "always_zero_geo", () => geo("alwaysZero"));

const knownAddress = claim(GEO, "known_address", {
  statement: "a known address returns OK",
  scope: "a toy subject in this test process: no real subject",
  version: "any",
  control: "none",
  faithful: [faithfulGeo],
  failsIf: [alwaysZeroGeo],
}, (g, t) => {
  const status = g.geocode("1600 Amphitheatre Parkway");
  t.asserting(() => expect(status).toBe("OK"));
});
```

Declare it at a test file's top level. `vitest run` runs `known_address > nmax_fast`. With `NMAX_REAL=1` set in a
vitest project's `test.env`, it also runs `known_address > nmax_real`. The test that runs this example:
[bindings/node/ts/tests/integration/readme-example.test.ts](bindings/node/ts/tests/integration/readme-example.test.ts).

### Python

```python
from dataclasses import dataclass

import nmax


@dataclass(frozen=True)
class Geo:
    kind: str

    def geocode(self, address: str) -> str:
        if self.kind == "down":
            raise ConnectionError("connection refused")
        return "ZERO_RESULTS" if self.kind == "always_zero" or address == "nowhere" else "OK"


GEO = nmax.subject(
    about="toy:geocoder", real=lambda: Geo("faithful"), unreachable=lambda: Geo("down")
)


@nmax.stand_in(GEO)
def faithful_geo() -> Geo:
    return Geo("faithful")


@nmax.stand_in(GEO)
def always_zero_geo() -> Geo:
    return Geo("always_zero")


@nmax.claim(
    GEO,
    statement="a known address returns OK",
    scope="a toy subject in this test process: no real subject",
    version="any",
    control=None,
    faithful=[faithful_geo],
    fails_if=[always_zero_geo],
)
def known_address(g: Geo, t: nmax.Run) -> None:
    status = g.geocode("1600 Amphitheatre Parkway")
    with t.asserting():
        assert status == "OK"
```

Declare it at a test module's top level. `pytest` runs its `nmax_fast` item. `NMAX_REAL=1 pytest` adds its
`nmax_real` item. The test that runs this example:
[bindings/python/tests/integration/test_readme_example.py](bindings/python/tests/integration/test_readme_example.py).

### Ruby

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

`rspec` runs `known_address nmax_fast`. `NMAX_REAL=1 rspec` adds `known_address nmax_real`. The body runs on the
example, so `expect` works in it. The test that runs this example:
[bindings/ruby/spec/integration/readme_example_spec.rb](bindings/ruby/spec/integration/readme_example_spec.rb).

A larger example, with clauses, a control and a perturbation, is in [docs/product.md](docs/product.md), section 5.

## Install

Since 0.6.0 (2026-12-13), nmax is on crates.io, npm, PyPI and RubyGems.

Rust, and in `Cargo.toml` the feature that turns on the real tier:

```sh
cargo add --dev nmax
```

```toml
[features]
real = []
```

TypeScript (vitest is a peer dependency, and vite is vitest's; see [docs/typescript.md](docs/typescript.md)):

```sh
npm install --save-dev @techycorp/nmax vitest vite
```

Python:

```sh
pip install nmax
```

Ruby: `gem install techycorp-nmax`, or `gem "techycorp-nmax", group: :test` in the `Gemfile`.

The npm package, the wheels and the gems carry native code built for linux-x64 and linux-arm64 (glibc) and
darwin-arm64; each language's guide says what has been seen running where.

Each language's guide covers the gate steps, the real tier and the details of that language:
[Rust](docs/rust.md), [TypeScript](docs/typescript.md), [Python](docs/python.md), [Ruby](docs/ruby.md).

## Documentation

- [docs/product.md](docs/product.md): what nmax does, precisely. Section 10 has the status and the roadmap.
- [docs/when-to-use-nmax.md](docs/when-to-use-nmax.md): when a claim is worth writing, and what to do instead.
- [docs/glossary.md](docs/glossary.md): the terms nmax uses.
- [docs/migrating-from-vendor-claims.md](docs/migrating-from-vendor-claims.md): moving a repository off the old
  `vendor-claims.toml` manifest. Every known repository has moved (2026-12-14); none uses `vendor-claims.toml`. The old CLI, `nmax check`, still ships but has no known user.
- [CHANGELOG.md](CHANGELOG.md): what changed.

## Building

`just check-all` runs the whole gate, and `just check` the part a change needs. They need [mise](https://mise.jdx.dev/), which installs the pinned Node, Bun, uv
and Ruby from `mise.toml`, and rustup, which reads `rust-toolchain.toml`. The main recipes are in
[docs/building.md](docs/building.md); `just --list` shows them all. Conventions for working in this repository
are in [AGENTS.md](AGENTS.md).

## License

MIT: see [LICENSE](LICENSE).
