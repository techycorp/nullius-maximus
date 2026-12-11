// The `nmax-ratchet` bin end to end (writer's call 16), as tests/ratchet.rs
// does for `nmax ratchet`: nmax's committed bin running the project's own
// vitest (nmax's, linked into the fixture's node_modules) on throwaway
// projects whose assumptions nmax registers.
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

import { describe, expect, it } from "vitest";

import { NMAX, VITEST_ENTRY, linkVitest, makeProject, runBin } from "../support/child-vitest.js";

const assumes = (...names: string[]): string =>
  `import { test } from "${VITEST_ENTRY}";\nimport { assumption } from "${NMAX}";\n` +
  names.map((n) => `assumption("${n}", { about: "toy", statement: "s", context: "c" });\n`).join("") +
  `test("plain", () => {});\n`;

/** Projects `main` (a.test.js) and `extra` (a.test.js and c.test.js): a's two assumptions are listed under both. */
const CONFIG = `export default { test: { projects: [
  { test: { name: "main", include: ["a.test.js"] } },
  { test: { name: "extra", include: ["a.test.js", "c.test.js"] } },
] } };\n`;

const SUMMARY_MISMATCH = (declared: number, file: string, recorded: number): string =>
  `nmax-ratchet: ${declared} assumptions declared, ${file} says ${recorded}: set it to ${declared} in this change (each assumption added raises it, each removed lowers it)\n`;

/** A fixture project with vitest installed and `nmax-assumptions` holding `count` if given. */
const project = (files: Readonly<Record<string, string>>, count?: string): string => {
  const dir = makeProject({ "vitest.config.js": CONFIG, ...files, ...(count === undefined ? {} : { "nmax-assumptions": count }) });
  linkVitest(dir);
  return dir;
};

const TWO_FILES = { "a.test.js": assumes("quota", "retry"), "c.test.js": assumes("third") };

describe("nmax-ratchet", () => {
  it("nmax-ratchet must pass, from a subdirectory, when the count file beside package.json matches, a's assumptions in two projects counted once", () => {
    const dir = project(TWO_FILES, "3\n");
    mkdirSync(join(dir, "sub"));
    const r = runBin("nmax-ratchet", join(dir, "sub"));
    expect(r.stderr).toBe("");
    expect(r.stdout).toBe("nmax-ratchet: ok (3 assumptions)\n");
    expect(r.code).toBe(0);
  }, 60_000);

  it("nmax-ratchet must read the file given by --file and pass what follows -- to vitest list", () => {
    const dir = project(TWO_FILES, "3\n");
    mkdirSync(join(dir, "elsewhere"));
    writeFileSync(join(dir, "elsewhere/count"), "2\n");
    const r = runBin("nmax-ratchet", dir, ["--file", "elsewhere/count", "--", "--project", "main"]);
    expect(r.stdout, r.stderr).toBe("nmax-ratchet: ok (2 assumptions)\n");
    expect(r.code).toBe(0);
  }, 60_000);

  it.each([
    { count: "2\n", recorded: 2 },
    { count: "4\n", recorded: 4 },
  ])("nmax-ratchet must fail naming both counts when the file says $recorded", ({ count, recorded }) => {
    const r = runBin("nmax-ratchet", project(TWO_FILES, count));
    expect(r.stdout).toBe("");
    expect(r.stderr).toBe(SUMMARY_MISMATCH(3, "nmax-assumptions", recorded));
    expect(r.code).toBe(1);
  }, 60_000);

  it("nmax-ratchet must count a missing count file as zero", () => {
    const r = runBin("nmax-ratchet", project(TWO_FILES));
    expect(r.stderr).toBe(SUMMARY_MISMATCH(3, "nmax-assumptions", 0));
    expect(r.code).toBe(1);
  }, 60_000);

  it("nmax-ratchet must fail with vitest's error when a file's collection throws", () => {
    const r = runBin("nmax-ratchet", project({ ...TWO_FILES, "c.test.js": `throw new Error("boom at collection");\n` }, "3\n"));
    expect(r.stdout).toBe("");
    expect(r.stderr).toContain("boom at collection");
    expect(r.stderr).toMatch(/\nnmax-ratchet: vitest list failed \(does every test file collect, with no \.only under allowOnly: false\?\)\n$/);
    expect(r.code).toBe(1);
  }, 60_000);

  it("nmax-ratchet must fail when vitest lists no test at all", () => {
    const r = runBin("nmax-ratchet", project({}, "0\n"));
    expect(r.stderr).toBe("nmax-ratchet: vitest listed no test at all\n");
    expect(r.code).toBe(1);
  }, 60_000);

  it("nmax-ratchet must fail on a count file that isn't one number", () => {
    const r = runBin("nmax-ratchet", project(TWO_FILES, "3 3\n"));
    expect(r.stderr).toBe('nmax-ratchet: nmax-assumptions must hold one number, not "3 3"\n');
    expect(r.code).toBe(1);
  }, 60_000);

  it("nmax-ratchet must pass the arguments after its own --file to vitest list without --", () => {
    const dir = project(TWO_FILES, "3\n");
    mkdirSync(join(dir, "elsewhere"));
    writeFileSync(join(dir, "elsewhere/count"), "2\n");
    const r = runBin("nmax-ratchet", dir, ["--file", "elsewhere/count", "--project", "main"]);
    expect(r.stdout, r.stderr).toBe("nmax-ratchet: ok (2 assumptions)\n");
    expect(r.code).toBe(0);
  }, 60_000);

  it("nmax-ratchet must fail naming the package when vitest isn't installed", () => {
    const dir = makeProject({ "vitest.config.js": CONFIG, ...TWO_FILES, "nmax-assumptions": "3\n" });
    // An empty node_modules, as a consumer's install leaves one: in a project with none, bun
    // auto-installs a missing package from its global cache, so a ratchet started by bun would find vitest.
    mkdirSync(join(dir, "node_modules"));
    const r = runBin("nmax-ratchet", dir);
    expect(r.stderr).toMatch(/^nmax-ratchet: can't find vitest from .*\/package\.json: /);
    expect(r.code).toBe(1);
  }, 60_000);
});
