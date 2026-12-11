// The Bun suite's exclusion check (support/bun-exclusions-reporter.ts): what
// it reports against a run's skips, and when it checks at all.
import { describe, expect, it } from "vitest";

import { type Exclusion, notExcluded } from "../support/bun-exclusions.js";
import { checksExclusions, exclusionProblems } from "../support/bun-exclusions-reporter.js";

const GUARD: Exclusion = { file: "ts/tests/a.test.ts", name: "a > must x", reason: "r" };
const exists = (files: readonly string[]) => (file: string): boolean => files.includes(file);

describe("exclusionProblems", () => {
  it("exclusionProblems must accept an exclusion skipped once in its file, and an assumption's skip", () => {
    const skipped = [
      { file: "ts/tests/a.test.ts", name: "a > must x" },
      { file: "ts/tests/b.test.ts", name: "c > nmax_assumption" },
    ];
    expect(exclusionProblems([GUARD], ["ts/tests/a.test.ts"], skipped, exists(["ts/tests/a.test.ts"]))).toStrictEqual([]);
  });

  it("exclusionProblems must flag an exclusion not skipped in a file that ran, and a skip nothing excludes", () => {
    expect(
      exclusionProblems([GUARD], ["ts/tests/a.test.ts"], [{ file: "ts/tests/a.test.ts", name: "a > must y" }], exists(["ts/tests/a.test.ts"])),
    ).toStrictEqual([
      "excluded but not skipped exactly once: ts/tests/a.test.ts > a > must x",
      "skipped but not excluded: ts/tests/a.test.ts > a > must y",
    ]);
  });

  it("exclusionProblems must flag an exclusion whose file doesn't exist, whatever ran", () => {
    expect(exclusionProblems([GUARD], [], [], exists([]))).toStrictEqual(["excluded, but its file doesn't exist: ts/tests/a.test.ts"]);
  });
});

describe("checksExclusions", () => {
  it("checksExclusions must check only under the config's own name pattern, not one `-t` put in its place", () => {
    expect(checksExclusions(notExcluded([GUARD]), [GUARD])).toBe(true);
    expect(checksExclusions(/child/, [GUARD])).toBe(false);
    expect(checksExclusions("child", [GUARD])).toBe(false);
    expect(checksExclusions(undefined, [GUARD])).toBe(false);
  });
});
