// Claim:    a test that writes with `console.error` and then calls
//           `ctx.skip(note)` is reported skipped, never passed, and the run
//           exits 0; the `verbose` reporter shows the note in brackets after
//           the test's name; the `default` reporter doesn't show the note,
//           but shows what the test wrote.
// Scope:    vitest 5.1.0, Node 26.13.0, and Bun 1.4.4 in the Bun suite (its
//           child vitest on Bun), darwin-arm64 (macOS 15), and linux-x64 and
//           linux-arm64 (ubuntu-24.04, glibc 2.39) on a green CI run, reds
//           seen on darwin-arm64 (Q110 a), no `silent` option; a child vitest
//           run on a plain JS fixture with the reporter named on the command
//           line (the `minimal` reporter, vitest's pick under an AI agent,
//           shows neither: seen 2026-12-08, not asserted). The markers are
//           joined at run time, so the fixture's source never holds them.
// Relied on by: the generated `nmax_assumption` test (ts/src/index.ts): it
//           calls `ctx.skip(report)` so it shows skipped (Q61 a), and,
//           since the default reporter hides the note, writes the report
//           with `console.error` first (the plan's T6: "if it doesn't, the
//           report goes to stderr").
// Fails if: `ctx.skip` ends the test as passed or failed (JSON status not
//           "skipped", or a non-zero exit); the verbose reporter drops the
//           note (no "[nmax-note-marker]"); the default reporter shows the
//           note (the stderr route would be needless, and the claim's "doesn't"
//           wrong) or hides a skipped test's stderr (the report would be
//           seen nowhere).
// Control:  every run exits 0 and the JSON report holds the test, skipped.
// Seen red (2026-12-08): `return` in place of `ctx.skip`: status "passed";
//           `ctx.skip()` with no note: the verbose output lacked the note;
//           the default-reporter note assertion against the verbose run's
//           output: present; the `console.error` removed: the default
//           output lacked the stderr marker. Under Bun (2026-12-08): `return`
//           in place of `ctx.skip` ("expected 'passed' to be 'skipped'").
import { describe, expect, it } from "vitest";

import { VITEST_ENTRY, makeProject, runJson, statusOf, vitest } from "../support/child-vitest.js";

const SKIPS = `import { test } from "${VITEST_ENTRY}";
test("reported", (ctx) => {
  console.error(["nmax", "stderr", "marker"].join("-"));
  ctx.skip(["nmax", "note", "marker"].join("-"));
});
`;

const project = (): string =>
  makeProject({ "vitest.config.js": "export default { test: { include: ['**/*.test.js'] } };\n", "a.test.js": SKIPS });

const run = (reporter: string): string => {
  const r = vitest(project(), ["run", `--reporter=${reporter}`]);
  expect(r.code, r.stderr).toBe(0);
  return r.stdout + r.stderr;
};

describe("ctx.skip(note)", () => {
  it("a test calling ctx.skip(note) must be reported skipped and the run exit 0", () => {
    const r = runJson(project());
    expect(r.code, r.stderr).toBe(0);
    expect(statusOf(r.tests, "reported")).toBe("skipped");
  }, 60_000);

  it("the verbose reporter must show the note after the test's name", () => {
    expect(run("verbose")).toMatch(/reported \d+ms \[nmax-note-marker\]/);
  }, 60_000);

  it("the default reporter must not show the note but must show the skipped test's stderr", () => {
    const shown = run("default");
    expect(shown).toContain("1 skipped");
    expect(shown).not.toContain("nmax-note-marker");
    expect(shown).toContain("nmax-stderr-marker");
  }, 60_000);
});
