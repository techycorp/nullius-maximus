// Claim:    when a test times out, its context's `signal` aborts, and the
//           hook it registered with its context's `onTestFailed` runs.
// Scope:    vitest 5.1.0, Node 26.13.0, and Bun 1.4.4 in the Bun suite (its
//           child vitest on Bun: toolchain.test.ts), darwin-arm64 (macOS 15),
//           and linux-x64 and linux-arm64 (ubuntu-24.04, glibc 2.39) on a
//           green CI run, reds seen on darwin-arm64 (Q110 a); a child vitest
//           run on a plain JS fixture with a 200 ms per-test timeout, each
//           event appended to a log file.
// Relied on by: the runner's abort check before each run and after each
//           await (writer's call 9: after a timeout no further run starts);
//           the generated `nmax_fast` test printing its buffered run names
//           on a failure, the timeout included (writer's call 10).
// Fails if: a timed-out test's `signal` never aborts (no "aborted" line:
//           the runner would start the next run beside the next claim's),
//           or `onTestFailed` hooks don't run on a timeout (no "failed hook"
//           line: a hang would print no run names).
// Control:  a passing test in the same file logs neither, so both lines
//           come from the timeout.
// Seen red (2026-12-08): each line's assertion run against the passing
//           test's log lines (it has neither); the same under Bun
//           ("expected [] to strictly equal [ 'hangs: aborted', …(1) ]").
import { readFileSync } from "node:fs";
import { join } from "node:path";

import { describe, expect, it } from "vitest";

import { VITEST_ENTRY, makeProject, runJson, statusOf } from "../support/child-vitest.js";

const fixture = (name: string, ms: number): string => `test("${name}", { timeout: 200 }, async ({ signal, onTestFailed }) => {
  onTestFailed(() => log("${name}: failed hook"));
  signal.addEventListener("abort", () => log("${name}: aborted"));
  await new Promise((r) => setTimeout(r, ${ms}));
});
`;

const HANGS = `import { test } from "${VITEST_ENTRY}";
import { appendFileSync } from "node:fs";
const log = (s) => appendFileSync("log.txt", s + "\\n");
${fixture("passes", 1)}${fixture("hangs", 5_000)}`;

const linesOf = (dir: string, name: string): string[] =>
  readFileSync(join(dir, "log.txt"), "utf8")
    .split("\n")
    .filter((l) => l.startsWith(`${name}: `))
    .sort();

describe("a timeout", () => {
  it("a timed-out test's signal must abort and its onTestFailed hook must run", () => {
    const dir = makeProject({ "vitest.config.js": "export default { test: { include: ['**/*.test.js'] } };\n", "a.test.js": HANGS });
    const r = runJson(dir);
    expect(statusOf(r.tests, "passes"), r.stderr).toBe("passed");
    expect(statusOf(r.tests, "hangs")).toBe("failed");
    expect(r.tests?.find((t) => t.fullName === "hangs")?.failureMessages.join("\n")).toContain("Test timed out in 200ms");
    expect(linesOf(dir, "passes")).toStrictEqual([]);
    expect(linesOf(dir, "hangs")).toStrictEqual(["hangs: aborted", "hangs: failed hook"]);
  }, 60_000);
});
