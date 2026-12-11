// The generated `nmax_assumption` test (the plan's "Tiers, generated tests,
// inventory"; Q61 a): skipped, never passed, with the assumption's report
// as its skip note and on stderr, since vitest's default reporter doesn't
// show the note (trusted/skip-note.claim.test.ts). Through child vitest
// runs on fixture projects importing nmax's committed ts/dist.
import { describe, expect, it } from "vitest";

import { NMAX, makeProject, runJson, vitest } from "../support/child-vitest.js";

const CONFIG = `export default { test: { include: ["**/*.test.js"] } };\n`;

const ASSUMES = `import { assumption } from "${NMAX}";
assumption("quota_error", {
  about: "toy:geocoder",
  statement: "quota exhaustion returns OVER_QUERY_LIMIT",
  context: "seen in the toy's logs, toy API v3\\nno test or page states it",
});
`;

const REPORT = `nmax: assumption (a report, not a check)
  about:     toy:geocoder
  statement: quota exhaustion returns OVER_QUERY_LIMIT
  context:   seen in the toy's logs, toy API v3
             no test or page states it`;

describe("the generated nmax_assumption test", () => {
  it("nmax_assumption must be reported skipped, never passed or failed, and the run exit 0", () => {
    const r = runJson(makeProject({ "vitest.config.js": CONFIG, "a.test.js": ASSUMES }));
    expect(r.code, r.stderr).toBe(0);
    expect(r.tests?.map((t) => [t.fullName, t.status])).toStrictEqual([["quota_error nmax_assumption", "skipped"]]);
  }, 60_000);

  it("the default reporter must show the report on stderr", () => {
    const r = vitest(makeProject({ "vitest.config.js": CONFIG, "a.test.js": ASSUMES }), ["run", "--reporter=default"]);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stderr).toContain(`${REPORT}\n`);
  }, 60_000);

  it("the verbose reporter must show the report as the skip note", () => {
    const r = vitest(makeProject({ "vitest.config.js": CONFIG, "a.test.js": ASSUMES }), ["run", "--reporter=verbose"]);
    expect(r.code, r.stderr).toBe(0);
    expect(r.stdout).toMatch(/quota_error > nmax_assumption \d+ms \[nmax: assumption \(a report, not a check\)\n {2}about: {5}toy:geocoder\n/);
    expect(r.stdout).toContain(`             no test or page states it]`);
  }, 60_000);
});
