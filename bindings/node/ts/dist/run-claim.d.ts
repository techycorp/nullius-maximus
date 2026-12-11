import type * as Binding from "../native/binding.js";
import type { Claim } from "./types.js";
export type Tier = "fast" | "real";
export type RunOptions = {
    /** Checked before each run and after each step: once aborted, no further run starts. */
    readonly signal?: AbortSignal;
    /** Called with each run's name before it starts. */
    readonly announce?: (line: string) => void;
};
/** A claim's judged runs: green, or the red text (header, failure, block). */
export type ClaimReport = {
    readonly green: boolean;
    /** The red text, when red: the header, the reasons, then the block of runs if any ran. */
    readonly message: string | undefined;
    /** The block of runs; undefined when nothing ran (an invalid neighbourhood). */
    readonly block: string | undefined;
    readonly siteNotes: readonly string[];
    readonly fastTierNotes: readonly string[];
    /** The real tier's version note (Decision 43), printed before the block; undefined in the fast tier and when there is none. */
    readonly versionNote: string | undefined;
    /** Each run as recorded and passed to `judge`. */
    readonly runs: readonly Binding.Run[];
};
/** Runs `claim`'s test in `tier` and judges it. */
export declare const runClaim: <T>(claim: Claim<T>, tier: Tier, options?: RunOptions) => Promise<ClaimReport>;
