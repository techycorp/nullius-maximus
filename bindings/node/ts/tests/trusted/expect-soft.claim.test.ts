// Claim:    a failed `expect.soft` doesn't throw (the test's function goes
//           on past it), and a test whose function resolves after a failed
//           `expect.soft` is reported failed.
// Scope:    vitest 5.1.0, Node 26.13.0, darwin-arm64 (macOS 15), and
//           linux-x64 and linux-arm64 (ubuntu-24.04, glibc 2.39) on a green
//           CI run, reds seen on darwin-arm64 (Q110 a); a child vitest run on
//           a plain JS fixture, read through the JSON reporter.
// Relied on by: product.md §8's row that `expect.soft` in a claim's body
//           fails closed: it can turn a generated `nmax_fast` test red,
//           never green, though nmax records nothing for it.
// Fails if: `expect.soft` throws like `expect` (the line after it never
//           runs: no "after" in the log), or vitest passes a test whose
//           function resolved (the soft test reported "passed").
// Control:  the same test with a passing `expect.soft` is reported passed
//           and runs on past it, so "failed" comes from the soft failure.
// Seen red (2026-12-08): the "doesn't throw" assertion run against a test
//           using `expect` instead (the log lacked "after soft"); the
//           "failed" assertion against the control's status ("passed").
import { readFileSync } from "node:fs";
import { join } from "node:path";

import { describe, expect, it } from "vitest";

import { VITEST_ENTRY, makeProject, runJson, statusOf } from "../support/child-vitest.js";

const SOFT = `import { test, expect } from "${VITEST_ENTRY}";
import { appendFileSync } from "node:fs";
test("soft", () => { expect.soft(1).toBe(2); appendFileSync("log.txt", "after soft\\n"); });
test("control", () => { expect.soft(1).toBe(1); appendFileSync("log.txt", "after control\\n"); });
`;

describe("expect.soft", () => {
  it("a failed expect.soft must not throw and must fail a test whose function resolves", () => {
    const dir = makeProject({ "vitest.config.js": "export default { test: { include: ['**/*.test.js'] } };\n", "a.test.js": SOFT });
    const r = runJson(dir);
    expect(r.tests, r.stderr).toHaveLength(2);
    expect(statusOf(r.tests, "control")).toBe("passed");
    expect(statusOf(r.tests, "soft")).toBe("failed");
    expect(readFileSync(join(dir, "log.txt"), "utf8").split("\n").filter(Boolean).sort()).toStrictEqual([
      "after control",
      "after soft",
    ]);
  }, 60_000);
});
