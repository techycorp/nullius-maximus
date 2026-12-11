// The `nmax-real-guard` bin end to end (the plan's real-tier guard, review A
// S7): before the run, `vitest list --no-staticParse` with the run's own
// arguments must list a `<claim> > nmax_real`; after it, every listed one
// must have passed or failed, as nmax's own reporter records them
// (trusted/custom-reporter). A listing alone is fooled by a test a
// `beforeEach` skips: listed (trusted/list-shape), skipped, and the run
// exits 0 (the beforeEach case below). Through nmax's committed bin on
// fixture projects with nmax's vitest linked in.
import { describe, expect, it } from "vitest";

import { NMAX, VITEST_ENTRY, linkVitest, makeProject, runBin, runBinWith } from "../support/child-vitest.js";
import { BUN } from "../support/runtime.js";

// Bun, for the guard started by bun in both suites: this process under the Bun
// suite, else mise's pinned bun on PATH (the gate runs under `mise exec`;
// toolchain.test.ts checks the pins).
const BUN_BIN = BUN ? process.execPath : "bun";

/** Projects `fast` and `real` (NMAX_REAL "1", `allowOnly` as given), with `extra` keys at the config's top. */
const config = (allowOnly: boolean, extra = ""): string => `export default { test: { projects: [
  { test: { name: "fast", include: ["**/*.test.js"] } },
  { test: { name: "real", include: ["**/*.test.js"], env: { NMAX_REAL: "1" }, allowOnly: ${allowOnly} } },
]${extra} } };\n`;

/** The guard's own last line on stderr (vitest's output, e.g. a claim's notes, may come before it). */
const lastLine = (stderr: string): string => stderr.trimEnd().split("\n").at(-1) ?? "";

const HEAD = `import { beforeEach, describe, expect, test } from "${VITEST_ENTRY}";
import { claim, standIn, perturbation, subject } from "${NMAX}";
const svc = (status) => ({ status });
const SVC = subject({ about: "toy:svc", real: () => svc(200), unreachable: () => svc(503) });
const ok = standIn(SVC, "ok", () => svc(200));
`;

/** A claim named `name`; `red` makes its no-op perturbation the wrong world. */
const claimOf = (name: string, red = false): string =>
  `claim(SVC, "${name}", { statement: "the status is 200", scope: "a toy service in this process", version: "any", control: "none", faithful: [ok], failsIf: [${
    red ? `perturbation(SVC, "same_${name}", (r) => svc(r.status))` : `perturbation(SVC, "status_500_${name}", () => svc(500))`
  }] }, (v, t) => {
  t.asserting(() => expect(v.status).toBe(200));
});`;

/** A claim file: `wrap` around the claim's declaration, `before` at the file's top. */
const claims = ({ before = "", wrap = (c: string) => c, red = false } = {}): string =>
  `${HEAD}${before}\n${wrap(claimOf("status_ok", red))}\ntest("plain", () => {});\n`;

const guard = (
  files: Readonly<Record<string, string>>,
  { args = ["--", "--project", "real"], allowOnly = false, extra = "", env = {} }: { args?: readonly string[]; allowOnly?: boolean; extra?: string; env?: Readonly<Record<string, string>> } = {},
) => {
  const dir = makeProject({ "vitest.config.js": config(allowOnly, extra), ...files });
  linkVitest(dir);
  return runBin("nmax-real-guard", dir, args, env);
};

const OK = /\nnmax-real-guard: ok \(1 real-tier test ran\)\n$/;

describe("nmax-real-guard", () => {
  it("the guard must pass a real tier whose nmax_real ran, showing vitest's own report", () => {
    const r = guard({ "a.test.js": claims() });
    expect(r.stderr).not.toContain("nmax-real-guard:");
    expect(r.stdout).toContain("Test Files  1 passed (1)");
    expect(r.stdout).toMatch(OK);
    expect(r.code).toBe(0);
  }, 60_000);

  it("the guard must stay green when the config sets a string outputFile", () => {
    const r = guard({ "a.test.js": claims() }, { extra: `, outputFile: "custom.json"` });
    expect(r.stderr).not.toContain("nmax-real-guard:");
    expect(r.stdout).toMatch(OK);
    expect(r.code).toBe(0);
  }, 60_000);

  it("the guard must stay green with vitest's JSON reporter and --outputFile.json after --", () => {
    const r = guard({ "a.test.js": claims() }, { args: ["--", "--project", "real", "--reporter=json", "--outputFile.json=mine.json"] });
    expect(r.stderr).not.toContain("nmax-real-guard:");
    expect(r.stdout).toMatch(OK);
    expect(r.code).toBe(0);
  }, 60_000);

  it("the guard must count a claim run in two projects once (NMAX_REAL set in the shell too)", () => {
    const r = guard({ "a.test.js": claims() }, { args: [], env: { NMAX_REAL: "1" } });
    expect(r.stdout).toContain("Tests  6 passed (6)");
    expect(r.stdout).toMatch(OK);
    expect(r.code).toBe(0);
  }, 60_000);

  it("the guard must fail a real tier whose only nmax_real a beforeEach skips, after the run", () => {
    const r = guard({ "a.test.js": claims({ before: "beforeEach((ctx) => { ctx.skip(); });" }) });
    expect(r.stdout).toContain("Tests  3 skipped (3)");
    expect(r.stderr).toBe(
      "nmax-real-guard: 1 of 1 listed real-tier tests didn't run (skipped, or left out by a filter or a stray .only): |real| status_ok > nmax_real\n",
    );
    expect(r.code).toBe(1);
  }, 60_000);

  it("the guard must fail when one listed nmax_real is skipped beside another that ran", () => {
    const file = `${HEAD}${claimOf("runs")}\ndescribe("held", () => {\n  beforeEach((ctx) => { ctx.skip(); });\n  ${claimOf("skipped")}\n});\n`;
    const r = guard({ "a.test.js": file });
    expect(r.stdout).toContain("2 skipped");
    expect(lastLine(r.stderr)).toBe(
      "nmax-real-guard: 1 of 2 listed real-tier tests didn't run (skipped, or left out by a filter or a stray .only): |real| held > skipped > nmax_real",
    );
    expect(r.code).toBe(1);
  }, 60_000);

  it("the guard must fail, before running anything, a real tier whose only claim sits in describe.skip", () => {
    const r = guard({ "a.test.js": claims({ wrap: (c) => `describe.skip("skipped", () => {\n${c}\n});` }) });
    expect(r.stdout).toBe("");
    expect(r.stderr).toBe(
      "nmax-real-guard: vitest lists no real-tier test (<claim> > nmax_real) with these arguments; does the project set NMAX_REAL to \"1\" in test.env?\n",
    );
    expect(r.code).toBe(1);
  }, 60_000);

  it("the guard must fail before running anything when the arguments select no project setting NMAX_REAL", () => {
    const r = guard({ "a.test.js": claims() }, { args: ["--", "--project", "fast"] });
    expect(r.stdout).toBe("");
    expect(r.stderr).toContain("nmax-real-guard: vitest lists no real-tier test");
    expect(r.code).toBe(1);
  }, 60_000);

  it("the guard must fail a stray .only beside the claim, under allowOnly false and true", () => {
    const only = { "a.test.js": `${claims()}test.only("focus", () => {});\n` };
    const refused = guard(only, { allowOnly: false });
    expect(refused.stdout).toBe("");
    expect(refused.stderr).toBe("nmax-real-guard: vitest list failed (does every test file collect, with no .only under allowOnly: false?)\n");
    expect(refused.code).toBe(1);
    const allowed = guard(only, { allowOnly: true });
    expect(allowed.stderr).toContain("nmax-real-guard: vitest lists no real-tier test");
    expect(allowed.code).toBe(1);
  }, 60_000);

  it("the guard must exit with vitest's own exit code when the real tier is red", () => {
    const red = guard({ "a.test.js": claims({ red: true }) });
    expect(red.stdout).toContain("Test Files  1 failed (1)");
    expect(red.stderr).toMatch(/\nnmax-real-guard: the real tier is red \(vitest exited 1\)\n$/);
    expect(red.code).toBe(1);
    // A globalSetup that exits 7 while vitest runs (not while it lists).
    const seven = guard(
      { "a.test.js": claims(), "exit7.js": `export default () => { if (process.argv.includes("run")) process.exit(7); };\n` },
      { extra: `, globalSetup: ["./exit7.js"]` },
    );
    expect(seven.stderr).toMatch(/nmax-real-guard: the real tier is red \(vitest exited 7\)\n$/);
    expect(seven.code).toBe(7);
  }, 60_000);

  it("the guard must refuse --shard, whose shard may hold no real-tier test", () => {
    for (const shard of [["--shard=1/2"], ["--shard", "1/2"]]) {
      const r = guard({ "a.test.js": claims() }, { args: ["--", "--project", "real", ...shard] });
      expect(r.stdout).toBe("");
      expect(r.stderr).toBe(
        "nmax-real-guard: --shard isn't supported: every listed real-tier test must run in this one run, and a shard may hold none\n",
      );
      expect(r.code).toBe(1);
    }
  }, 60_000);

  it("the guard must pass arguments given without -- to vitest", () => {
    const r = guard({ "a.test.js": claims() }, { args: ["--project", "real"] });
    expect(r.stderr).not.toContain("nmax-real-guard:");
    expect(r.stdout).toMatch(OK);
    expect(r.code).toBe(0);
  }, 60_000);

  // bun drops a `--` that directly follows the script, so the guard sees `--project real`; the guard
  // starts vitest on its own runtime, so the real tier runs on bun.
  it("the guard started by bun must take -- --project real and run the real tier on bun", () => {
    const runtimeProbe = `test("runtime", () => { console.log("ran on " + (process.versions.bun === undefined ? "node" : "bun")); });\n`;
    const dir = makeProject({ "vitest.config.js": config(false), "a.test.js": `${claims()}${runtimeProbe}` });
    linkVitest(dir);
    const r = runBinWith(BUN_BIN, "nmax-real-guard", dir, ["--", "--project", "real", "--reporter=verbose"]);
    expect(r.stderr).not.toContain("nmax-real-guard:");
    expect(r.stdout).toMatch(OK);
    expect(r.stdout + r.stderr).toContain("ran on bun");
    expect(r.code).toBe(0);
  }, 60_000);
  it("the guard's default reporter must show a green claim's block of runs, and --reporter=minimal after -- must hide it", () => {
    const BLOCK = "nmax: status_ok: runs\n  the real system: a pass\n  perturbation status_500_status_ok in the claim's process: an assertion failure";
    const shown = guard({ "a.test.js": claims() });
    expect(shown.stdout).toMatch(OK);
    expect(shown.code).toBe(0);
    expect(shown.stdout + shown.stderr).toContain(BLOCK);
    const hidden = guard({ "a.test.js": claims() }, { args: ["--", "--project", "real", "--reporter=minimal"] });
    expect(hidden.stdout).toMatch(OK);
    expect(hidden.code).toBe(0);
    expect(hidden.stdout + hidden.stderr).not.toContain("nmax: status_ok: runs");
  }, 60_000);
});
