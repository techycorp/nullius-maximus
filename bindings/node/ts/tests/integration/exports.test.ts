// Each entry point's exports, as the built package (ts/dist) has them: the
// stand-in rename (S2) named the stand-in declaration `standIn`.
import { describe, expect, it } from "vitest";

import * as main from "../../dist/index.js";
import * as runner from "../../dist/runner.js";

describe("the package's entry points", () => {
  it("the main entry point must export exactly its declarations and NmaxRed", () => {
    expect(Object.keys(main).sort()).toStrictEqual([
      "NmaxRed",
      "assumption",
      "claim",
      "exact",
      "perturbation",
      "source",
      "standIn",
      "subject",
    ]);
  });

  it("the runner entry point must export exactly its declarations, runClaim and runSource", () => {
    expect(Object.keys(runner).sort()).toStrictEqual([
      "assumption",
      "claim",
      "exact",
      "perturbation",
      "runClaim",
      "runSource",
      "source",
      "standIn",
      "subject",
    ]);
  });
});
