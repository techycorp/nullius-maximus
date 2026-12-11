// The real tier's scheduling through the binding (`realSkip`, `judgeReal`):
// the core's `real_tier` decides what a failed control skips, what a failed
// `real()` leaves, and which rows the real value's dispose spoils; the JS
// runner only asks (the archive's ts-wrapper plan, "As built: T1c").
import { describe, expect, it } from "vitest";

import { type Binding, binding } from "../../src/native.js";

const GEO: Binding.Interface = { key: 1, about: "geo" };
const world = (key: number, id: string): Binding.World => ({ key, id, interface: GEO, dependsOn: [] });

const CONTROL: Binding.Claim = {
  key: 3,
  id: "ctl_k",
  interface: GEO,
  control: { kind: "none" },
  faithful: [world(10, "f")],
  form: { kind: "statement", failsIf: [{ kind: "standIn", world: world(11, "w") }] },
};

/** No faithful stand-in: its stand-in runs in process; a perturbation; the control above. */
const CLAIM: Binding.Claim = {
  key: 2,
  id: "geo_c",
  interface: GEO,
  control: { kind: "claim", key: 3, id: "ctl_k" },
  faithful: [],
  form: {
    kind: "statement",
    failsIf: [
      { kind: "perturbation", world: world(12, "p") },
      { kind: "standIn", world: world(11, "w") },
    ],
  },
};
const N: Binding.Neighbourhood = { claim: CLAIM, control: CONTROL };
/** A claim whose subject has no version probe, versioned `any`: no check, no note. */
const NO_PROBE: Binding.VersionInput = { declared: { kind: "any" }, probe: { kind: "noProbe" } };

const CTL: Binding.RunId = { kind: "control", control: "ctl_k" };
const REAL: Binding.RunId = { kind: "real" };
const PERT: Binding.RunId = { kind: "perturbation", perturbation: "p" };
const PROC: Binding.RunId = { kind: "inProcess", world: "w" };

const outcome = (ok: boolean): Binding.EventOutcome => (ok ? { kind: "passed" } : { kind: "failed", cause: "no" });
const ran = (run: Binding.RunId, ok: boolean): Binding.Run => ({
  run,
  result: { kind: "rows", events: [{ clause: "statement", outcome: outcome(ok) }], errors: [] },
  dispose: { kind: "ok" },
});
const errored = (run: Binding.RunId): Binding.Run => ({
  run,
  result: { kind: "rows", events: [], errors: [{ kind: "threw", message: "m" }] },
  dispose: { kind: "ok" },
});
const noRow = (run: Binding.RunId): Binding.Run => ({
  run,
  result: { kind: "noRow", reason: { kind: "factoryFailed", message: "m" } },
  dispose: { kind: "ok" },
});
const MADE: Binding.RealValue = { kind: "made", dispose: { kind: "ok" } };
const GREEN_RUNS = [ran(CTL, true), ran(REAL, true), ran(PERT, false), ran(PROC, false)];

const reasons = (j: Binding.Judged): string[] => (j.failure ?? "").split("\n").slice(1);

describe("the real tier's scheduling through the binding", () => {
  it("plan must give the control, the real run, the perturbation, then the in-process run", () => {
    expect(binding.plan(CLAIM, "real").map((p) => p.run)).toStrictEqual([CTL, REAL, PERT, PROC]);
  });

  it.each([
    { name: "failed", control: ran(CTL, false) },
    { name: "errored", control: errored(CTL) },
    { name: "left no row", control: noRow(CTL) },
  ])("realSkip must skip the real run after a control that $name", ({ control }) => {
    expect(binding.realSkip(N, REAL, [control])).toStrictEqual({ kind: "skip", reason: { kind: "skippedControlFailed" } });
    expect(binding.realSkip(N, PERT, [control, { ...ran(REAL, true), result: { kind: "noRow", reason: { kind: "skippedControlFailed" } } }])).toStrictEqual({ kind: "run" });
  });

  it("realSkip must run the real run after a passing control", () => {
    expect(binding.realSkip(N, REAL, [ran(CTL, true)])).toStrictEqual({ kind: "run" });
    expect(binding.realSkip(N, CTL, [])).toStrictEqual({ kind: "run" });
  });

  it("judgeReal must be green on runs that give what each needs", () => {
    const j = binding.judgeReal(N, MADE, GREEN_RUNS, NO_PROBE);
    expect(j.failure).toBeUndefined();
    expect(j.green).toBe(true);
    expect(j.fastTierNotes).toStrictEqual([]);
  });

  it("judgeReal must give the control and the real run real()'s cause and place, and skip the others", () => {
    const j = binding.judgeReal(N, { kind: "failed", message: "offline", at: "a.test.ts:4:9" }, [], NO_PROBE);
    expect(j.green).toBe(false);
    expect(reasons(j)).toStrictEqual([
      "  control ctl_k: needs a pass, didn't run (real() failed: offline) at a.test.ts:4:9",
      "  the real system: needs a pass, didn't run (real() failed: offline) at a.test.ts:4:9",
      "  perturbation p in the claim's process: needs an assertion failure, didn't run (skipped: real() made no value)",
      "  wrong-world stand-in w in the claim's process: needs an assertion failure, didn't run (skipped: real() made no value)",
    ]);
    expect(j.block).toContain("  the real system: didn't run at a.test.ts:4:9");
    expect(j.block).not.toContain("perturbation p in the claim's process: didn't run at");
  });

  it("judgeReal must refuse runs given with a real() that failed", () => {
    expect(() => binding.judgeReal(N, { kind: "failed", message: "offline" }, GREEN_RUNS, NO_PROBE)).toThrow(
      "nmax: 4 runs given for a real tier whose real() failed; no run happens without the real value",
    );
  });

  it("judgeReal must spoil only the control and real rows when the real value's dispose threw", () => {
    const j = binding.judgeReal(N, { kind: "made", dispose: { kind: "threw", message: "d" }, at: "a.test.ts:7:3" }, GREEN_RUNS, NO_PROBE);
    expect(j.green).toBe(false);
    expect(reasons(j)).toStrictEqual([
      "  control ctl_k: needs a pass, didn't run (dispose threw: d) at a.test.ts:7:3",
      "  the real system: needs a pass, didn't run (dispose threw: d) at a.test.ts:7:3",
    ]);
    expect(j.block).toContain("  control ctl_k: didn't run at a.test.ts:7:3");
  });
});

describe("judgeReal's version check", () => {
  const PIN: Binding.DeclaredVersion = { kind: "range", text: "=2.1.339" };

  it("judgeReal must join a red check with green evidence: red, the version note, the observed field", () => {
    const j = binding.judgeReal(N, MADE, GREEN_RUNS, { declared: PIN, probe: { kind: "answered", answer: "2.1.340" } });
    expect(j.green).toBe(false);
    expect(j.failure).toBe(
      "the version check failed:\n  geo is 2.1.340, the claim says =2.1.339: read the changelog, then update the claim's version",
    );
    expect(j.versionNote).toBe("nmax: geo_c: version: geo is 2.1.340, the claim says =2.1.339: read the changelog, then update the claim's version");
    expect(j.versionField).toStrictEqual({ kind: "observed", text: "=2.1.339 (geo is 2.1.340)" });
  });

  it("judgeReal must be green with the note and the declared field when the probe's answer is in the range", () => {
    const j = binding.judgeReal(N, MADE, GREEN_RUNS, { declared: PIN, probe: { kind: "answered", answer: "2.1.339" } });
    expect(j.green).toBe(true);
    expect(j.versionNote).toBe("nmax: geo_c: version: geo is 2.1.339; the claim says =2.1.339");
    expect(j.versionField).toStrictEqual({ kind: "declared" });
  });

  it("judgeReal must annotate a failed real() as not probed when the subject has a probe", () => {
    const j = binding.judgeReal(N, { kind: "failed", message: "offline" }, [], { declared: PIN, probe: { kind: "notRun" } });
    expect(j.green).toBe(false);
    expect(j.versionNote).toBeUndefined();
    expect(j.versionField).toStrictEqual({ kind: "observed", text: "=2.1.339 (not probed: real() failed)" });
  });

  it("judgeReal must refuse a probe that ran when real() failed, and one not run when real() made a value", () => {
    expect(binding.judgeReal(N, MADE, GREEN_RUNS, { declared: PIN, probe: { kind: "answered", answer: "2.1.339" } }).green).toBe(true);
    expect(() =>
      binding.judgeReal(N, { kind: "failed", message: "offline" }, [], { declared: PIN, probe: { kind: "answered", answer: "2.1.339" } }),
    ).toThrow("nmax: a version probe that ran for a real tier whose real() failed; it runs only on the real value");
    expect(() => binding.judgeReal(N, MADE, GREEN_RUNS, { declared: PIN, probe: { kind: "notRun" } })).toThrow(
      "nmax: a version probe not run for a real tier whose real() made a value",
    );
  });
});

// A call with two faults names the key first: the binding reads its input's
// keys before the core judges anything (PY2's order).
describe("a key that isn't an integer, beside another fault", () => {
  const KEY_REFUSAL = "nmax: a key must be an integer from 0 to 4294967295, not 0.5";
  const FAILED: Binding.RealValue = { kind: "failed", message: "offline" };
  const PROBED: Binding.VersionInput = { declared: { kind: "any" }, probe: { kind: "answered", answer: "1.0.0" } };
  const ROW: Binding.RealRow = { claim: "geo_c", clause: "statement", outcome: "pass" };
  const TWICE: Binding.RunTable = { standIn: [], unreachable: [], real: [ROW, ROW], ctl: [], proc: [] };

  it("judgeReal must refuse the key before a probe that ran when real() failed", () => {
    expect(() => binding.judgeReal(N, FAILED, [], PROBED)).toThrow(
      "nmax: a version probe that ran for a real tier whose real() failed; it runs only on the real value",
    );
    expect(() => binding.judgeReal({ claim: { ...CLAIM, key: 0.5 }, control: CONTROL }, FAILED, [], PROBED)).toThrow(
      new RegExp(`^${KEY_REFUSAL.replace(".", "\\.")}$`),
    );
  });

  it("verdictTable must refuse the key before a row given twice", () => {
    expect(() => binding.verdictTable(TWICE, { kind: "declared", claim: CLAIM }, "real")).toThrow(
      "nmax: run table: real row claim geo_c, clause statement given twice",
    );
    expect(() => binding.verdictTable(TWICE, { kind: "declared", claim: { ...CLAIM, key: 0.5 } }, "real")).toThrow(
      new RegExp(`^${KEY_REFUSAL.replace(".", "\\.")}$`),
    );
  });
});
