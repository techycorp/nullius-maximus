// Claim:    a vitest project's `test.env` sets its variables in the
//           project's workers before a test file is collected, under
//           `vitest run` and `vitest list --no-staticParse`, and not in
//           another project's workers, with `isolate` true and false.
// Scope:    vitest 5.1.0, Node 26.13.0, and Bun 1.4.4 in the Bun suite (its
//           child vitest on Bun), darwin-arm64 (macOS 15), and linux-x64 and
//           linux-arm64 (ubuntu-24.04, glibc 2.39) on a green CI run, reds
//           seen on darwin-arm64 (Q110 a), the default pool (`forks`) and
//           module runner; plain JS fixtures under the system temp dir, one
//           file pair included by two projects of one config (one with `env`,
//           one without), the variable absent from the child's own
//           environment. Not modelled: `threads` (an assumption for the addon
//           already, T2) and `viteModuleRunner: false` (vitest's worker setup
//           applies `env` before loading either runner, read in vitest
//           5.1.0's `setupBaseEnvironment`, not tested).
// Relied on by: the `nmax_real` test, registered only when `NMAX_REAL` is
//           "1" while the claim's file is collected (writer's call 3,
//           ts/src/config.ts read by ts/src/index.ts); the consumer's
//           real-tier project, `test.env: { NMAX_REAL: "1" }` beside a fast
//           project without it (docs/typescript.md); T5's child tests, which set
//           `NMAX_REAL` through `test.env`, never the shell.
// Fails if: (collection) `test.env` reaches the workers only after
//           collection (at test time) or only the main process: the test
//           registered behind the variable is listed and run nowhere;
//           (other project) the variable reaches the other project's
//           workers (a worker reused across projects, or set process-wide):
//           the test behind it is listed and run once per project, not
//           once.
// Control:  the test registered unconditionally is listed and run in both
//           projects, so both collected each file; the main process's
//           globalSetup reads the variable unset, so it isn't in the shell.
// Seen red (2026-12-08), fixture variants in scratch (not committed), each
//           in both modes and both `isolate` values: (collection) the real
//           project's `env` replaced by a setup file that sets the variable
//           in a `beforeAll`, so tests see it and collection doesn't, on
//           the `behind` length (0; 1 under `vitest run` without isolation,
//           where the first file's hook had set it in the one worker before
//           the second file was collected); the plan's red, the `behind` check read
//           from the globalSetup, which runs outside the workers, on its
//           value; (other project) `env` on both projects, on the `behind`
//           length (4 for 2). Under Bun (2026-12-08): the real project's `env`
//           removed (collection; "expected [] to have a length of 2 but got
//           +0"); `env` on both projects (other project; "… but got 4").
import { readFileSync } from "node:fs";
import { join } from "node:path";

import { describe, expect, it } from "vitest";

import { VITEST_ENTRY, listDynamic, makeProject, runJson } from "../support/child-vitest.js";

const PROBE = "NMAX_T5_PROBE";

const CONFIG = `export default { test: { globalSetup: ["./setup.js"], projects: [
  { test: { name: "fast", include: ["**/*.test.js"] } },
  { test: { name: "real", include: ["**/*.test.js"], env: { ${PROBE}: "1" } } },
] } };
`;

const SETUP = `import { writeFileSync } from "node:fs";
export default () => { writeFileSync("global-setup.txt", String(process.env.${PROBE})); };
`;

const FILE = `import { test } from "${VITEST_ENTRY}";
if (process.env.${PROBE} === "1") test("behind", () => {});
test("always", () => {});
`;

const project = (): string =>
  makeProject({ "vitest.config.js": CONFIG, "setup.js": SETUP, "a.test.js": FILE, "b.test.js": FILE });

const ISOLATION = [
  { isolate: "isolate", args: [] },
  { isolate: "no isolate, one worker", args: ["--no-isolate", "--maxWorkers=1"] },
] as const;

type ListedInProject = { readonly name: string; readonly file: string; readonly projectName?: string };

describe("test.env", () => {
  it.each(ISOLATION)("test.env must reach only its own project's workers, before collection, under vitest list ($isolate)", ({ args }) => {
    const dir = project();
    const r = listDynamic(dir, args);
    expect(r.code, r.stderr).toBe(0);
    const listed: readonly ListedInProject[] = r.listed ?? [];
    const named = (name: string): string[] =>
      listed
        .filter((t) => t.name === name)
        .map((t) => `${t.projectName} ${t.file.split("/").at(-1)}`)
        .sort();
    expect(named("always")).toStrictEqual(["fast a.test.js", "fast b.test.js", "real a.test.js", "real b.test.js"]);
    expect(named("behind")).toHaveLength(2);
    expect(named("behind")).toStrictEqual(["real a.test.js", "real b.test.js"]);
    expect(readFileSync(join(dir, "global-setup.txt"), "utf8")).toBe("undefined");
  }, 60_000);

  it.each(ISOLATION)("test.env must reach only its own project's workers, before collection, under vitest run ($isolate)", ({ args }) => {
    const dir = project();
    const r = runJson(dir, args);
    expect(r.code, r.stderr).toBe(0);
    const ran = (name: string): string[] => (r.tests ?? []).filter((t) => t.fullName === name).map((t) => t.status);
    expect(ran("always")).toStrictEqual(["passed", "passed", "passed", "passed"]);
    expect(ran("behind")).toHaveLength(2);
    expect(ran("behind")).toStrictEqual(["passed", "passed"]);
    expect(readFileSync(join(dir, "global-setup.txt"), "utf8")).toBe("undefined");
  }, 60_000);
});
