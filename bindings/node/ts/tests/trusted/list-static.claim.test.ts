// Claim:    `vitest list` parses test files statically unless given
//           `--no-staticParse`: without it, it lists a test registered behind
//           an unset `NMAX_REAL` check, and fails with "No test suite found
//           in file" on a test file whose tests are registered by a helper
//           module; with it, it leaves out the test behind the unset check
//           and lists the helper-registered tests.
// Scope:    vitest 5.1.0, Node 26.13.0, darwin-arm64 (macOS 15), and
//           linux-x64 and linux-arm64 (ubuntu-24.04, glibc 2.39) on a green
//           CI run, reds seen on darwin-arm64 (Q110 a); plain JS fixtures
//           under the system temp dir; `NMAX_REAL` removed from the child's
//           environment. A helper defined in the test file itself is listed
//           statically too, under its parameter's name (seen 2026-12-08, not
//           asserted): only a helper module is claimed.
// Relied on by: every `vitest list` nmax runs or tells consumers to run
//           passes `--no-staticParse` (writer's call 16): T3's and T5's
//           registration tests, T6's ratchet and the real-tier guard. nmax's
//           tests are registered by its own module, so a static listing
//           would fail or miscount.
// Fails if: `list` collects by running the files by default: the static run
//           leaves out `real_only` and lists `helped > nmax_fast`; or
//           `--no-staticParse` is ignored: the dynamic run lists `real_only`
//           and fails on the helper file.
// Control:  each mode's listing succeeds where it should (the static run on
//           the project without the helper file, the dynamic run on both).
// Seen red (2026-12-08), each assertion run against the other mode: the
//           static listing's `real_only` against the dynamic run's; the
//           static failure against the dynamic run's exit code (0); the
//           dynamic listing without `real_only`, and with `helped >
//           nmax_fast`, against the static run's.
import { describe, expect, it } from "vitest";

import { VITEST_ENTRY, byFile, listDynamic, makeProject, vitest } from "../support/child-vitest.js";

const GUARDED = `import { test } from "${VITEST_ENTRY}";
if (process.env.NMAX_REAL === "1") test("real_only", () => {});
test("always", () => {});
`;

const HELPER = `import { describe, test } from "${VITEST_ENTRY}";
export const register = (name) => describe(name, () => test("nmax_fast", () => {}));
`;

const CONFIG = `export default { test: { include: ["**/*.test.js"] } };\n`;

/** `vitest list` without `--no-staticParse`, the listing on stdout. */
const listStatic = (dir: string): { code: number | null; stderr: string; names: string[] | undefined } => {
  const r = vitest(dir, ["list", "--json"]);
  let names: string[] | undefined;
  try {
    names = (JSON.parse(r.stdout) as { name: string }[]).map((t) => t.name).sort();
  } catch {
    names = undefined;
  }
  return { code: r.code, stderr: r.stderr, names };
};

describe("vitest list", () => {
  it("vitest list must parse statically by default and collect by running the files with --no-staticParse", () => {
    const guarded = makeProject({ "vitest.config.js": CONFIG, "f1.test.js": GUARDED });
    const s = listStatic(guarded);
    expect(s.code, s.stderr).toBe(0);
    expect(s.names).toStrictEqual(["always", "real_only"]);

    const both = makeProject({
      "vitest.config.js": CONFIG,
      "f1.test.js": GUARDED,
      "lib.js": HELPER,
      "f2.test.js": `import { register } from "./lib.js";\nregister("helped");\n`,
    });
    const failed = listStatic(both);
    expect(failed.code).not.toBe(0);
    expect(failed.stderr).toMatch(/No test suite found in file \S*\/f2\.test\.js/);

    const d = listDynamic(both);
    expect(d.code, d.stderr).toBe(0);
    expect(byFile(d.listed ?? [])).toStrictEqual({ "f1.test.js": ["always"], "f2.test.js": ["helped > nmax_fast"] });
  }, 60_000);
});
