import type { TestContext } from "vitest";
import { type Tier } from "./run-claim.js";
import type { Claim } from "./types.js";
/** A red claim's failure: its message is the header, the reasons and the block of runs (writer's call 10). */
export declare class NmaxRed extends Error {
    name: string;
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
export declare const tierTest: (made: Claim<unknown>, tier: Tier) => ({ signal, onTestFailed }: Pick<TestContext, "signal" | "onTestFailed">) => Promise<void>;
