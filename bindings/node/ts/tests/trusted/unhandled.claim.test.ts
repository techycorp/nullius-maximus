// Claim:    an error thrown in a promise continuation after its test's
//           function resolved (an unhandled rejection) fails the vitest
//           run, though every test passed, and the default reporter names
//           it ("Unhandled Rejection") with its message.
// Scope:    vitest 5.1.0, Node 26.13.0, darwin-arm64 (macOS 15), and
//           linux-x64 and linux-arm64 (ubuntu-24.04, glibc 2.39) on a green
//           CI run, reds seen on darwin-arm64 (Q110 a), `--reporter=default`,
//           `forks`; a child vitest run on a plain JS fixture where a later
//           test in the same file keeps the worker alive while the stray
//           continuation throws (its 20 ms timer expires before the later
//           test's 200 ms one).
// Relied on by: writer's call 2: a `t.clause` or `t.asserting` after its
//           run was sealed throws in its own continuation and records
//           nothing; that throw failing the run is what keeps a stray
//           assertion from passing in silence. Also product.md §8's row: an
//           unhandled rejection from a stand-in, an unreachable stand-in or a stray
//           promise fails the vitest run with vitest's report, not nmax's.
// Fails if: vitest ignores errors raised after a test resolved, as it does
//           under `--dangerouslyIgnoreUnhandledErrors`: the run exits 0.
// Control:  the same file without the throw exits 0 with both tests
//           passed, so the failure comes from the stray throw.
// Seen red (2026-12-08): the exit-code assertion against the run with
//           `--dangerouslyIgnoreUnhandledErrors` (exit 0); the
//           "Unhandled Rejection" assertion against the control's output.
import { describe, expect, it } from "vitest";

import { VITEST_ENTRY, makeProject, vitest } from "../support/child-vitest.js";

const stray = (thrown: boolean): string => `import { test } from "${VITEST_ENTRY}";
test("stray", () => {
  void (async () => {
    await new Promise((r) => setTimeout(r, 20));
    ${thrown ? 'throw new Error(["late", "throw"].join("-"));' : ""}
  })();
});
test("wait", async () => { await new Promise((r) => setTimeout(r, 200)); });
`;

const CONFIG = "export default { test: { include: ['**/*.test.js'] } };\n";

describe("an unhandled rejection", () => {
  it("an error thrown after its test resolved must fail the run, named by the reporter", () => {
    const control = vitest(makeProject({ "vitest.config.js": CONFIG, "a.test.js": stray(false) }), ["run", "--reporter=default"]);
    expect(control.code, control.stderr + control.stdout).toBe(0);
    expect(control.stdout).toContain("2 passed");
    expect(control.stdout + control.stderr).not.toContain("Unhandled Rejection");

    const r = vitest(makeProject({ "vitest.config.js": CONFIG, "a.test.js": stray(true) }), ["run", "--reporter=default"]);
    expect(r.stdout).toContain("2 passed");
    expect(r.code).toBe(1);
    expect(r.stdout + r.stderr).toContain("Unhandled Rejection");
    expect(r.stdout + r.stderr).toContain("Error: late-throw");
  }, 60_000);
});
