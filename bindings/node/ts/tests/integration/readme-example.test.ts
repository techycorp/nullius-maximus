// The TypeScript example in the repository's README.md and in the npm
// package's README.md (bindings/node/README.md), as a consumer writes it:
// each one's ```ts block is this file's text between the two `readme example`
// marker lines, exactly, with "@techycorp/nmax" where this file imports
// "../../src/index.js" (the first tests check it). Its claim registers
// `known_address > nmax_fast` here; the last test runs it in both tiers.
import { readFileSync } from "node:fs";
import { describe, it } from "vitest";

import { runClaim } from "../../src/runner.js";

// readme example: start
import { expect } from "vitest";
import { claim, standIn, subject } from "../../src/index.js";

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
// readme example: end

const READMES = [
  { name: "the repository's README.md", url: new URL("../../../../../README.md", import.meta.url) },
  { name: "the npm package's README.md", url: new URL("../../../README.md", import.meta.url) },
];

/** The text of each ```ts block in `markdown`. */
const tsBlocks = (markdown: string): readonly string[] => [...markdown.matchAll(/\n```ts\n(.*?\n)```\n/gs)].map((m) => m[1] ?? "");

/** The text between `source`'s `readme example` marker lines. */
const markedRegion = (source: string): string | undefined => /\/\/ readme example: start\n(.*?)\/\/ readme example: end\n/s.exec(source)?.[1];

describe("the READMEs' TypeScript example", () => {
  it.each(READMES)("$name's block must be this file's text, importing @techycorp/nmax", ({ url }) => {
    const blocks = tsBlocks(readFileSync(url, "utf8"));
    expect(blocks).toHaveLength(1);
    const asHere = (blocks[0] ?? "").replace('from "@techycorp/nmax";', 'from "../../src/index.js";');
    expect(asHere).toBe(markedRegion(readFileSync(new URL(import.meta.url), "utf8")));
  });

  it("known_address must be green in both tiers", async () => {
    const fast = await runClaim(knownAddress, "fast");
    expect(fast.green, fast.message).toBe(true);
    const real = await runClaim(knownAddress, "real");
    expect(real.green, real.message).toBe(true);
  });
});
