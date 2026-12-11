// The body of the generated `nmax_fast` and `nmax_real` tests (writer's
// calls 3, 9 and 10), apart from their registration in index.ts.
import type { TestContext } from "vitest";

import { type Tier, runClaim } from "./run-claim.js";
import type { Claim } from "./types.js";

/** A red claim's failure: its message is the header, the reasons and the block of runs (writer's call 10). */
export class NmaxRed extends Error {
  override name = "NmaxRed";
}

/**
 * The generated `nmax_fast` and `nmax_real` tests: runs the claim's tier
 * with the test's `signal`; buffers each run's name and prints them on a
 * failure, the timeout included; prints a green real tier's block of runs
 * (Q82 a; a red one's is in its `NmaxRed`, and the fast tier's unreachable and
 * stand-in runs would be noise in the gate), then the fast tier's notes and
 * the site notes; throws `NmaxRed` when red. `retry: 0`, so no retry can turn a red
 * claim green. A failure before the report (a timeout) adds a hint at the
 * claim's `timeout` option: vitest's own message says to pass a timeout
 * argument, which nmax's generated test doesn't take.
 */
export const tierTest =
  (made: Claim<unknown>, tier: Tier) =>
  async ({ signal, onTestFailed }: Pick<TestContext, "signal" | "onTestFailed">): Promise<void> => {
    const announced: string[] = [];
    let reported = false;
    onTestFailed(() => {
      const hint = reported
        ? []
        : [
            `nmax: ${made.name}: the test ended before the claim's runs did; a claim that needs longer sets its \`timeout\` option (milliseconds), not a test argument`,
          ];
      const lines = [...announced, ...hint];
      if (lines.length > 0) console.error(lines.join("\n"));
    });
    const report = await runClaim(made, tier, { signal, announce: (line) => announced.push(line) });
    reported = true;
    if (report.versionNote !== undefined) console.error(report.versionNote);
    if (tier === "real" && report.green && report.block !== undefined) console.error(report.block);
    for (const note of [...report.fastTierNotes, ...report.siteNotes]) console.error(note);
    if (!report.green) throw new NmaxRed(report.message ?? `nmax: ${made.name}: red`);
  };
