# @techycorp/nmax

nmax checks what your tests believe about hosted services you can't run yourself, such as a payments
API or a public data feed. You write each belief as a claim in your vitest suite. nmax then checks
the evidence for it: a test against the real system, exact quotes from the system's own docs, or a
plain note that the belief is only an assumption.

## Install

```sh
npm install --save-dev @techycorp/nmax vitest vite
```

vitest is a peer dependency (`>=5.0 <6`), not optional: nmax's claims register and run as vitest tests. vite is
needed because vitest requires it. nmax needs Node 24 or later. Prebuilt addons cover linux-x64-gnu, linux-arm64-gnu
and darwin-arm64 only.

## Example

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

The claim's test must pass on `faithful_geo` and fail on `always_zero_geo`. Declare it at a test
file's top level. `vitest run` runs `known_address > nmax_fast`. With `NMAX_REAL=1` set in a vitest
project's `test.env`, it also runs `known_address > nmax_real`, which runs the test on the subject's
`real` value.

## More

Everything else is in the repository's README: https://github.com/techycorp/nullius-maximus#readme.
The TypeScript guide covers the real tier, the gate's bins and Bun:
https://github.com/techycorp/nullius-maximus/blob/master/docs/typescript.md.

## License

MIT, copyright 2026 TechyCorp: https://github.com/techycorp/nullius-maximus/blob/master/LICENSE.
