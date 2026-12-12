// Claim:    while vitest collects a test file (its top level and its
//           `describe` callbacks), `TestRunner.getCurrentSuite().file` is
//           that file's task and its `collectDuration` is undefined; in that
//           file's top-level and nested `beforeAll`, its `afterAll`, a timer
//           firing during its `beforeAll`, and its tests, it is still that
//           file's task, with `collectDuration` a number; with the module
//           runner, without it (`experimental.viteModuleRunner: false`), and
//           with `isolate: false` in one worker.
// Scope:    vitest 5.1.0 (`vitest run`, default `forks` pool), Node 26.13.0,
//           darwin-arm64 (macOS 15), and linux-x64 and linux-arm64
//           (ubuntu-24.04, glibc 2.39) on a green CI run, reds seen on
//           darwin-arm64 (Q110 a); two plain JS fixture test files under the
//           system temp dir; the timer fires within its `beforeAll` (a timer
//           firing while another file is collected is not modelled).
// Relied on by: ts/src/site.ts (`placement`, `place`): a declaration made
//           once its file's collection has ended (in a hook or a timer) is
//           refused, because vitest drops the tests it would register.
// Fails if: `collectDuration` is set when collection starts (as
//           `setupDuration` is): the collecting phases read a number; or it
//           is never set, or cleared once collection ends: the later phases
//           read undefined, and a declaration in a hook registers nowhere
//           again; or the current suite stops naming the file after
//           collection: the later phases' `suiteFile` differs.
// Control:  the collecting phases, in the same run, must read undefined
//           (and the later ones a number), so a fixture that reads nothing
//           fails one side.
// Seen red (2026-12-08): the fixture reading `setupDuration` failed on the
//           collecting phases' `collectDuration`; reading a field vitest
//           never sets failed on the later phases'; `suiteFile` written as
//           null after collection failed on the later phases' `suiteFile`.
import { readFileSync } from "node:fs";
import { join } from "node:path";

import { describe, expect, it } from "vitest";

import { VITEST_ENTRY, makeProject, vitest } from "../support/child-vitest.js";

type Phase = {
  readonly at: string;
  readonly suiteFile: string | null;
  readonly collectDuration: number | null;
  readonly test: string | null;
};

// Each fixture test file notes, at each phase, the current suite's file, its
// `collectDuration`, and the current test.
const phaseFile = (self: string): string => `
import { appendFileSync } from "node:fs";
import { afterAll, beforeAll, describe, test, TestRunner } from "${VITEST_ENTRY}";

const note = (phase) => {
  const file = TestRunner.getCurrentSuite()?.file;
  const record = {
    at: "${self}:" + phase,
    suiteFile: file?.filepath.split("/").at(-1) ?? null,
    collectDuration: file?.collectDuration ?? null,
    test: TestRunner.getCurrentTest()?.name ?? null,
  };
  appendFileSync(new URL("./phases.log", import.meta.url), JSON.stringify(record) + "\\n");
};

note("top");
describe("group", () => {
  note("describe");
  beforeAll(() => note("nested beforeAll"));
  test("inner", () => note("test"));
});
beforeAll(() => new Promise((resolve) => setTimeout(() => { note("timer during beforeAll"); resolve(); }, 10)));
beforeAll(() => note("beforeAll"));
afterAll(() => note("afterAll"));
`;

const FILES = ["p1.test.js", "p2.test.js"];
const COLLECTING = ["top", "describe"];
const AFTER = ["beforeAll", "nested beforeAll", "timer during beforeAll", "afterAll"];

const CONFIGS = [
  { name: "with the module runner", test: {} },
  { name: "without the module runner", test: { experimental: { viteModuleRunner: false } } },
  { name: "with isolate: false in one worker", test: { isolate: false, maxWorkers: 1 } },
];

/** Runs both fixture files under `test` and returns every noted phase, by `<file>:<phase>`. */
const phases = (test: Record<string, unknown>): Record<string, Phase> => {
  const config = `export default { test: ${JSON.stringify({ include: ["**/*.test.js"], ...test })} };\n`;
  const dir = makeProject({ "vitest.config.js": config, ...Object.fromEntries(FILES.map((f) => [f, phaseFile(f)])) });
  const r = vitest(dir, ["run"]);
  expect(r.code, `${r.stdout}\n${r.stderr}`).toBe(0);
  const records = readFileSync(join(dir, "phases.log"), "utf8")
    .trim()
    .split("\n")
    .map((line) => JSON.parse(line) as Phase);
  return Object.fromEntries(records.map((p) => [p.at, p]));
};

const at = (log: Record<string, Phase>, file: string, phase: string): Phase => {
  const p = log[`${file}:${phase}`];
  expect(p, `${file}:${phase} was noted`).toBeDefined();
  return p as Phase;
};

describe("vitest's collection phase, as nmax reads it", () => {
  it.each(CONFIGS)(
    "a file's collectDuration must be undefined while it is collected and a number in its hooks, timers and tests ($name)",
    ({ test }) => {
      const log = phases(test);
      for (const file of FILES) {
        for (const phase of COLLECTING) {
          const p = at(log, file, phase);
          expect(p.suiteFile, p.at).toBe(file);
          expect(p.collectDuration, p.at).toBeNull();
        }
        for (const phase of [...AFTER, "test"]) {
          const p = at(log, file, phase);
          expect(p.suiteFile, p.at).toBe(file);
          expect(typeof p.collectDuration, p.at).toBe("number");
        }
      }
    },
    60_000,
  );

  // Claim:    `TestRunner.getCurrentTest()` is undefined while vitest
  //           collects a test file (top level, `describe` callbacks) and in
  //           its top-level and nested `beforeAll`, its `afterAll` and a
  //           timer firing during its `beforeAll`; inside a test it is that
  //           test; in the three configs above.
  // Scope:    as the claim above.
  // Relied on by: ts/src/site.ts (`place`): a declaration made while a test
  //           runs is refused with that test's name; one made elsewhere is
  //           not refused for that reason.
  // Fails if: the current test is never set: the test phase reads null; or
  //           it stays set after a test ends, or is set for hooks: a later
  //           phase reads "inner".
  // Control:  the test phase must read "inner" in the same run where the
  //           others read null.
  // Seen red (2026-12-08): the fixture remembering the last test's name
  //           failed on `afterAll`; reading a getter vitest doesn't set
  //           failed on the test phase.
  it.each(CONFIGS)("the current test must be set only while a test runs ($name)", ({ test }) => {
    const log = phases(test);
    for (const file of FILES) {
      for (const phase of [...COLLECTING, ...AFTER]) expect(at(log, file, phase).test, `${file}:${phase}`).toBeNull();
      expect(at(log, file, "test").test).toBe("inner");
    }
  }, 60_000);
});
