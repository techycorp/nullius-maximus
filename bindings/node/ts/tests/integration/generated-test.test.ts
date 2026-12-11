// The generated `nmax_fast` test (writer's calls 9 and 10), through child
// vitest runs on fixture projects importing nmax's committed ts/dist: a red
// claim stays red under a config-wide `retry`, its message is the header,
// the reasons and the block; a passing claim's notes reach stderr; a
// failure prints the run names, and a timeout stops further runs.
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

import { describe, expect, it } from "vitest";

import { NMAX, VITEST_ENTRY, makeProject, runJson, statusOf, vitest } from "../support/child-vitest.js";
import { onRuntime } from "../support/runtime.js";

const CONFIG = (extra = ""): string => `export default { test: { include: ["**/*.test.js"]${extra} } };\n`;

const PRELUDE = `import { expect } from "${VITEST_ENTRY}";
import { appendFileSync } from "node:fs";
import { claim, standIn, perturbation, subject } from "${NMAX}";
const log = (s) => appendFileSync("log.txt", s + "\\n");
const toy = (answer) => ({ answer: () => answer });
const GEO = subject({ about: "toy:geo", real: () => toy("OK"), unreachable: () => toy("DOWN") });
const faithful = standIn(GEO, "faithful_geo", () => toy("OK"));
const COMMON = { scope: "a toy in this process", version: "any", control: "none", faithful: [faithful] };
`;

/** A wrong world that passes on its first use (the claim red) and fails after (green). */
const FLIPS = `${PRELUDE}
let made = 0;
const flips = standIn(GEO, "flips", () => { made += 1; return toy(made === 1 ? "OK" : "ZERO"); });
claim(GEO, "flipping", { ...COMMON, statement: "a known address returns OK", failsIf: [flips] }, (g, t) => {
  t.asserting(() => expect(g.answer()).toBe("OK"));
});
`;

const NOTES = `${PRELUDE}
const zero = standIn(GEO, "always_zero", () => toy("ZERO"));
const nope = perturbation(GEO, "answers_nope", () => toy("NOPE"));
claim(GEO, "noted", {
  ...COMMON,
  clauses: { KNOWN: "a known address returns OK", OTHER: "checked only in the real tier" },
  failsIf: { KNOWN: [zero], OTHER: [nope] },
}, (g, t) => {
  const a = g.answer();
  t.clause("KNOWN", () => expect(a).toBe("OK"));
  t.clause("KNOWN", () => expect(typeof a).toBe("string"));
  t.clause("OTHER", () => expect(a).not.toBe("NOPE"));
});
`;

/** The wrong world's run hangs past the timeout and then settles while a later test keeps the worker alive. */
const HANGS = `${PRELUDE}
import { test } from "${VITEST_ENTRY}";
const slow = standIn(GEO, "hangs", () => toy("HANG"));
claim(GEO, "hanging", { ...COMMON, statement: "a known address returns OK", failsIf: [slow] }, async (g, t) => {
  log("ran " + g.answer());
  if (g.answer() === "HANG") await new Promise((r) => setTimeout(r, 1_000));
  t.asserting(() => expect(g.answer()).toBe("OK"));
});
test("keeps the worker alive", { timeout: 5_000 }, () => new Promise((r) => setTimeout(r, 1_500)));
`;

/** HANGS with the claim's own `timeout` option and vitest's default test timeout. */
const HANGS_OPTION = HANGS.replace(
  `{ ...COMMON, statement: "a known address returns OK", failsIf: [slow] }`,
  `{ ...COMMON, statement: "a known address returns OK", failsIf: [slow], timeout: 300 }`,
);

const TIMEOUT_HINT = "nmax: hanging: the test ended before the claim's runs did; a claim that needs longer sets its `timeout` option (milliseconds), not a test argument";

describe("the generated nmax_fast test", () => {
  it("a red claim must stay red under a config-wide retry, its message the header, the reasons and the block", () => {
    const dir = makeProject({ "vitest.config.js": CONFIG(", retry: 2"), "a.test.js": FLIPS });
    const r = runJson(dir);
    expect(statusOf(r.tests, "flipping nmax_fast"), r.stderr).toBe("failed");
    const message = r.tests?.find((t) => t.fullName === "flipping nmax_fast")?.failureMessages[0] ?? "";
    expect(message).toMatch(/^NmaxRed: a known address returns OK\n {2}scope: a toy in this process\n {2}version: any\n/);
    expect(message).toContain(
      [
        "the claim's evidence doesn't hold:",
        "  wrong-world stand-in flips: needs an assertion failure, got a pass",
        "nmax: flipping: runs",
        "  faithful stand-in faithful_geo: a pass",
        "  wrong-world stand-in flips: a pass",
        // Under Bun the callback `() => expect(…).toBe("OK")` tail-calls the matcher, so the
        // failure's first frame outside nmax is t.asserting's call (trusted/tail-calls.claim.test.ts).
        `  unreachable stand-in of toy:geo: an assertion failure at a.test.js:13:${onRuntime({ node: 40, bun: 14 })}`,
        "    AssertionError: expected 'DOWN' to be 'OK' // Object.is equality",
      ].join("\n"),
    );
  }, 60_000);

  it("a red claim's failure must print the run names, and a passing claim's notes must reach stderr", () => {
    const red = vitest(makeProject({ "vitest.config.js": CONFIG(), "a.test.js": FLIPS }), ["run", "--reporter=default"]);
    expect(red.code).toBe(1);
    expect(red.stdout + red.stderr).toContain(
      ["nmax: flipping: faithful stand-in faithful_geo", "nmax: flipping: wrong-world stand-in flips", "nmax: flipping: unreachable stand-in of toy:geo"].join("\n"),
    );
    expect(red.stdout + red.stderr).not.toContain("the test ended before the claim's runs did");

    const green = vitest(makeProject({ "vitest.config.js": CONFIG(), "a.test.js": NOTES }), ["run", "--reporter=default"]);
    expect(green.code, green.stdout + green.stderr).toBe(0);
    const out = green.stdout + green.stderr;
    expect(out).toContain("nmax: noted: clause OTHER: wrong world only in the real tier");
    expect(out).toContain("nmax: noted: clause KNOWN: the assertion at a.test.js:19 failed in no wrong world of this tier");
    expect(out).not.toContain("nmax: noted: faithful stand-in faithful_geo");
  }, 60_000);

  it("a timed-out claim must start no further run and print the run names with the run in progress", () => {
    const dir = makeProject({ "vitest.config.js": CONFIG(", testTimeout: 500"), "a.test.js": HANGS });
    const r = vitest(dir, ["run", "--reporter=default"]);
    expect(r.code).toBe(1);
    const out = r.stdout + r.stderr;
    expect(out).toContain("Test timed out in 500ms");
    expect(out).toContain("nmax: hanging: faithful stand-in faithful_geo\nnmax: hanging: wrong-world stand-in hangs\n");
    expect(out).toContain(`nmax: hanging: wrong-world stand-in hangs\n${TIMEOUT_HINT}\n`);
    expect(out).not.toContain("nmax: hanging: unreachable stand-in of toy:geo");
    expect(existsSync(join(dir, "log.txt"))).toBe(true);
    expect(readFileSync(join(dir, "log.txt"), "utf8")).toBe("ran OK\nran HANG\n");
  }, 60_000);

  it("a claim's timeout option must be its generated test's timeout", () => {
    expect(HANGS_OPTION).not.toBe(HANGS);
    const r = vitest(makeProject({ "vitest.config.js": CONFIG(), "a.test.js": HANGS_OPTION }), ["run", "--reporter=default"]);
    const out = r.stdout + r.stderr;
    expect(out).toContain("Test timed out in 300ms");
    expect(r.code).toBe(1);
  }, 60_000);

  it("under vitest's minimal reporter a red claim's run names and a timed-out claim's names and hint must show", () => {
    const red = vitest(makeProject({ "vitest.config.js": CONFIG(), "a.test.js": FLIPS }), ["run", "--reporter=minimal"]);
    expect(red.code).toBe(1);
    expect(red.stdout + red.stderr).toContain("nmax: flipping: faithful stand-in faithful_geo\nnmax: flipping: wrong-world stand-in flips");
    const hung = vitest(makeProject({ "vitest.config.js": CONFIG(", testTimeout: 500"), "a.test.js": HANGS }), ["run", "--reporter=minimal"]);
    expect(hung.code).toBe(1);
    expect(hung.stdout + hung.stderr).toContain(`nmax: hanging: wrong-world stand-in hangs\n${TIMEOUT_HINT}\n`);
  }, 60_000);
});
