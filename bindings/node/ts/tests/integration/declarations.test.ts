// A declared claim's plain data, field by field: the counterpart of
// crates/nmax/tests/claims.rs's checks on the macros' declarations. What the
// binding receives is what the declaration said, every reference by its
// object's key.
import { describe, expect, it } from "vitest";

import { binding } from "../../src/native.js";
import { claimData, claimRecord, neighbourhoodOf } from "../../src/plain.js";
import { assumption, claim, exact, standIn, perturbation, subject } from "../../src/runner.js";

type Geo = { readonly answer: string };
const geo = (answer: string): Geo => ({ answer });

const GEO = subject<Geo>({ about: "toy:geocoder", real: () => geo("OK"), unreachable: () => geo("down") });
const stateless = assumption("answers_are_stateless", {
  about: "toy:geocoder",
  statement: "the toy geocoder answers each address the same way every time",
  context: "a toy belief for the field-by-field test (2026-12-08); nothing real relies on it",
});
const faithfulGeo = standIn(GEO, "faithful_geo", () => geo("OK"), { dependsOn: [stateless] });
const alwaysZero = standIn(GEO, "always_zero_geo", () => geo("ZERO_RESULTS"));
const answersOk = perturbation(GEO, "answers_ok", () => geo("OK"));

const known = claim(
  GEO,
  "known_address",
  {
    statement: "a known address returns OK",
    scope: "the toy geocoder in this process: no network, no quota",
    version: ">= 1.2, <2",
    dependsOn: [stateless],
    control: "none",
    faithful: [faithfulGeo],
    failsIf: [alwaysZero],
  },
  (g, t) => {
    t.asserting(() => expect(g.answer).toBe("OK"));
  },
);

const both = claim(
  GEO,
  "both_addresses",
  {
    clauses: { KNOWN: "a known address returns OK", IMPOSSIBLE: "an impossible address returns ZERO_RESULTS" },
    scope: "a toy subject in this test process: no real subject",
    version: exact("sha256:0a1b2c3d", "2001-02-03"),
    needs: { IMPOSSIBLE: ["KNOWN", "KNOWN"] },
    control: known,
    faithful: [faithfulGeo],
    failsIf: { KNOWN: [alwaysZero], IMPOSSIBLE: [answersOk] },
  },
  (g, t) => {
    t.clause("KNOWN", () => expect(g.answer).toBe("OK"));
  },
);

const iface = { key: claimRecord(known).subject.key, about: "toy:geocoder" };

describe("a declared claim's plain data", () => {
  it("a statement claim must carry its statement, scope, version and dependencies", () => {
    const d = claimData(known);
    expect(d.statement).toBe("a known address returns OK");
    expect(d.clauses).toStrictEqual([]);
    expect(d.scope).toBe("the toy geocoder in this process: no network, no quota");
    expect(d.version).toStrictEqual({ kind: "range", text: ">= 1.2, <2" });
    expect(d.dependsOn).toStrictEqual([
      { id: "answers_are_stateless", statement: "the toy geocoder answers each address the same way every time" },
    ]);
  });

  it("a statement claim must reach the binding with its subject, control, faithful and wrong worlds by key", () => {
    const r = claimRecord(known);
    const faithful = claimRecord(known).faithful[0];
    expect(faithful?.id).toBe("faithful_geo");
    expect(claimData(known).claim).toStrictEqual({
      key: r.key,
      id: "known_address",
      interface: iface,
      control: { kind: "none" },
      faithful: [
        {
          key: faithful?.key,
          id: "faithful_geo",
          interface: iface,
          dependsOn: [
            { id: "answers_are_stateless", statement: "the toy geocoder answers each address the same way every time" },
          ],
        },
      ],
      form: {
        kind: "statement",
        failsIf: [{ kind: "standIn", world: { key: expect.any(Number), id: "always_zero_geo", interface: iface, dependsOn: [] } }],
      },
    });
  });

  it("a clauses claim must carry its clauses, needs once each, keyed wrong worlds and its control's key", () => {
    const d = claimData(both);
    expect(d.statement).toBeUndefined();
    expect(d.clauses).toStrictEqual([
      { name: "KNOWN", text: "a known address returns OK" },
      { name: "IMPOSSIBLE", text: "an impossible address returns ZERO_RESULTS" },
    ]);
    expect(d.scope).toBe("a toy subject in this test process: no real subject");
    expect(d.version).toStrictEqual({ kind: "exact", values: ["sha256:0a1b2c3d", "2001-02-03"] });
    expect(d.dependsOn).toStrictEqual([]);
    expect(d.claim.control).toStrictEqual({ kind: "claim", key: claimRecord(known).key, id: "known_address" });
    expect(d.claim.form).toStrictEqual({
      kind: "named",
      clauses: [
        {
          name: "KNOWN",
          needs: [],
          failsIf: [{ kind: "standIn", world: { key: expect.any(Number), id: "always_zero_geo", interface: iface, dependsOn: [] } }],
        },
        {
          name: "IMPOSSIBLE",
          needs: ["KNOWN"],
          failsIf: [{ kind: "perturbation", world: { key: expect.any(Number), id: "answers_ok", interface: iface, dependsOn: [] } }],
        },
      ],
    });
  });

  it("each declaration must get its own key", () => {
    const keys = [
      claimRecord(known).key,
      claimRecord(both).key,
      claimRecord(known).subject.key,
      ...claimRecord(both).faithful.map((f) => f.key),
    ];
    expect(new Set(keys).size).toBe(keys.length);
  });

  it("a claim naming another as its control must give the binding a neighbourhood the core accepts, with the control's run", () => {
    const n = neighbourhoodOf(both);
    expect(n.control).toStrictEqual(claimData(known).claim);
    expect(binding.validate(n)).toStrictEqual({ violations: [] });
    expect(binding.plan(n.claim, "real").map((r) => r.run)).toContainEqual({ kind: "control", control: "known_address" });
  });

  it("the public objects must carry their names, and an assumption its texts", () => {
    expect(both.name).toBe("both_addresses");
    expect(alwaysZero.name).toBe("always_zero_geo");
    expect(answersOk.name).toBe("answers_ok");
    expect(GEO.about).toBe("toy:geocoder");
    expect(stateless).toStrictEqual(
      expect.objectContaining({ name: "answers_are_stateless", about: "toy:geocoder", context: expect.stringContaining("a toy belief") }),
    );
  });
});
