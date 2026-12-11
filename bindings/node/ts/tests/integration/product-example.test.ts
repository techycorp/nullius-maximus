// docs/product.md §5's example (crates/nmax/tests/claims.rs, abridged) in
// TypeScript: the same subject, stand-ins, perturbation, assumption and
// claims, declared with the vitest entry, so each registers `<name> >
// nmax_fast` here like a consumer's, and `answers_are_stateless >
// nmax_assumption` (counted by the gate's ratchet, ts/nmax-assumptions).
// The tests below run each claim through `runClaim` and check what §5's
// "What this declares and runs" says of it.
import { describe, expect, it } from "vitest";

import { type ClausesRun, assumption, claim, standIn, perturbation, subject } from "../../src/index.js";
import { claim as unregistered, runClaim } from "../../src/runner.js";

type Kind = "faithful" | "faithfulCached" | "alwaysOk" | "alwaysZero" | "denied" | "down";

type Geo = { readonly kind: Kind; readonly geocode: (address: string) => string };

const answer = (kind: Kind, address: string): string => {
  switch (kind) {
    case "faithful":
    case "faithfulCached":
      return address === "nowhere" ? "ZERO_RESULTS" : "OK";
    case "alwaysOk":
      return "OK";
    case "alwaysZero":
      return "ZERO_RESULTS";
    case "denied":
      return "REQUEST_DENIED";
    case "down":
      throw new Error("connection refused");
  }
};

const geo = (kind: Kind): Geo => ({ kind, geocode: (address) => answer(kind, address) });

const GEO = subject<Geo>({ about: "toy:geocoder", real: () => geo("faithful"), unreachable: () => geo("down") });

const faithfulGeo = standIn(GEO, "faithful_geo", () => geo("faithful"));
const cachedGeo = standIn(GEO, "cached_geo", () => geo("faithfulCached"));
const alwaysOkGeo = standIn(GEO, "always_ok_geo", () => geo("alwaysOk"));
const alwaysZeroGeo = standIn(GEO, "always_zero_geo", () => geo("alwaysZero"));
const deniedGeo = standIn(GEO, "denied_geo", () => geo("denied"));

const SCOPE = "a toy subject in this test process: no real subject";

const knownAddress = claim(
  GEO,
  "known_address",
  {
    statement: "a known address returns OK",
    scope: SCOPE,
    version: "any",
    control: "none",
    faithful: [faithfulGeo, cachedGeo],
    failsIf: [alwaysZeroGeo, deniedGeo],
  },
  (g, t) => {
    const status = g.geocode("1600 Amphitheatre Parkway");
    t.asserting(() => expect(status).toBe("OK"));
  },
);

const impossibleAddress = claim(
  GEO,
  "impossible_address",
  {
    statement: "an impossible address returns ZERO_RESULTS",
    scope: SCOPE,
    version: "any",
    control: knownAddress,
    faithful: [faithfulGeo, cachedGeo],
    failsIf: [alwaysOkGeo, deniedGeo],
  },
  (g, t) => {
    const status = g.geocode("nowhere");
    t.asserting(() => expect(status).toBe("ZERO_RESULTS"));
  },
);

type Both = "KNOWN" | "IMPOSSIBLE";

const BOTH = { KNOWN: "a known address returns OK", IMPOSSIBLE: "an impossible address returns ZERO_RESULTS" } as const;

/** A helper that asserts a clause takes the run handle (Rust's helper names `both_addresses::IMPOSSIBLE`). */
const impossibleClause = (g: Geo, t: ClausesRun<Both>): void => {
  const status = g.geocode("nowhere");
  t.clause("IMPOSSIBLE", () => expect(status).toBe("ZERO_RESULTS"));
};

/** Two clauses; the second needs the first, and a helper asserts it. */
const bothBody = (g: Geo, t: ClausesRun<Both>): void => {
  const status = g.geocode("1600 Amphitheatre Parkway");
  if (!t.clause("KNOWN", () => expect(status).toBe("OK")).passed) return;
  impossibleClause(g, t);
};

const bothAddresses = claim(
  GEO,
  "both_addresses",
  {
    clauses: BOTH,
    scope: SCOPE,
    version: "any",
    needs: { IMPOSSIBLE: ["KNOWN"] },
    control: "none",
    faithful: [faithfulGeo, cachedGeo],
    failsIf: { KNOWN: [alwaysZeroGeo], IMPOSSIBLE: [alwaysOkGeo] },
  },
  bothBody,
);

/** The real geocoder set up to answer every address OK; it reads the real value and builds another. */
const answersOk = perturbation(GEO, "answers_ok", (real) => {
  if (real.kind !== "faithful") throw new Error(`answers_ok: the real value is ${real.kind}, not faithful`);
  return geo("alwaysOk");
});

const perturbed = claim(
  GEO,
  "perturbed",
  {
    clauses: BOTH,
    scope: SCOPE,
    version: "any",
    control: "none",
    faithful: [faithfulGeo],
    failsIf: { KNOWN: [alwaysZeroGeo], IMPOSSIBLE: [answersOk] },
  },
  (g, t) => {
    const [known, nowhere] = [g.geocode("1600 Amphitheatre Parkway"), g.geocode("nowhere")];
    t.clause("KNOWN", () => expect(known).toBe("OK"));
    t.clause("IMPOSSIBLE", () => expect(nowhere).toBe("ZERO_RESULTS"));
  },
);

const answersAreStateless = assumption("answers_are_stateless", {
  about: "toy:geocoder",
  statement: "the toy geocoder answers each address the same way every time",
  context: "a toy belief for product.md §5's example in TypeScript (2026-12-08); nothing real relies on it",
});

/** A stand-in that depends on an assumption. */
const statelessGeo = standIn(GEO, "stateless_geo", () => geo("faithful"), { dependsOn: [answersAreStateless] });

const RANGED = {
  statement: "a known address returns OK, with a range and a dependency",
  scope: "the toy geocoder in this process: no network, no quota",
  version: ">= 1.2, <2",
  dependsOn: [answersAreStateless],
  control: "none",
  faithful: [statelessGeo],
  failsIf: [alwaysZeroGeo],
} as const;

const ranged = claim(GEO, "ranged", RANGED, (g, t) => {
  const status = g.geocode("1600 Amphitheatre Parkway");
  t.asserting(() => expect(status).toBe("OK"));
});

/** Each run's announced name, in order. */
const announced = async (c: typeof knownAddress, tier: "fast" | "real"): Promise<{ readonly green: boolean; readonly names: readonly string[] }> => {
  const names: string[] = [];
  const report = await runClaim(c, tier, { announce: (line) => names.push(line) });
  return { green: report.green, names };
};

describe("product.md §5's example in TypeScript", () => {
  it("known_address must be green in both tiers, its unreachable stand-in's error accepted", async () => {
    const fast = await runClaim(knownAddress, "fast");
    expect(fast.green, fast.message).toBe(true);
    expect(fast.block).toContain("unreachable stand-in of toy:geocoder: an error at ts/tests/integration/product-example.test.ts:");
    expect((await runClaim(knownAddress, "real")).green).toBe(true);
  });

  it("impossible_address must run its control, known_address, before the real run", async () => {
    expect((await runClaim(impossibleAddress, "fast")).green).toBe(true);
    const real = await announced(impossibleAddress, "real");
    expect(real.green).toBe(true);
    expect(real.names).toStrictEqual(["nmax: impossible_address: control known_address", "nmax: impossible_address: the real system"]);
  });

  it("both_addresses must be green, IMPOSSIBLE not reached in KNOWN's wrong world", async () => {
    const fast = await runClaim(bothAddresses, "fast");
    expect(fast.green, fast.message).toBe(true);
    expect(fast.block).toMatch(
      /\n {2}wrong-world stand-in always_zero_geo: an assertion failure, a clause not reached\n {4}clause KNOWN: failed at .*\n.*\n {4}clause IMPOSSIBLE: not reached\n/,
    );
    expect((await runClaim(bothAddresses, "real")).green).toBe(true);
  });

  it("denied_geo must serve both_addresses filed under KNOWN, and make it red filed under IMPOSSIBLE", async () => {
    const options = { clauses: BOTH, scope: SCOPE, version: "any", needs: { IMPOSSIBLE: ["KNOWN"] }, control: "none", faithful: [faithfulGeo] } as const;
    const underKnown = unregistered(GEO, "denied_under_known", { ...options, failsIf: { KNOWN: [deniedGeo], IMPOSSIBLE: [alwaysOkGeo] } }, bothBody);
    const underImpossible = unregistered(
      GEO,
      "denied_under_impossible",
      { ...options, failsIf: { KNOWN: [alwaysZeroGeo], IMPOSSIBLE: [alwaysOkGeo, deniedGeo] } },
      bothBody,
    );
    expect((await runClaim(underKnown, "fast")).green).toBe(true);
    const red = await runClaim(underImpossible, "fast");
    expect(red.green).toBe(false);
    expect(red.message).toContain("wrong-world stand-in denied_geo (for clause IMPOSSIBLE), clause KNOWN: needs a pass, got an assertion failure");
  });

  it("perturbed must print its fast tier's note, and run answers_ok on the real value in the real tier", async () => {
    const fast = await runClaim(perturbed, "fast");
    expect(fast.green, fast.message).toBe(true);
    expect(fast.fastTierNotes).toStrictEqual(["nmax: perturbed: clause IMPOSSIBLE: wrong world only in the real tier"]);
    const real = await announced(perturbed, "real");
    expect(real.green).toBe(true);
    expect(real.names).toStrictEqual(["nmax: perturbed: the real system", "nmax: perturbed: perturbation answers_ok in the claim's process"]);
  });

  it("ranged must be green, its stand-in's dependency listed under its runs", async () => {
    const fast = await runClaim(ranged, "fast");
    expect(fast.green, fast.message).toBe(true);
    expect(fast.block).toContain(
      "  faithful stand-in stateless_geo: a pass\n    depends on assumption answers_are_stateless: the toy geocoder answers each address the same way every time",
    );
  });

  it("ranged's red twin must report §5's text: the statement, scope, version, dependency, then the reason", async () => {
    const twin = unregistered(GEO, "ranged_red", RANGED, (g, t) => {
      const status = g.geocode("1600 Amphitheatre Parkway");
      t.asserting(() => expect(["OK", "ZERO_RESULTS"]).toContain(status));
    });
    const red = await runClaim(twin, "fast");
    expect(red.green).toBe(false);
    expect(red.message).toMatch(
      new RegExp(
        `^${[
          "a known address returns OK, with a range and a dependency",
          "  scope: the toy geocoder in this process: no network, no quota",
          "  version: >= 1.2, <2",
          "  depends on assumption answers_are_stateless: the toy geocoder answers each address the same way every time",
          "the claim's evidence doesn't hold:",
          "  wrong-world stand-in always_zero_geo: needs an assertion failure, got a pass",
          "",
        ]
          .join("\n")
          .replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}`,
      ),
    );
    expect(red.message).not.toMatch(/verified by|proven by/);
  });
});
