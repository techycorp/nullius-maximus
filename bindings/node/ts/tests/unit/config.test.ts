// `NMAX_REAL` (writer's call 3): unset, "" or "1"; anything else is refused
// when the claims are collected. NMAX_GUARD_REPORT: the path the guard's
// reporter writes to, refused outside a guarded run. A bin's child
// environment: ours plus its own variables.
import { describe, expect, it, onTestFinished, vi } from "vitest";

import { childEnvironment, guardReportPath, realTier } from "../../src/config.js";

describe("NMAX_REAL", () => {
  it.each([
    { name: "unset", env: {}, real: false },
    { name: "empty", env: { NMAX_REAL: "" }, real: false },
    { name: "1", env: { NMAX_REAL: "1" }, real: true },
  ])("realTier must read $name as $real", ({ env, real }) => {
    expect(realTier(env)).toBe(real);
  });

  it.each(["yes", "0", "true", " 1", "1 "])("realTier must refuse %j, naming the value and the ones accepted", (value) => {
    expect(() => realTier({ NMAX_REAL: value })).toThrow(
      `nmax: NMAX_REAL is ${JSON.stringify(value)}; it must be unset, "" (the fast tier only) or "1" (the real tier too)`,
    );
  });
});

describe("NMAX_GUARD_REPORT", () => {
  it("guardReportPath must return the path the guard set", () => {
    expect(guardReportPath({ NMAX_GUARD_REPORT: "/t/results.json" })).toBe("/t/results.json");
  });

  it.each([
    { name: "unset", env: {} },
    { name: "empty", env: { NMAX_GUARD_REPORT: "" } },
  ])("guardReportPath must refuse $name, pointing at nmax-real-guard", ({ env }) => {
    expect(() => guardReportPath(env)).toThrow(
      "nmax: the real-tier guard's reporter needs NMAX_GUARD_REPORT; run the real tier through nmax-real-guard",
    );
  });
});

describe("childEnvironment", () => {
  it("childEnvironment must be this process's environment with the extra variables set over it", () => {
    onTestFinished(() => {
      vi.unstubAllEnvs();
    });
    vi.stubEnv("NMAX_T6_KEPT", "ours");
    vi.stubEnv("NMAX_T6_OVER", "ours");
    const child = childEnvironment({ NMAX_T6_OVER: "extra", NMAX_T6_NEW: "extra" });
    expect([child.NMAX_T6_KEPT, child.NMAX_T6_OVER, child.NMAX_T6_NEW]).toStrictEqual(["ours", "extra", "extra"]);
  });
});
