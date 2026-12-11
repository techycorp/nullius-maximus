// `judge` over runs as the runner records them: events, errors by kind or
// JS text, no row by kind, and the value's dispose throwing, all worded
// with TypeScript's vocabulary by the core.
import { describe, expect, it } from "vitest";

import { type Binding, binding } from "../../src/native.js";

const GEO: Binding.Interface = { key: 1, about: "geo" };
const world = (key: number, id: string, dependsOn: Binding.Dependency[] = []): Binding.World => ({
  key,
  id,
  interface: GEO,
  dependsOn,
});

const statementClaim = (failsIf: Binding.WrongWorld[], faithful = world(10, "f")): Binding.Claim => ({
  key: 2,
  id: "geo_c",
  interface: GEO,
  control: { kind: "none" },
  faithful: [faithful],
  form: { kind: "statement", failsIf },
});
const CLAIM = statementClaim([{ kind: "standIn", world: world(11, "w") }]);

const rows = (events: Binding.Event[], errors: Binding.Errored[] = []): Binding.RunResult => ({
  kind: "rows",
  events,
  errors,
});
const noRow = (reason: Binding.NoRow): Binding.RunResult => ({ kind: "noRow", reason });
const makeRun = (run: Binding.RunId, result: Binding.RunResult, overrides: Partial<Binding.Run> = {}): Binding.Run => ({
  run,
  result,
  dispose: { kind: "ok" },
  ...overrides,
});
const passed = (site: string): Binding.Event => ({ clause: "statement", site, outcome: { kind: "passed" } });
const FAITHFUL: Binding.RunId = { kind: "faithful", world: "f" };
const WRONG_FAILED = makeRun(
  { kind: "wrongWorld", world: "w" },
  rows([{ clause: "statement", outcome: { kind: "failed", cause: "no" } }]),
);
const UNREACHABLE = makeRun({ kind: "unreachable", about: "geo" }, rows([], [{ kind: "threw", message: "down" }]), {
  at: "a.test.ts:9:5",
});
const THREW: Binding.Errored = { kind: "threw", message: "m" };

describe("judge", () => {
  it("judge must give the reasons, the block of runs and the site note for a wrong world that passed", () => {
    const j = binding.judge({ claim: CLAIM }, "fast", [
      makeRun(FAITHFUL, rows([passed("a.test.ts:3")])),
      makeRun({ kind: "wrongWorld", world: "w" }, rows([passed("a.test.ts:3")])),
      UNREACHABLE,
    ]);
    expect(j.green).toBe(false);
    expect(j.failure).toBe("the claim's evidence doesn't hold:\n  wrong-world stand-in w: needs an assertion failure, got a pass");
    expect(j.block).toBe(
      [
        "nmax: geo_c: runs",
        "  faithful stand-in f: a pass",
        "  wrong-world stand-in w: a pass",
        "  unreachable stand-in of geo: an error at a.test.ts:9:5",
        "    threw: down",
      ].join("\n"),
    );
    expect(j.siteNotes).toStrictEqual(["nmax: geo_c: the assertion at a.test.ts:3 failed in no wrong world of this tier"]);
    expect(j.fastTierNotes).toStrictEqual([]);
  });

  it("judge must print a stand-in's dependencies under its run", () => {
    const stateless: Binding.Dependency = { id: "answers_are_stateless", statement: "the geocoder keeps no state" };
    const claim = statementClaim([{ kind: "standIn", world: world(11, "w") }], world(10, "f", [stateless]));
    const j = binding.judge({ claim }, "fast", [makeRun(FAITHFUL, rows([passed("a.test.ts:3")])), WRONG_FAILED, UNREACHABLE]);
    expect(j.green).toBe(true);
    expect(j.block.split("\n").slice(0, 3)).toStrictEqual([
      "nmax: geo_c: runs",
      "  faithful stand-in f: a pass",
      "    depends on assumption answers_are_stateless: the geocoder keeps no state",
    ]);
  });

  it("judge must give green and the fast tier's note for a claim whose only wrong world is a perturbation", () => {
    const claim = statementClaim([{ kind: "perturbation", world: world(12, "p") }]);
    const j = binding.judge({ claim }, "fast", [makeRun(FAITHFUL, rows([passed("a.test.ts:3")])), UNREACHABLE]);
    expect(j.green).toBe(true);
    expect(j.failure).toBeUndefined();
    expect(j.fastTierNotes).toStrictEqual(["nmax: geo_c: wrong world only in the real tier"]);
  });

  it.each<{ name: string; result: Binding.RunResult; dispose?: Binding.Dispose; reason: string }>([
    { name: "threw", result: rows([], [THREW]), reason: "got an error (threw: m)" },
    {
      name: "unnamedAsserting",
      result: rows([], [{ kind: "unnamedAsserting" }]),
      reason: "got an error (an unnamed t.asserting in a claim with clauses: name its clause with t.clause)",
    },
    {
      name: "otherClaimsClause",
      result: rows([], [{ kind: "otherClaimsClause", clause: "K", of: "x", runOf: "geo_c" }]),
      reason: "got an error (t.clause(K) of claim x ran in a run of claim geo_c)",
    },
    {
      name: "undeclaredClause",
      result: rows([], [{ kind: "undeclaredClause", claim: "geo_c", clause: "K" }]),
      reason: "got an error (claim geo_c declares no clause K)",
    },
    {
      name: "nestedClause",
      result: rows([], [{ kind: "nestedClause", clause: "K" }]),
      reason: "got an error (t.clause(K) inside another t.clause: each assertion is one clause's)",
    },
    {
      name: "a JS cause, after another error",
      result: rows([], [THREW, { kind: "cause", text: "a JS text" }]),
      reason: "got an error (threw: m; a JS text)",
    },
    { name: "realFailed", result: noRow({ kind: "realFailed", message: "m" }), reason: "didn't run (real() failed: m)" },
    {
      name: "factoryFailed",
      result: noRow({ kind: "factoryFailed", message: "m" }),
      reason: "didn't run (factory failed: m)",
    },
    {
      name: "factoryEnded",
      result: noRow({ kind: "factoryEnded", message: "m" }),
      reason: "didn't run (factory threw: m)",
    },
    { name: "skippedNoValue", result: noRow({ kind: "skippedNoValue" }), reason: "didn't run (skipped: real() made no value)" },
    {
      name: "skippedControlFailed",
      result: noRow({ kind: "skippedControlFailed" }),
      reason: "didn't run (skipped: the control failed)",
    },
    {
      name: "dispose threw after a pass",
      result: rows([passed("a.test.ts:3")]),
      dispose: { kind: "threw", message: "d" },
      reason: "didn't run (dispose threw: d)",
    },
    {
      name: "dispose threw after an error",
      result: rows([], [THREW]),
      dispose: { kind: "threw", message: "d" },
      reason: "didn't run (threw: m; then dispose threw: d)",
    },
    {
      name: "dispose threw after no row",
      result: noRow({ kind: "factoryFailed", message: "m" }),
      dispose: { kind: "threw", message: "d" },
      reason: "didn't run (factory failed: m; then dispose threw: d)",
    },
  ])("judge must word $name with the core's text", ({ result, dispose, reason }) => {
    const j = binding.judge({ claim: CLAIM }, "fast", [
      makeRun(FAITHFUL, result, dispose === undefined ? {} : { dispose }),
      WRONG_FAILED,
      UNREACHABLE,
    ]);
    expect(j.failure).toBe(`the claim's evidence doesn't hold:\n  faithful stand-in f: needs a pass, ${reason}`);
  });
});
