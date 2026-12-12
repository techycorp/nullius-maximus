// Claim:    vitest's `default` reporter shows what a passing test writes
//           with `console.error`, also beside a custom reporter module given
//           by path (`--reporter=default --reporter=<path>`, the
//           arrangement `nmax-real-guard` runs); its `minimal` reporter,
//           the one vitest picks by default when it detects an AI agent
//           (std-env's `isAgent`, e.g. `CLAUDECODE` set), doesn't.
// Scope:    vitest 5.1.0, Node 26.13.0, darwin-arm64 (macOS 15), and
//           linux-x64 and linux-arm64 (ubuntu-24.04, glibc 2.39) on a green
//           CI run, reds seen on darwin-arm64 (Q110 a), no `silent` option; a
//           child vitest run on a plain JS fixture with the reporters named
//           on the command line, its output piped (that a TTY shows the
//           same is an assumption). The custom reporter is nmax's own guard
//           reporter (ts/dist/guard-reporter.js) with its results path set,
//           as the guard runs it. The marker is joined at run time, so the
//           fixture's source never holds it. Which reporter a run without
//           `--reporter` picks follows from vitest's `dist/chunks/
//           defaults.B1FCaFfh.js` ("reporters: [isAgent ? "minimal" :
//           "default", …]") and `MinimalReporter`'s "this.silent =
//           "passed-only"" (read 2026-12-08): a source observation, not
//           asserted here.
// Relied on by: the fast tier's note and the site note, which the generated
//           `nmax_fast` test writes with `console.error` while passing
//           (writer's call 10), and the block of runs a green `nmax_real`
//           writes the same way (Q82 a, Decision 43): seen under the default
//           reporter, alone or beside the guard's, hidden under the minimal
//           one (product.md §8).
// Fails if: the default reporter hides a passing test's console output (the
//           marker is absent from that run); a custom reporter given beside
//           it silences or replaces it (the marker absent from that run); or
//           the minimal reporter shows it (the marker present there: §8's
//           row would be wrong).
// Control:  every run passes, so the marker is a passing test's output, and
//           an absence isn't a failed run; the guard reporter's results file
//           exists, so the custom reporter ran.
// Seen red (2026-12-08): the default-reporter assertion against the
//           minimal run's output (absent); the minimal-reporter assertion
//           against the default run's (present); the beside-a-custom-reporter
//           assertion on a run with `--reporter=default` left out (the guard
//           reporter alone: absent).
import { existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { VITEST_ENTRY, makeProject, vitestWith } from "../support/child-vitest.js";

const GUARD_REPORTER = join(dirname(fileURLToPath(import.meta.url)), "../../dist/guard-reporter.js");

const PRINTS = `import { test } from "${VITEST_ENTRY}";
test("prints", () => { console.error(["nmax", "stderr", "marker"].join("-")); });
`;

/** A passing run of the fixture with `reporters`; its output, once its exit is 0 and the guard reporter (if given) wrote. */
const run = (...reporters: readonly string[]): string => {
  const dir = makeProject({ "vitest.config.js": "export default { test: { include: ['**/*.test.js'] } };\n", "a.test.js": PRINTS });
  const results = join(dir, "results.json");
  const r = vitestWith(
    dir,
    ["run", ...reporters.map((x) => `--reporter=${x}`)],
    { NMAX_GUARD_REPORT: results },
  );
  expect(r.code, r.stderr).toBe(0);
  if (reporters.includes(GUARD_REPORTER)) expect(existsSync(results)).toBe(true);
  return r.stdout + r.stderr;
};

describe("a passing test's stderr", () => {
  it("the default reporter must show a passing test's console.error output and the minimal one must not", () => {
    const shown = run("default");
    expect(shown).toContain("1 passed");
    expect(shown).toContain("nmax-stderr-marker");
    const hidden = run("minimal");
    expect(hidden).not.toContain("nmax-stderr-marker");
  }, 60_000);

  it("the default reporter must still show it beside a custom reporter given by path", () => {
    const shown = run("default", GUARD_REPORTER);
    expect(shown).toContain("nmax-stderr-marker");
    expect(shown).toContain("1 passed");
  }, 60_000);
});
