// napi-rs ignores keys it doesn't know, so a misspelt key must never read
// as an absent optional field: every field that decides an outcome is
// required and tagged, and its misspelling is refused, naming the field.
// Each case's correct spelling is accepted and judged as it says (the control).
import { describe, expect, it } from "vitest";

import { type Binding, binding } from "../../src/native.js";

const GEO: Binding.Interface = { key: 1, about: "geo" };
const world = (key: number, id: string): Binding.World => ({ key, id, interface: GEO, dependsOn: [] });
const CLAIM: Binding.Claim = {
  key: 2,
  id: "c",
  interface: GEO,
  control: { kind: "none" },
  faithful: [world(10, "f")],
  form: { kind: "statement", failsIf: [{ kind: "standIn", world: world(11, "w") }] },
};
const CONTROL: Binding.Claim = { ...CLAIM, key: 3, id: "k" };
const WITH_CONTROL: Binding.Claim = { ...CLAIM, control: { kind: "claim", key: 3, id: "k" } };
const FAITHFUL: Binding.RunId = { kind: "faithful", world: "f" };
const OK: Binding.Dispose = { kind: "ok" };
const WRONG: Binding.Run = {
  run: { kind: "wrongWorld", world: "w" },
  result: { kind: "rows", events: [{ clause: "statement", outcome: { kind: "failed", cause: "no" } }], errors: [] },
  dispose: OK,
};
const UNREACHABLE: Binding.Run = {
  run: { kind: "unreachable", about: "geo" },
  result: { kind: "rows", events: [], errors: [{ kind: "threw", message: "x" }] },
  dispose: OK,
};
const rows = (outcome: unknown) => ({ kind: "rows", events: [{ clause: "statement", outcome }], errors: [] });

/** `object` with key `from` renamed `to`. */
const misspelt = (object: object, from: string, to: string): unknown =>
  Object.fromEntries(Object.entries(object).map(([k, v]) => [k === from ? to : k, v]));

/** Judges the claim's faithful run `faithful` beside a wrong world that failed and an unreachable stand-in that errored. */
const judgeFaithful = (faithful: unknown): Binding.Judged =>
  binding.judge({ claim: CLAIM }, "fast", [faithful as Binding.Run, WRONG, UNREACHABLE]);

describe("misspelt keys", () => {
  const noRow: Binding.Run = {
    run: FAITHFUL,
    result: { kind: "noRow", reason: { kind: "realFailed", message: "m" } },
    dispose: OK,
  };
  const failedEvent = { run: FAITHFUL, result: rows({ kind: "failed", cause: "no" }), dispose: OK };
  const disposeThrew: Binding.Run = { run: FAITHFUL, result: rows({ kind: "passed" }) as Binding.RunResult, dispose: { kind: "threw", message: "d" } };

  it("a run's result must be refused when misspelt", () => {
    expect(judgeFaithful(noRow).green).toBe(false);
    expect(() => judgeFaithful(misspelt(noRow, "result", "reslt"))).toThrow(/^Missing field `result`$/);
  });

  it("an event's outcome must be refused when misspelt", () => {
    expect(judgeFaithful(failedEvent).green).toBe(false);
    const event = misspelt({ clause: "statement", outcome: { kind: "failed", cause: "no" } }, "outcome", "outcom");
    expect(() => judgeFaithful({ ...failedEvent, result: { kind: "rows", events: [event], errors: [] } })).toThrow(
      /^Missing field `outcome` on RunResult\.events on Run\.result$/,
    );
  });

  it("an event outcome's kind must be refused when misspelt", () => {
    expect(() => judgeFaithful({ ...failedEvent, result: rows({ kind: "pased" }) })).toThrow(
      /^Unknown variant `pased` on Event\.outcome on RunResult\.events on Run\.result$/,
    );
  });

  it("a run's dispose must be refused when misspelt", () => {
    expect(judgeFaithful(disposeThrew).green).toBe(false);
    expect(() => judgeFaithful(misspelt(disposeThrew, "dispose", "dispos"))).toThrow(/^Missing field `dispose`$/);
  });

  it("a claim's control must be refused when misspelt", () => {
    expect(binding.plan(WITH_CONTROL, "real")[0]).toStrictEqual({ run: { kind: "control", control: "k" }, name: "control k" });
    expect(() => binding.plan(misspelt(WITH_CONTROL, "control", "contrl") as Binding.Claim, "real")).toThrow(
      /^Missing field `control`$/,
    );
  });

  it("a neighbourhood's control must be refused when misspelt, since the claim names one", () => {
    expect(binding.validate({ claim: WITH_CONTROL, control: CONTROL }).violations).toStrictEqual([]);
    expect(() =>
      binding.validate(misspelt({ claim: WITH_CONTROL, control: CONTROL }, "control", "contrl") as Binding.Neighbourhood),
    ).toThrow(/^nmax: claim c names control k \(key 3\), but the neighbourhood has no control$/);
  });

  it("a neighbourhood's control must agree with the one the claim names", () => {
    expect(() => binding.validate({ claim: WITH_CONTROL, control: { ...CONTROL, key: 4 } })).toThrow(
      /^nmax: claim c names control k \(key 3\), but the neighbourhood's control is k \(key 4\)$/,
    );
    expect(() => binding.validate({ claim: CLAIM, control: CONTROL })).toThrow(
      /^nmax: claim c has no control, but the neighbourhood gives control k \(key 3\)$/,
    );
  });
});
