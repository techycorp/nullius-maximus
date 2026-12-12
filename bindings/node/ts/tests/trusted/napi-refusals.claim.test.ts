// Claim:    napi-rs, converting JS objects into the binding's arguments
//           (of `judge`, `plan`, `judgeReal` and `redText`), (missing) refuses each
//           argument below, in which a required field is absent and a
//           misspelling of it present, throwing an `Error` whose message is
//           exactly the case's text: a run's `result` "Missing field
//           `result`", its `dispose` "Missing field `dispose`", its result's
//           `kind` "Missing field `kind` on Run.result", its result's `errors`
//           "Missing field `errors` on Run.result", an event's `outcome`
//           "Missing field `outcome` on RunResult.events on Run.result", an
//           outcome's `kind` "Missing field `kind` on Event.outcome on
//           RunResult.events on Run.result"; a claim's `control` "Missing
//           field `control`" through `plan` and "Missing field `control` on
//           Neighbourhood.claim" through `judge`, its `faithful` "Missing
//           field `faithful`", its form's `failsIf` "Missing field `failsIf`
//           on Claim.form"; (variant) refuses an event outcome's `kind`
//           `pased`, throwing an `Error` whose message is exactly "Unknown
//           variant `pased` on Event.outcome on RunResult.events on
//           Run.result"; (string enum) refuses a declaration reference's
//           `kind` `subjct` (a string enum, `DeclKind`) through
//           `checkStandIn`, throwing an `Error` whose message is exactly
//           "value `\"subjct\"` does not match any variant of enum `DeclKind`
//           on Ref.kind on StandInDeclaration.subject"; (extra) accepts a
//           `Run` and its `RunResult` carrying keys they don't declare.
//           The version check's inputs (Decision 43, V4): (missing) through
//           `judgeReal`, a `VersionInput`'s `declared` "Missing field
//           `declared`" and `probe` "Missing field `probe`", an answered
//           probe's `answer` "Missing field `answer` on VersionInput.probe", a
//           failed probe's `message` "Missing field `message` on
//           VersionInput.probe"; through `redText`, a `FailureText`'s `text`
//           "Missing field `text`" and `versionField` "Missing field
//           `versionField`", an observed version field's `text` "Missing
//           field `text` on FailureText.versionField"; (variant) a probe's
//           `kind` `answred` "Unknown variant `answred` on VersionInput.probe"
//           and a version field's `kind` `observd` "Unknown variant `observd`
//           on FailureText.versionField".
// Scope:    real use: the shipped addon's `judge`, `plan`, `judgeReal` and
//           `redText`, Node 26.13.0
//           on darwin-arm64 (macOS 15), and linux-x64 and linux-arm64
//           (ubuntu-24.04, glibc 2.39) on a green CI run, reds seen on
//           darwin-arm64 (Q110 a), vitest 5.1.0's `forks` pool, napi 3.17.0,
//           napi-derive 3.8.0 (napi-derive-backend 9.0.0). (missing) covers
//           the fields listed only; the rule for every non-`Option` field is
//           a source claim (the plan's "As built: T2"). (extra) is tested on
//           `Run` and `RunResult` only.
// Relied on by: bindings/node/src/dto.rs's fail-closed design for the
//           fields listed (required and tagged, so a misspelt key is
//           refused, never read as absent; the version check's inputs never
//           read as "no probe" or "declared"), and the refusal texts
//           ts/tests/integration/misspelt-keys.test.ts asserts; the T3
//           declaration objects (`SubjectDeclaration`, `StandInDeclaration`,
//           `PerturbationDeclaration`, `ClaimDeclaration`,
//           `AssumptionDeclaration` and their tagged `Text`, `Callable`,
//           `Options`, `Refs`, `Ref`, `ClausesValue`, `NeedsValue`,
//           `FailsIfValue`, `ControlValue`, `VersionValue`), built by
//           ts/src/shape.ts, whose every field is required and tagged the
//           same way (missing fields: the source claim), and whose `Ref.kind`
//           is a string enum (string enum: tested here), so a kind the
//           binding doesn't know is refused, never read as a subject;
//           (extra) is why that design is needed, and the misspelt objects
//           carry it.
// Fails if: each a napi-rs other than this one's conversion (reachable by a
//           napi or napi-derive update), stood in for by a wrapper around the
//           real `judge` and `plan`: (missing) each listed field, absent, read
//           as a default (`result` empty rows, `dispose` ok, a `kind` its
//           first variant, `errors`, `faithful` and `failsIf` empty, `outcome`
//           passed, `control` none), so the call returns; the refusal worded
//           otherwise (no backticks, no enclosing path); a non-Error thrown.
//           (variant) an unknown `kind`, or an absent one, read as the first
//           variant (`passed`), so the call returns; the refusal without its
//           enclosing path. (string enum) an unknown value read as the
//           enum's first variant (`subject`), so the check returns its
//           (empty) refusals. (extra) a key the struct
//           doesn't declare refused ("Unknown field"). Each fails its own
//           case's assertion: "returned", another text, or "threw a
//           non-Error". Considered, not modelled: napi-rs throwing a subclass
//           of Error (still an Error; nothing relies on the class).
// Control:  in each case, the same call with the field spelt right returns;
//           the well-formed run has no `at` and no `site`.
// Seen red (2026-12-08), each world above on its own case's assertion;
//           green on the real addon in the same session: the plan's "As
//           built: T2". The version check's inputs: the plan
//           the archive's green-block-and-version-probe plan, "As
//           built: V4" (each field made optional, each enum given a
//           catch-all, in a build of the DTO).
//           (string enum), T3 review: against a wrapper around the real
//           `checkStandIn` reading the unknown kind as `subject`, the case
//           failed on "returned"; green on the real addon.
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
const EVENT = { clause: "statement", outcome: { kind: "passed" } };
const makeFaithful = (events: readonly unknown[]) => ({
  run: { kind: "faithful", world: "f" },
  result: { kind: "rows", events, errors: [] },
  dispose: OK,
});
const PASSED = makeFaithful([EVENT]);

/** Judges `claim` on the faithful run `faithful`, a wrong world that failed and an unreachable stand-in that errored. */
const judgeFaithful = (faithful: unknown, claim: unknown = CLAIM): Binding.Judged =>
  binding.judge({ claim: claim as Binding.Claim }, "fast", [faithful as Binding.Run, WRONG, UNREACHABLE]);
const planOf = (claim: unknown): Binding.PlannedRun[] => binding.plan(claim as Binding.Claim, "real");

/** The thrown Error's message, "returned", or what else was thrown. */
const refusal = (call: () => unknown): string => {
  try {
    call();
  } catch (e) {
    return e instanceof Error ? e.message : `threw a non-Error: ${String(e)}`;
  }
  return "returned";
};

const DECLARED: Binding.DeclaredVersion = { kind: "range", text: ">=1" };
const ANSWERED = { kind: "answered", answer: "1.2" };
const FAILED = { kind: "failed", message: "no such file" };
const REAL_RUN: Binding.Run = {
  run: { kind: "real" },
  result: { kind: "rows", events: [EVENT as Binding.Event], errors: [] },
  dispose: OK,
};
const MADE: Binding.RealValue = { kind: "made", dispose: OK };

/** Judges `CLAIM`'s real tier with the version input `version`. */
const judgeRealWith = (version: unknown): Binding.Judged =>
  binding.judgeReal({ claim: CLAIM }, MADE, [REAL_RUN], version as Binding.VersionInput);
const HEADER: Binding.Header = { stated: { kind: "statement", statement: "s" }, scope: "x", version: DECLARED, dependsOn: [] };
const OBSERVED = { kind: "observed", text: ">=1 (geo is 1.2)" };
const redTextWith = (failure: unknown): string => binding.redText(HEADER, failure as Binding.FailureText);

/** `object` with key `from` renamed `to`. */
const misspelt = (object: object, from: string, to: string): unknown =>
  Object.fromEntries(Object.entries(object).map(([k, v]) => [k === from ? to : k, v]));

const MISSING = [
  {
    field: "a run's result",
    accept: () => judgeFaithful(PASSED),
    refuse: () => judgeFaithful(misspelt(PASSED, "result", "reslt")),
    text: "Missing field `result`",
  },
  {
    field: "a run's dispose",
    accept: () => judgeFaithful(PASSED),
    refuse: () => judgeFaithful(misspelt(PASSED, "dispose", "dispos")),
    text: "Missing field `dispose`",
  },
  {
    field: "a run result's kind",
    accept: () => judgeFaithful(PASSED),
    refuse: () => judgeFaithful({ ...PASSED, result: misspelt(PASSED.result, "kind", "knd") }),
    text: "Missing field `kind` on Run.result",
  },
  {
    field: "a run result's errors",
    accept: () => judgeFaithful(PASSED),
    refuse: () => judgeFaithful({ ...PASSED, result: misspelt(PASSED.result, "errors", "erors") }),
    text: "Missing field `errors` on Run.result",
  },
  {
    field: "an event's outcome",
    accept: () => judgeFaithful(PASSED),
    refuse: () => judgeFaithful(makeFaithful([misspelt(EVENT, "outcome", "outcom")])),
    text: "Missing field `outcome` on RunResult.events on Run.result",
  },
  {
    field: "an outcome's kind",
    accept: () => judgeFaithful(PASSED),
    refuse: () => judgeFaithful(makeFaithful([{ ...EVENT, outcome: { knd: "passed" } }])),
    text: "Missing field `kind` on Event.outcome on RunResult.events on Run.result",
  },
  {
    field: "a claim's control, through plan",
    accept: () => planOf(CLAIM),
    refuse: () => planOf(misspelt(CLAIM, "control", "contrl")),
    text: "Missing field `control`",
  },
  {
    field: "a claim's control, through judge",
    accept: () => judgeFaithful(PASSED),
    refuse: () => judgeFaithful(PASSED, misspelt(CLAIM, "control", "contrl")),
    text: "Missing field `control` on Neighbourhood.claim",
  },
  {
    field: "a claim's faithful",
    accept: () => planOf(CLAIM),
    refuse: () => planOf(misspelt(CLAIM, "faithful", "faithfull")),
    text: "Missing field `faithful`",
  },
  {
    field: "a claim form's failsIf",
    accept: () => planOf(CLAIM),
    refuse: () => planOf({ ...CLAIM, form: misspelt(CLAIM.form, "failsIf", "failIf") }),
    text: "Missing field `failsIf` on Claim.form",
  },
  {
    field: "a version input's declared",
    accept: () => judgeRealWith({ declared: DECLARED, probe: ANSWERED }),
    refuse: () => judgeRealWith({ declard: DECLARED, probe: ANSWERED }),
    text: "Missing field `declared`",
  },
  {
    field: "a version input's probe",
    accept: () => judgeRealWith({ declared: DECLARED, probe: ANSWERED }),
    refuse: () => judgeRealWith({ declared: DECLARED, prob: ANSWERED }),
    text: "Missing field `probe`",
  },
  {
    field: "an answered probe's answer",
    accept: () => judgeRealWith({ declared: DECLARED, probe: ANSWERED }),
    refuse: () => judgeRealWith({ declared: DECLARED, probe: misspelt(ANSWERED, "answer", "anser") }),
    text: "Missing field `answer` on VersionInput.probe",
  },
  {
    field: "a failed probe's message",
    accept: () => judgeRealWith({ declared: DECLARED, probe: FAILED }),
    refuse: () => judgeRealWith({ declared: DECLARED, probe: misspelt(FAILED, "message", "mesage") }),
    text: "Missing field `message` on VersionInput.probe",
  },
  {
    field: "a failure text's text",
    accept: () => redTextWith({ text: "t", versionField: OBSERVED }),
    refuse: () => redTextWith({ txt: "t", versionField: OBSERVED }),
    text: "Missing field `text`",
  },
  {
    field: "a failure text's versionField",
    accept: () => redTextWith({ text: "t", versionField: OBSERVED }),
    refuse: () => redTextWith({ text: "t", versionFeld: OBSERVED }),
    text: "Missing field `versionField`",
  },
  {
    field: "an observed version field's text",
    accept: () => redTextWith({ text: "t", versionField: OBSERVED }),
    refuse: () => redTextWith({ text: "t", versionField: misspelt(OBSERVED, "text", "txt") }),
    text: "Missing field `text` on FailureText.versionField",
  },
];

const VARIANTS = [
  {
    field: "a probe's kind",
    accept: () => judgeRealWith({ declared: DECLARED, probe: ANSWERED }),
    refuse: () => judgeRealWith({ declared: DECLARED, probe: { ...ANSWERED, kind: "answred" } }),
    text: "Unknown variant `answred` on VersionInput.probe",
  },
  {
    field: "a version field's kind",
    accept: () => redTextWith({ text: "t", versionField: OBSERVED }),
    refuse: () => redTextWith({ text: "t", versionField: { ...OBSERVED, kind: "observd" } }),
    text: "Unknown variant `observd` on FailureText.versionField",
  },
];

describe("napi-rs converting a JS object into a #[napi(object)] argument", () => {
  it.each(MISSING)("napi-rs must refuse $field when absent with an Error naming it exactly", ({ accept, refuse, text }) => {
    expect(refusal(accept)).toBe("returned");
    expect(refusal(refuse)).toBe(text);
  });

  it("napi-rs must refuse a kind naming no variant with an Error naming it exactly", () => {
    expect(judgeFaithful(PASSED).green).toBe(true);
    expect(refusal(() => judgeFaithful(makeFaithful([{ ...EVENT, outcome: { kind: "pased" } }])))).toBe(
      "Unknown variant `pased` on Event.outcome on RunResult.events on Run.result",
    );
  });

  it.each(VARIANTS)("napi-rs must refuse $field naming no variant with an Error naming it exactly", ({ accept, refuse, text }) => {
    expect(refusal(accept)).toBe("returned");
    expect(refusal(refuse)).toBe(text);
  });

  it("napi-rs must refuse a string enum's value naming no variant with an Error naming it exactly", () => {
    const standIn = (kind: string): Binding.StandInDeclaration => ({
      subject: { kind: kind as Binding.DeclKind, label: "geo" },
      name: { kind: "given", text: "f" },
      factory: { kind: "function" },
      options: { kind: "absent" },
      dependsOn: { kind: "absent" },
    });
    expect(refusal(() => binding.checkStandIn(standIn("subject")))).toBe("returned");
    expect(refusal(() => binding.checkStandIn(standIn("subjct")))).toBe(
      'value `"subjct"` does not match any variant of enum `DeclKind` on Ref.kind on StandInDeclaration.subject',
    );
  });

  it("napi-rs must accept a run carrying keys it doesn't declare", () => {
    expect(judgeFaithful(PASSED).green).toBe(true);
    const extra = { ...PASSED, failed: true, result: { ...PASSED.result, failed: true } };
    expect(refusal(() => judgeFaithful(extra))).toBe("returned");
  });
});
