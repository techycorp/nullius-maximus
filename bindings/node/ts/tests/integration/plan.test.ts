import { describe, expect, it } from "vitest";

import { type Binding, binding } from "../../src/native.js";

const GEO: Binding.Interface = { key: 1, about: "geo" };
const world = (key: number, id: string): Binding.World => ({ key, id, interface: GEO, dependsOn: [] });

const makeClaim = (overrides: Partial<Binding.Claim>): Binding.Claim => ({
  key: 2,
  id: "claim",
  interface: GEO,
  control: { kind: "none" },
  faithful: [],
  form: {
    kind: "statement",
    failsIf: [
      { kind: "standIn", world: world(11, "w") },
      { kind: "perturbation", world: world(12, "p") },
    ],
  },
  ...overrides,
});

describe("plan", () => {
  it("plan must name a claim's runs with a control and a faithful stand-in, in running order", () => {
    const claim = makeClaim({ control: { kind: "claim", key: 3, id: "k" }, faithful: [world(10, "f")] });
    expect(binding.plan(claim, "fast")).toStrictEqual([
      { run: { kind: "faithful", world: "f" }, name: "faithful stand-in f" },
      { run: { kind: "wrongWorld", world: "w" }, name: "wrong-world stand-in w" },
    ]);
    expect(binding.plan(claim, "real")).toStrictEqual([
      { run: { kind: "control", control: "k" }, name: "control k" },
      { run: { kind: "real" }, name: "the real system" },
      { run: { kind: "perturbation", perturbation: "p" }, name: "perturbation p in the claim's process" },
    ]);
  });

  it("plan must give a claim with no control and no faithful stand-in its unreachable stand-in and in-process runs", () => {
    const claim = makeClaim({});
    expect(binding.plan(claim, "fast")).toStrictEqual([
      { run: { kind: "wrongWorld", world: "w" }, name: "wrong-world stand-in w" },
      { run: { kind: "unreachable", about: "geo" }, name: "unreachable stand-in of geo" },
    ]);
    expect(binding.plan(claim, "real")).toStrictEqual([
      { run: { kind: "real" }, name: "the real system" },
      { run: { kind: "perturbation", perturbation: "p" }, name: "perturbation p in the claim's process" },
      { run: { kind: "inProcess", world: "w" }, name: "wrong-world stand-in w in the claim's process" },
    ]);
  });
});
