// `scope`, `version` and `dependsOn` in what the runner reports (Decision
// 37), the counterpart of crates/nmax/tests/depends_on.rs, through
// `runClaim` in process: the header under the statement or clauses, and
// each stand-in's dependencies under its runs, in both tiers. An
// assumption is shown as what it is, never as evidence.
import { describe, expect, it } from "vitest";

import { type Assumption, type Claim, assumption, claim, standIn, runClaim, subject } from "../../src/runner.js";

type Geo = { readonly answer: (q: string) => string };

const toy = (nowhere: string): Geo => ({ answer: () => nowhere });

const GEO = subject<Geo>({
  about: "geo",
  real: () => toy("ZERO_RESULTS"),
  unreachable: () => ({
    answer: () => {
      throw new Error("connection refused");
    },
  }),
});

const QUOTA = assumption("quota", {
  about: "geo",
  statement: "quota exhaustion returns OVER_QUERY_LIMIT",
  context: "seen in the toy's logs, toy API v3",
});
const RETRY = assumption("retry", {
  about: "geo",
  statement: "a 429 carries Retry-After in seconds",
  context: "the toy's notes",
});
const CACHE = assumption("cache", {
  about: "geo",
  statement: "the geocoder caches nothing between calls",
  context: "observed across two calls, 2026-11",
});

const FAITHFUL = standIn(GEO, "faithful", () => toy("ZERO_RESULTS"), { dependsOn: [CACHE] });
const ALWAYS_OK = standIn(GEO, "always_ok", () => toy("OK"), { dependsOn: [RETRY, CACHE] });
const SAME = standIn(GEO, "same", () => toy("ZERO_RESULTS"));

const SCOPE = "a toy geocoder in this process: no network";

const zeroResults = (g: Geo, t: { asserting: (fn: () => void) => void }): void =>
  t.asserting(() => expect(g.answer("nowhere")).toBe("ZERO_RESULTS"));

const WITH_FAITHFUL = claim(
  GEO,
  "with_faithful",
  { statement: "an impossible address returns ZERO_RESULTS", scope: SCOPE, version: "any", control: "none", faithful: [FAITHFUL], failsIf: [ALWAYS_OK] },
  zeroResults,
);
const NO_FAITHFUL = claim(
  GEO,
  "no_faithful",
  { statement: "an impossible address returns ZERO_RESULTS", scope: SCOPE, version: "any", control: "none", faithful: [], failsIf: [ALWAYS_OK] },
  zeroResults,
);

/** A red claim (its wrong world passes), so its report carries the header. */
const redWith = (dependsOn: readonly Assumption[], version: string): Claim<Geo> =>
  claim(
    GEO,
    "red",
    { statement: "an impossible address returns ZERO_RESULTS", scope: SCOPE, version, dependsOn, control: "none", faithful: [FAITHFUL], failsIf: [SAME] },
    zeroResults,
  );

/** Each assumption shown as "depends on assumption <id>: <statement>", and no word of evidence. */
const wording = (report: string, assumptions: readonly Assumption[]): void => {
  for (const a of assumptions) expect(report).toContain(`depends on assumption ${a.name}: ${a.statement}`);
  expect(assumptions.length).toBeGreaterThan(0);
  expect(report).not.toMatch(/verified by|proven by/);
};

/** The dependency lines right under the run line starting with `run` in `block`. */
const dependencies = (block: string | undefined, run: string): string[] => {
  if (block === undefined) throw new Error("no block: nothing ran");
  const lines = block.split("\n");
  const at = lines.findIndex((l) => l.startsWith(`  ${run}`));
  if (at < 0) throw new Error(`no run ${JSON.stringify(run)} in:\n${block}`);
  const under = lines.slice(at + 1);
  const end = under.findIndex((l) => !l.startsWith("    depends on assumption "));
  return (end < 0 ? under : under.slice(0, end)).map((l) => l.trimStart());
};

describe("the header", () => {
  it("a red claim's report must put scope, version and each dependency under the statement", async () => {
    const report = await runClaim(redWith([QUOTA, RETRY], ">=1.2, <2"), "fast");
    expect(report.green).toBe(false);
    expect(report.message).toMatch(
      new RegExp(
        `^${[
          "an impossible address returns ZERO_RESULTS",
          `  scope: ${SCOPE}`,
          "  version: >=1.2, <2",
          "  depends on assumption quota: quota exhaustion returns OVER_QUERY_LIMIT",
          "  depends on assumption retry: a 429 carries Retry-After in seconds",
          "the claim's evidence doesn't hold:",
        ]
          .join("\n")
          .replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}\n`,
      ),
    );
    wording(report.message ?? "", [QUOTA, RETRY]);
  });

  it("a red claim with no dependency must have scope and version only", async () => {
    const report = await runClaim(redWith([], "any"), "fast");
    expect(report.message).toMatch(/^an impossible address returns ZERO_RESULTS\n {2}scope: a toy geocoder in this process: no network\n {2}version: any\nthe claim's evidence/);
  });
});

describe("a stand-in's dependencies", () => {
  it.each([
    { c: WITH_FAITHFUL, tier: "fast", run: "faithful stand-in faithful: a pass", want: [CACHE] },
    { c: WITH_FAITHFUL, tier: "fast", run: "wrong-world stand-in always_ok: ", want: [RETRY, CACHE] },
    { c: WITH_FAITHFUL, tier: "fast", run: "unreachable stand-in of geo: ", want: [] },
    { c: WITH_FAITHFUL, tier: "real", run: "the real system: a pass", want: [] },
    { c: NO_FAITHFUL, tier: "fast", run: "wrong-world stand-in always_ok: ", want: [RETRY, CACHE] },
    { c: NO_FAITHFUL, tier: "real", run: "the real system: a pass", want: [] },
    { c: NO_FAITHFUL, tier: "real", run: "wrong-world stand-in always_ok in the claim's process: ", want: [RETRY, CACHE] },
  ] as const)("$c.name's $tier block must list $want.length dependencies under '$run'", async ({ c, tier, run, want }) => {
    const report = await runClaim(c, tier);
    expect(report.green, report.message).toBe(true);
    expect(dependencies(report.block, run)).toStrictEqual(want.map((a) => `depends on assumption ${a.name}: ${a.statement}`));
  });

  it("each block naming a stand-in's dependencies must word them as assumptions, not evidence", async () => {
    const reports = await Promise.all([runClaim(WITH_FAITHFUL, "fast"), runClaim(NO_FAITHFUL, "real")]);
    for (const r of reports) wording(r.block ?? "", [RETRY, CACHE]);
    expect(reports).toHaveLength(2);
  });
});
