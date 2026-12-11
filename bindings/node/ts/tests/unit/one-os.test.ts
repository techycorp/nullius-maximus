// The tests left out on one OS (support/one-os.ts): which cases run where.
import { describe, expect, it } from "vitest";

import { type OneOs, ONE_OS, appliesOn } from "../support/one-os.js";

const LIST: readonly OneOs[] = [{ file: "ts/tests/a.test.ts", test: "x", os: "darwin", reason: "r" }];

describe("appliesOn", () => {
  it("appliesOn must run a listed case on its own OS only", () => {
    expect(appliesOn(LIST, "ts/tests/a.test.ts", "x", "darwin")).toBe(true);
    expect(appliesOn(LIST, "ts/tests/a.test.ts", "x", "linux")).toBe(false);
  });

  it("appliesOn must run an unlisted case everywhere", () => {
    expect(appliesOn(LIST, "ts/tests/a.test.ts", "y", "linux")).toBe(true);
    expect(appliesOn(LIST, "ts/tests/b.test.ts", "x", "linux")).toBe(true);
  });
});

it("the one-OS list must name the case-variant fixtures, darwin only, a case-insensitive file system their reason", () => {
  expect(ONE_OS.map((e) => [e.file, e.test, e.os])).toStrictEqual([
    ["ts/tests/trusted/loader-frames.claim.test.ts", "caseVariant", "darwin"],
    ["ts/tests/integration/registration.test.ts", "a case-variant self-import called from a third file", "darwin"],
  ]);
  expect(ONE_OS.every((e) => e.reason.includes("case-insensitive file system"))).toBe(true);
});
