// Identity is the declaration object's key, never its ID or `about`
// (writer's call 4): two objects sharing an ID reach `validate` as two.
import { describe, expect, it } from "vitest";

import { type Binding, binding } from "../../src/native.js";

const GEO: Binding.Interface = { key: 1, about: "geo" };
const world = (key: number, id: string, iface: Binding.Interface = GEO): Binding.World => ({
  key,
  id,
  interface: iface,
  dependsOn: [],
});
const WRONG: Binding.World = world(20, "wrong");

const makeClaim = (key: number, id: string, faithful: Binding.World, control?: Binding.Claim): Binding.Claim => ({
  key,
  id,
  interface: GEO,
  control: control === undefined ? { kind: "none" } : { kind: "claim", key: control.key, id: control.id },
  faithful: [faithful],
  form: { kind: "statement", failsIf: [{ kind: "standIn", world: WRONG }] },
});

// The core reports a duplicate once per extra occurrence; the distinct ones are compared.
const rules = (v: Binding.Validated) => [
  ...new Map(
    v.violations.map(({ rule, world, about, claim }) => [`${rule} ${world} ${about} ${claim}`, { rule, world, about, claim }]),
  ).values(),
];

describe("validate", () => {
  it("validate must report two stand-ins sharing an ID, declared as two objects, as dup_world", () => {
    const control = makeClaim(2, "control", world(11, "ok"));
    const claim = makeClaim(3, "claim", world(10, "ok"), control);
    const v = binding.validate({ claim, control });
    expect(rules(v)).toStrictEqual([{ rule: "dup_world", world: "ok", about: undefined, claim: undefined }]);
    expect(v.failure).toBe(
      "the claim's declarations break a rule:\n  dup_world: two stand-ins or perturbations have the ID ok\n  dup_world: two stand-ins or perturbations have the ID ok",
    );
  });

  it("validate must give two subjects sharing an about two unreachable stand-ins, dup_unreachable", () => {
    const twin: Binding.Interface = { key: 2, about: "geo" };
    const claim = makeClaim(3, "claim", world(10, "ok", twin));
    expect(rules(binding.validate({ claim }))).toStrictEqual([
      { rule: "dup_unreachable", world: undefined, about: "geo", claim: undefined },
    ]);
  });

  it("validate must report a claim and its control, two objects sharing an ID, as dup_claim", () => {
    const ok = world(10, "ok");
    const control = makeClaim(2, "same", ok);
    const v = binding.validate({ claim: makeClaim(3, "same", ok, control), control });
    expect(rules(v)).toContainEqual({ rule: "dup_claim", world: undefined, about: undefined, claim: "same" });
  });

  it("validate must find nothing when one object is named twice (a stand-in by the claim and its control)", () => {
    const ok = world(10, "ok");
    const control = makeClaim(2, "control", ok);
    const v = binding.validate({ claim: makeClaim(3, "claim", ok, control), control });
    expect(v.violations).toStrictEqual([]);
    expect(v.failure).toBeUndefined();
  });

  it("validate must count a claim given as its own control once (one object named twice)", () => {
    const ok = world(10, "ok");
    const self = makeClaim(3, "claim", ok);
    const claim = makeClaim(3, "claim", ok, self);
    expect(rules(binding.validate({ claim, control: self })).map((r) => r.rule)).not.toContain("dup_claim");
    expect(rules(binding.validate({ claim, control: self })).map((r) => r.rule)).toContain("bad_control");
  });

  it.each([
    { name: "2**32+10", key: 2 ** 32 + 10 },
    { name: "10.7", key: 10.7 },
    { name: "-1", key: -1 },
    { name: "NaN", key: Number.NaN },
  ])("validate must refuse the key $name, never coerce it", ({ key }) => {
    const claim = makeClaim(3, "claim", world(key, "ok"));
    expect(() => binding.validate({ claim })).toThrow(
      new RegExp(`^nmax: a key must be an integer from 0 to 4294967295, not ${String(key).replace(".", "\\.")}$`),
    );
    expect(binding.validate({ claim: makeClaim(3, "claim", world(4294967295, "ok")) }).violations).toStrictEqual([]);
  });
});
