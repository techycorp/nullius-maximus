// Claim:    a test declared with `{ retry: 0 }` runs once, though the
//           config sets `retry: 2` and an enclosing `describe` sets
//           `{ retry: 2 }`.
// Scope:    vitest 5.1.0, Node 26.13.0, darwin-arm64 (macOS 15), and
//           linux-x64 and linux-arm64 (ubuntu-24.04, glibc 2.39) on a green
//           CI run, reds seen on darwin-arm64 (Q110 a); a child vitest run on
//           a plain JS fixture whose tests fail on their first try only (a
//           module-level counter: retries don't re-evaluate the file), read
//           through the JSON reporter.
// Relied on by: the generated `nmax_fast` test's `retry: 0` (writer's call
//           9): neither a config-wide nor an enclosing `describe`'s `retry`
//           can turn a red claim green on a second try.
// Fails if: the config's or the `describe`'s `retry` wins over the test's
//           own `retry: 0`: the test is retried and passes on its second
//           try (reported "passed").
// Control:  the same tests without `retry: 0` pass on a retry, so the
//           fixture's flip and the config's and `describe`'s `retry` are in
//           effect.
// Seen red (2026-12-08): each "failed" assertion run against its twin
//           without `retry: 0` ("expected 'passed' to be 'failed'").
import { describe, expect, it } from "vitest";

import { VITEST_ENTRY, makeProject, runJson, statusOf } from "../support/child-vitest.js";

const FLIPS = `import { describe, test } from "${VITEST_ENTRY}";
const flips = () => { let tries = 0; return () => { tries += 1; if (tries === 1) throw new Error("first try"); }; };
describe("d", { retry: 2 }, () => {
  test("zero", { retry: 0 }, flips());
  test("inherited", flips());
});
test("config zero", { retry: 0 }, flips());
test("config inherited", flips());
`;

describe("retry", () => {
  it("a test's retry: 0 must beat the config's and an enclosing describe's retry", () => {
    const dir = makeProject({
      "vitest.config.js": "export default { test: { include: ['**/*.test.js'], retry: 2 } };\n",
      "a.test.js": FLIPS,
    });
    const r = runJson(dir);
    expect(r.tests, r.stderr).toHaveLength(4);
    expect(statusOf(r.tests, "d inherited")).toBe("passed");
    expect(statusOf(r.tests, "config inherited")).toBe("passed");
    expect(statusOf(r.tests, "d zero")).toBe("failed");
    expect(statusOf(r.tests, "config zero")).toBe("failed");
  }, 60_000);
});
