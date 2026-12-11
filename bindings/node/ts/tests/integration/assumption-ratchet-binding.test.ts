// The binding's assumption report and ratchet calls (the plan's "What
// crosses the binding"): the core's texts, worded for TypeScript.
import { describe, expect, it } from "vitest";

import { binding } from "../../src/native.js";

describe("assumptionReport", () => {
  it("assumptionReport must give the core's report, every field named, saying it is no check", () => {
    expect(
      binding.assumptionReport(
        "npm:vitest",
        "the addon loads under vitest's threads pool",
        "napi-rs registers the module per environment\nseen 2026-12-08",
      ),
    ).toBe(`nmax: assumption (a report, not a check)
  about:     npm:vitest
  statement: the addon loads under vitest's threads pool
  context:   napi-rs registers the module per environment
             seen 2026-12-08`);
  });
});

describe("ratchetCount", () => {
  it("ratchetCount must count the names ending ' > nmax_assumption', every name it is given", () => {
    expect(
      binding.ratchetCount([
        "quota > nmax_assumption",
        "quota > nmax_assumption",
        "c > nmax_fast",
        "decoy > nmax_assumption_not",
        "quota::nmax_assumption",
      ]),
    ).toStrictEqual({ kind: "counted", count: 2 });
    expect(binding.ratchetCount(["c > nmax_fast"])).toStrictEqual({ kind: "counted", count: 0 });
  });

  it("ratchetCount must refuse a listing with no test, naming vitest", () => {
    expect(binding.ratchetCount([])).toStrictEqual({ kind: "refused", message: "vitest listed no test at all" });
  });
});

describe("ratchetJudge", () => {
  it("ratchetJudge must pass an equal count with its ok line, a missing file counting zero", () => {
    expect(binding.ratchetJudge(2, "nmax-assumptions", "2\n")).toStrictEqual({ kind: "ok", line: "ok (2 assumptions)" });
    expect(binding.ratchetJudge(1, "nmax-assumptions", " 1 \n\n")).toStrictEqual({ kind: "ok", line: "ok (1 assumption)" });
    expect(binding.ratchetJudge(0, "nmax-assumptions", null)).toStrictEqual({ kind: "ok", line: "ok (0 assumptions)" });
  });

  it("ratchetJudge must refuse a different count naming both, and a file that isn't one number", () => {
    expect(binding.ratchetJudge(2, "nmax-assumptions", "1\n")).toStrictEqual({
      kind: "refused",
      message:
        "2 assumptions declared, nmax-assumptions says 1: set it to 2 in this change (each assumption added raises it, each removed lowers it)",
    });
    expect(binding.ratchetJudge(2, "count", undefined)).toStrictEqual({
      kind: "refused",
      message: "2 assumptions declared, count says 0: set it to 2 in this change (each assumption added raises it, each removed lowers it)",
    });
    expect(binding.ratchetJudge(2, "nmax-assumptions", "2 2\n")).toStrictEqual({
      kind: "refused",
      message: 'nmax-assumptions must hold one number, not "2 2"',
    });
  });
});
