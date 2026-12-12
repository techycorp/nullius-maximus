// Claim:    `vitest run --reporter=default --reporter=<absolute path of an
//           ES module>` instantiates the module's default export and, once
//           the run ends, calls its `onTestRunEnd(testModules)` in vitest's
//           own process (which has the environment vitest was started
//           with); each module's `children.allTests()` yields its test cases,
//           each with `module.moduleId` (the file's absolute path, as `vitest
//           list --json` names it), `fullName` (its `describe` titles and
//           name joined by " > ", as the listing names it), `project.name`
//           (the listing's `projectName`; "" where the listing has none) and
//           `result().state`: "passed", "failed", or "skipped" for a test a
//           `beforeEach` skips.
// Scope:    vitest 5.1.0, Node 26.13.0, darwin-arm64 (macOS 15), and
//           linux-x64 and linux-arm64 (ubuntu-24.04, glibc 2.39) on a green
//           CI run, reds seen on darwin-arm64 (Q110 a); plain JS fixtures
//           under the system temp dir, one with two projects (the second
//           setting `outputFile: "custom.json"`, as a consumer's may: its
//           records arrive too, but no world where an `outputFile` diverts
//           a custom reporter is reachable, so that isn't claimed) and one
//           with none; the
//           probe reporter writes its records to the path in an environment
//           variable the child vitest is started with.
// Relied on by: ts/src/guard-reporter.ts and ts/src/guard.ts
//           (`nmax-real-guard`): the guard passes its reporter by path and
//           the path of its results through `NMAX_GUARD_REPORT`, and matches
//           each listed `<claim> > nmax_real` (project, file, name) to a
//           result that passed or failed.
// Fails if: vitest takes a named export or calls another hook (no records
//           file); the reporter runs where the variable isn't set (no
//           records file); `fullName` is joined otherwise or `moduleId` is
//           relative (records differ from the listing's keys); `project.name`
//           isn't the listing's `projectName` (keys differ); a hook-skipped
//           test is "passed" (the guard would count it as run): the exact
//           records differ.
// Control:  the failing test's "failed" and the listing, compared in the same
//           fixture; the run ends with exit 1 (a test fails on purpose).
// Seen red (2026-12-08), each in the probe or the fixture: `export class R`
//           for `export default class`, the hook named `onRunEnd`, the
//           variable left out of the child's environment: each "expected
//           undefined to be defined" (no records file); `t.name` for
//           `t.fullName` and `relativeModuleId` for `moduleId`: the records
//           differed ("a.test.js" for the absolute path); the hook's
//           `ctx.skip()` removed: "passed" for "skipped"; `project.name +
//           "x"`: both tests failed on their keys.
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

import { describe, expect, it } from "vitest";

import { VITEST_ENTRY, listDynamic, makeProject, vitestWith } from "../support/child-vitest.js";

const PROBE = `import { writeFileSync } from "node:fs";
export default class {
  onTestRunEnd(modules) {
    const records = modules.flatMap((m) => [...m.children.allTests()].map((t) => ({
      file: t.module.moduleId, fullName: t.fullName, project: t.project.name, state: t.result().state,
    })));
    writeFileSync(process.env.NMAX_PROBE_OUT, JSON.stringify(records));
  }
}
`;

const TESTS = `import { beforeEach, describe, test } from "${VITEST_ENTRY}";
describe("a", () => describe("b", () => test("nmax_real", () => {})));
test("fails", () => { throw new Error("on purpose"); });
describe("k", () => { beforeEach((ctx) => { ctx.skip(); }); test("by_hook", () => {}); });
`;

type Probed = { readonly file: string; readonly fullName: string; readonly project: string; readonly state: string };

const run = (config: string) => {
  const dir = makeProject({ "vitest.config.js": config, "probe.mjs": PROBE, "a.test.js": TESTS });
  const out = join(dir, "records.json");
  const r = vitestWith(dir, ["run", "--reporter=default", `--reporter=${join(dir, "probe.mjs")}`], { NMAX_PROBE_OUT: out });
  const listed = listDynamic(dir);
  expect(listed.code, listed.stderr).toBe(0);
  return {
    records: existsSync(out) ? (JSON.parse(readFileSync(out, "utf8")) as Probed[]) : undefined,
    listed: listed.listed ?? [],
    code: r.code,
  };
};

const sorted = <T>(xs: readonly T[]): T[] => [...xs].sort((a, b) => JSON.stringify(a).localeCompare(JSON.stringify(b)));

describe("vitest's custom reporter API", () => {
  it("a reporter given by path must get every test's module path, full name, project name and state, keyed as the listing keys them", () => {
    const { records, listed, code } = run(`export default { test: { projects: [
  { test: { name: "fast", include: ["**/*.test.js"] } },
  { test: { name: "real", include: ["**/*.test.js"], outputFile: "custom.json" } },
] } };\n`);
    expect(code).toBe(1);
    expect(records).toBeDefined();
    const file = listed[0]?.file ?? "";
    expect(file).toMatch(/^\/.*\/a\.test\.js$/);
    expect(sorted(records ?? [])).toStrictEqual(
      sorted(
        ["fast", "real"].flatMap((project) => [
          { file, fullName: "a > b > nmax_real", project, state: "passed" },
          { file, fullName: "fails", project, state: "failed" },
          { file, fullName: "k > by_hook", project, state: "skipped" },
        ]),
      ),
    );
    expect(listed).toHaveLength(6);
    expect(sorted(listed.map((l) => ({ file: l.file, fullName: l.name, project: l.projectName })))).toStrictEqual(
      sorted((records ?? []).map(({ file: f, fullName, project }) => ({ file: f, fullName, project }))),
    );
  }, 60_000);

  it("with no projects, project.name must be empty where the listing has no projectName", () => {
    const { records, listed } = run(`export default { test: { include: ["**/*.test.js"] } };\n`);
    expect(records?.map((r) => r.project)).toStrictEqual(["", "", ""]);
    expect(listed).toHaveLength(3);
    expect(listed.map((l) => l.projectName)).toStrictEqual([undefined, undefined, undefined]);
  }, 60_000);
});
