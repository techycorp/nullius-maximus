import type * as Binding from "../native/binding.js";
import type { ClaimRecord } from "./records.js";
/** What a run of a body recorded, and where it ended (its place and backtrace) when a throw ended it. */
export type BodyRun = {
    readonly events: readonly Binding.Event[];
    readonly errors: readonly Binding.Errored[];
    readonly at: string | undefined;
    readonly backtrace: string | undefined;
};
/**
 * Runs `claim`'s body on `value` with a fresh handle; resolves, once the
 * body settles, with what the run recorded. A throw or rejection that the
 * handle hasn't recorded already errors the run.
 */
export declare const runBody: (claim: ClaimRecord, value: unknown) => Promise<BodyRun>;
