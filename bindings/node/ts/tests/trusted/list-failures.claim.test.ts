// Claim:    `vitest list --no-staticParse --json=<path>` exits 1, with the
//           error on stderr, when a test file's collection throws; and exits
//           1 with nothing on stdout or stderr when a project sets
//           `allowOnly: false` and a file holds a `.only`.
// Scope:    vitest 5.1.0, Node 26.13.0, darwin-arm64 (macOS 15), and
//           linux-x64 and linux-arm64 (ubuntu-24.04, glibc 2.39) on a green
//           CI run, reds seen on darwin-arm64 (Q110 a); plain JS fixtures
//           under the system temp dir; `<path>` in a fresh temp directory.
//           Whether the listing file is written in these cases isn't
//           claimed: the bins don't read it after a non-zero exit.
// Relied on by: ts/src/vitest-cli.ts's `listTests`, used by `nmax-ratchet`
//           and `nmax-real-guard`: a non-zero exit refuses with the tail of
//           vitest's stderr and "vitest list failed (does every test file
//           collect, with no .only under allowOnly: false?)"; the `.only`
//           clause is in the text because vitest itself says nothing.
// Fails if: a collection error lists the other files and exits 0 (the bins
//           would count a partial listing): the exit assertion fails; the
//           error isn't on stderr (the bins would show nothing): its
//           assertion fails; `.only` under `allowOnly: false` exits 0 (the
//           guard would see only the `.only` tests, still refused, but the
//           ratchet would count a partial listing) or prints a reason (the
//           text's `.only` clause would be needless): their assertions fail.
// Control:  the same fixtures without the throw, and with `allowOnly: true`,
//           exit 0.
// Seen red (2026-12-08): the throw removed: exit 0 for 1; the thrown
//           message changed: stderr lacked "boom at collection" (the
//           assertion reads the error, not any output); `allowOnly: true` in
//           the refused case: exit 0 for 1; `process.stderr.write("said")`
//           at the `.only` file's top level: stderr "said" (the assertion
//           sees output on that stream; a `console.error` there isn't
//           printed by `list` at all).
import { describe, expect, it } from "vitest";

import { VITEST_ENTRY, listDynamic, makeProject } from "../support/child-vitest.js";

const TESTS = `import { test } from "${VITEST_ENTRY}";\ntest("t", () => {});\n`;

const config = (allowOnly: boolean): string => `export default { test: { include: ["**/*.test.js"], allowOnly: ${allowOnly} } };\n`;

describe("vitest list's failures", () => {
  it("a collection error must exit 1 with the error on stderr", () => {
    const broken = listDynamic(makeProject({ "vitest.config.js": config(true), "a.test.js": TESTS, "b.test.js": `throw new Error("boom at collection");\n` }));
    expect(broken.code).toBe(1);
    expect(broken.stderr).toContain("Error: boom at collection");
    const fine = listDynamic(makeProject({ "vitest.config.js": config(true), "a.test.js": TESTS, "b.test.js": TESTS }));
    expect(fine.code, fine.stderr).toBe(0);
  }, 60_000);

  it("a .only under allowOnly: false must exit 1 and print nothing", () => {
    const only = `${TESTS}test.only("focus", () => {});\n`;
    const refused = listDynamic(makeProject({ "vitest.config.js": config(false), "a.test.js": only }));
    expect(refused.code).toBe(1);
    expect(refused.stdout).toBe("");
    expect(refused.stderr).toBe("");
    const allowed = listDynamic(makeProject({ "vitest.config.js": config(true), "a.test.js": only }));
    expect(allowed.code, allowed.stderr).toBe(0);
  }, 60_000);
});
