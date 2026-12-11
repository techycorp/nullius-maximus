// The generated `nmax_real` test (writer's call 3), through child vitest
// runs on fixture projects importing nmax's committed ts/dist, `NMAX_REAL`
// set by the fixture's `test.env`, never the shell (the claim in
// trusted/test-env.claim.test.ts): registered only under "1", one per
// claim; any other value refused at collection; run, it judges the real
// tier and fails with the report when red.
import { readFileSync } from "node:fs";
import { join } from "node:path";

import { describe, expect, it } from "vitest";

import { NMAX, VITEST_ENTRY, byFile, listDynamic, makeProject, runJson, statusOf } from "../support/child-vitest.js";

const CONFIG = (env = ""): string => `export default { test: { include: ["**/*.test.js"]${env} } };\n`;
const REAL = `, env: { NMAX_REAL: "1" }`;

const CLAIMS = `import { expect } from "${VITEST_ENTRY}";
import { claim, standIn, perturbation, subject } from "${NMAX}";
const svc = (status, reply) => ({ status, reply });
const SVC = subject({ about: "toy:svc", real: () => svc(200, "hi"), unreachable: () => svc(503, "") });
const ok = standIn(SVC, "ok", () => svc(200, "hi"));
const replyNo = standIn(SVC, "reply_no", () => svc(200, "no"));
const COMMON = { scope: "a toy service in this process", version: "any", control: "none", faithful: [ok] };
const CLAUSES = { A: "the status is 200", B: "the reply is hi" };
const body = (v, t) => {
  t.clause("A", () => expect(v.status).toBe(200));
  t.clause("B", () => expect(v.reply).toBe("hi"));
};
claim(SVC, "isolated", { ...COMMON, clauses: CLAUSES, failsIf: { A: [perturbation(SVC, "status_500", (r) => svc(500, r.reply))], B: [replyNo] } }, body);
claim(SVC, "no_op", { ...COMMON, clauses: CLAUSES, failsIf: { A: [perturbation(SVC, "same", (r) => svc(r.status, r.reply))], B: [replyNo] } }, body);
`;

/** CLAIMS, plus a plain test writing the block the core gives for `isolated`'s real tier to block.txt. */
const WITH_BLOCK = `${CLAIMS.replace('claim(SVC, "isolated"', 'const isolated = claim(SVC, "isolated"')}
import { writeFileSync } from "node:fs";
import { runClaim } from "${NMAX.replace(/index\.js$/, "runner.js")}";
import { test } from "${VITEST_ENTRY}";
test("expected block", async () => { writeFileSync("block.txt", (await runClaim(isolated, "real")).block); });
`;

/** Three claims on subjects with and without a version probe. */
const PROBED = `import { expect } from "${VITEST_ENTRY}";
import { claim, standIn, perturbation, subject } from "${NMAX}";
const svc = (status) => ({ status });
const COMMON = { statement: "the status is 200", scope: "a toy service in this process", control: "none" };
const body = (v, t) => { t.asserting(() => expect(v.status).toBe(200)); };
const make = (about, probe) => {
  const s = subject({ about, real: () => svc(200), unreachable: () => svc(503), ...(probe ? { versionProbe: probe } : {}) });
  return { s, ok: standIn(s, "ok", () => svc(200)), p: perturbation(s, "status_500", () => svc(500)) };
};
const a = make("toy:probed", () => "2.1.340");
claim(a.s, "probed_green", { ...COMMON, version: ">=2.1.339", faithful: [a.ok], failsIf: [a.p] }, body);
const b = make("toy:unprobed");
claim(b.s, "unprobed_green", { ...COMMON, version: "=2.1.339", faithful: [b.ok], failsIf: [b.p] }, body);
const c = make("toy:moved", () => "2.1.340");
claim(c.s, "probed_red", { ...COMMON, version: "=2.1.339", faithful: [c.ok], failsIf: [c.p] }, body);
`;

describe("the generated nmax_real test", () => {
  it("without NMAX_REAL no nmax_real test must be listed, and with test.env's NMAX_REAL=1 one per claim", () => {
    const fast = listDynamic(makeProject({ "vitest.config.js": CONFIG(), "a.test.js": CLAIMS }));
    expect(fast.code, fast.stderr).toBe(0);
    expect(byFile(fast.listed ?? [])).toStrictEqual({ "a.test.js": ["isolated > nmax_fast", "no_op > nmax_fast"] });

    const real = listDynamic(makeProject({ "vitest.config.js": CONFIG(REAL), "a.test.js": CLAIMS }));
    expect(real.code, real.stderr).toBe(0);
    expect(byFile(real.listed ?? [])).toStrictEqual({
      "a.test.js": ["isolated > nmax_fast", "isolated > nmax_real", "no_op > nmax_fast", "no_op > nmax_real"],
    });
  }, 60_000);

  it("NMAX_REAL=yes must be refused at collection, naming the value", () => {
    const r = listDynamic(makeProject({ "vitest.config.js": CONFIG(`, env: { NMAX_REAL: "yes" }`), "a.test.js": CLAIMS }));
    expect(r.code).not.toBe(0);
    expect(r.stderr).toContain('nmax: NMAX_REAL is "yes"; it must be unset, "" (the fast tier only) or "1" (the real tier too)');
    expect(r.stderr).toMatch(/a\.test\.js/);
  }, 60_000);

  it("nmax_real must pass a real-green claim and fail a red one with its report and run names", () => {
    const r = runJson(makeProject({ "vitest.config.js": CONFIG(REAL), "a.test.js": CLAIMS }), ["--reporter=default"]);
    expect(statusOf(r.tests, "isolated nmax_real"), r.stderr).toBe("passed");
    expect(statusOf(r.tests, "isolated nmax_fast")).toBe("passed");
    expect(statusOf(r.tests, "no_op nmax_fast")).toBe("passed");
    expect(statusOf(r.tests, "no_op nmax_real")).toBe("failed");
    const message = r.tests?.find((t) => t.fullName === "no_op nmax_real")?.failureMessages[0] ?? "";
    expect(message).toMatch(/^NmaxRed: A: the status is 200\nB: the reply is hi\n {2}scope: a toy service in this process\n/);
    expect(message).toContain(
      "the claim's evidence doesn't hold:\n  perturbation same in the claim's process, clause A: needs an assertion failure, got a pass\nnmax: no_op: runs\n",
    );
    expect(r.stdout + r.stderr).toContain("nmax: no_op: the real system\nnmax: no_op: perturbation same in the claim's process");
  }, 60_000);

  it("under the default reporter a green nmax_real must print the core's block of runs, and a green nmax_fast none", () => {
    const dir = makeProject({ "vitest.config.js": CONFIG(REAL), "a.test.js": WITH_BLOCK });
    const r = runJson(dir, ["--reporter=default"]);
    expect(statusOf(r.tests, "isolated nmax_real"), r.stderr).toBe("passed");
    const block = readFileSync(join(dir, "block.txt"), "utf8");
    expect(block).toMatch(
      /^nmax: isolated: runs\n {2}the real system: a pass\n {4}clause A: passed\n {4}clause B: passed\n {2}perturbation status_500 in the claim's process: an assertion failure\n/,
    );
    expect(r.stdout + r.stderr).toContain(block);
    expect((r.stdout + r.stderr).split("nmax: isolated: runs")).toHaveLength(2);

    const fast = runJson(makeProject({ "vitest.config.js": CONFIG(), "a.test.js": CLAIMS }), ["--reporter=default"]);
    expect(statusOf(fast.tests, "isolated nmax_fast"), fast.stderr).toBe("passed");
    expect(fast.stdout + fast.stderr).toContain("nmax: isolated: clause A: wrong world only in the real tier");
    expect(fast.stdout + fast.stderr).not.toContain("nmax: isolated: runs");
  }, 60_000);

  it("nmax_real must print the version note before the block, and a red check's message must hold the annotated header and its reason", () => {
    const r = runJson(makeProject({ "vitest.config.js": CONFIG(REAL), "a.test.js": PROBED }), ["--reporter=default"]);
    expect(statusOf(r.tests, "probed_green nmax_real"), r.stderr).toBe("passed");
    expect(statusOf(r.tests, "unprobed_green nmax_real")).toBe("passed");
    expect(statusOf(r.tests, "probed_red nmax_real")).toBe("failed");
    const out = r.stdout + r.stderr;
    expect(out).toContain("nmax: probed_green: version: toy:probed is 2.1.340; the claim says >=2.1.339\nnmax: probed_green: runs\n");
    expect(out).toContain(
      "nmax: unprobed_green: version not checked: toy:unprobed has no version probe; the claim says =2.1.339\nnmax: unprobed_green: runs\n",
    );
    const message = r.tests?.find((t) => t.fullName === "probed_red nmax_real")?.failureMessages[0] ?? "";
    expect(message).toMatch(
      /^NmaxRed: the status is 200\n {2}scope: a toy service in this process\n {2}version: =2\.1\.339 \(toy:moved is 2\.1\.340\)\nthe version check failed:\n {2}toy:moved is 2\.1\.340, the claim says =2\.1\.339: read the changelog, then update the claim's version\nnmax: probed_red: runs\n/,
    );
  }, 60_000);
});
