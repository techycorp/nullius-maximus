// Q81 b: every validate and verdict case of the Lean fixtures through the
// binding's plain data, each tested claim a declaration can say through the
// declaration shape. The counts of claims passed in the model's own shape, and
// of references no declaration of JS objects can make, are printed and pinned.
import { describe, expect, it } from "vitest";

import { binding } from "../../src/native.js";
import {
  type FixtureModel,
  type ValidateFile,
  type VerdictFile,
  dangling,
  errorKey,
  parseFixture,
  rawReason,
  readFixture,
  toModel,
  toRunTable,
} from "../support/fixtures.js";

const VALIDATE_CASES = 898;
const VERDICT_CASES = 918;
const TIERS = ["fast", "real"] as const;

const tally = (items: readonly string[]): Readonly<Record<string, number>> =>
  Object.fromEntries([...new Set(items)].sort().map((k) => [k, items.filter((x) => x === k).length]));

/** How a model's claims go through the binding, and what a declaration couldn't say. */
const expressible = (m: FixtureModel) => ({
  raw: m.claims.map(rawReason).filter((r) => r !== undefined),
  dangling: m.claims.flatMap((c) => dangling(m, c)),
});

describe("the Lean fixtures through the binding", () => {
  it("validateModel must agree with Lean on every validate case", () => {
    const { cases } = readFixture<ValidateFile>("validate.json");
    expect(cases).toHaveLength(VALIDATE_CASES);
    const disagree = cases.flatMap((c) => {
      // The core lists an error once per occurrence (dup_world twice for three
      // stand-ins sharing an ID), Lean once, so the binding's are made distinct;
      // Lean's must already be (the Rust reader refuses a repeat).
      const got = [...new Set(binding.validateModel(toModel(c.model)).map(errorKey))].sort();
      const want = c.errors.map(errorKey).sort();
      if (new Set(want).size !== want.length) return [`${c.name}: Lean lists an error twice`];
      const same = JSON.stringify(got) === JSON.stringify(want);
      return same ? [] : [`${c.name}: lean ${want.join(" ")} / binding ${got.join(" ")}`];
    });
    const per = cases.map((c) => expressible(c.model));
    const counts = {
      declaredClaims: cases.reduce((n, c, i) => n + c.model.claims.length - per[i].raw.length, 0),
      rawClaims: tally(per.flatMap((p) => p.raw)),
      casesAllDeclared: per.filter((p) => p.raw.length === 0).length,
      casesWithDangling: per.filter((p) => p.dangling.length > 0).length,
      casesDeclarableFromObjects: per.filter((p) => p.raw.length === 0 && p.dangling.length === 0).length,
    };
    console.info(`validate.json: ${JSON.stringify(counts)}`);
    expect(disagree).toStrictEqual([]);
    expect(counts).toStrictEqual({
      declaredClaims: 8858,
      rawClaims: { "source claim": 861, "under an undeclared clause": 163 },
      casesAllDeclared: 35,
      casesWithDangling: 143,
      casesDeclarableFromObjects: 27,
    });
  });

  it("verdictTable must agree with Lean on every verdict case, claim and tier", () => {
    const { model, cases } = readFixture<VerdictFile>("verdict.json");
    expect(cases).toHaveLength(VERDICT_CASES);
    const claims = toModel(model).claims;
    expect(claims).toHaveLength(model.claims.length);
    const disagree = cases.flatMap((c) =>
      c.verdicts.flatMap((v) => {
        const claim = claims.find((m) => m.claim.id === v.claim);
        if (claim === undefined) return [`${c.name}: no claim ${v.claim}`];
        return TIERS.flatMap((tier) => {
          const lean = tier === "fast" ? v.fast : v.real_tier;
          const got = binding.verdictTable(toRunTable(c.run), claim, tier);
          return got.green === lean ? [] : [`${c.name}: ${v.claim} ${tier}: lean ${lean}, binding ${got.reasons.join("; ")}`];
        });
      }),
    );
    const { raw, dangling: refs } = expressible(model);
    console.info(`verdict.json: ${claims.length - raw.length} declared claims, raw ${JSON.stringify(tally(raw))}, ${refs.length} dangling references`);
    expect(disagree).toStrictEqual([]);
    expect({ raw: tally(raw), dangling: refs.length }).toStrictEqual({ raw: { "source claim": 1 }, dangling: 0 });
    // 60 s only catches a hang: the run is CPU-bound, about 3 s alone and
    // 4.6 to 5.3 s in the full suite (child vitest runs at one worker each),
    // past vitest's 5 s default.
  }, 60_000);

  it("the fixture reader must refuse a format other than v5, like the Rust reader", () => {
    expect(() => parseFixture("validate.json", '{"format": "v3", "cases": []}')).toThrow(
      'validate.json.format: "v3", expected "v5"',
    );
    expect(parseFixture<{ cases: unknown[] }>("validate.json", '{"format": "v5", "cases": []}').cases).toStrictEqual([]);
  });
});
