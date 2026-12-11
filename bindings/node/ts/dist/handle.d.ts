import type * as Binding from "../native/binding.js";
import type { ClaimRecord } from "./records.js";
import type { ClauseResult } from "./types.js";
/** A run's record while its body runs. */
export type Live = {
    readonly claim: string;
    /** The declared clauses' names; undefined for the implicit clause. */
    readonly named: readonly string[] | undefined;
    readonly events: Binding.Event[];
    readonly errors: Binding.Errored[];
    depth: number;
    sealed: boolean;
    /**
     * The values this run has already recorded and passed on (writer's call
     * 2): one reaching the runner again is not recorded twice, so a body that
     * catches and rethrows `t.asserting`'s failure ends as that failure. Per
     * run: the same object thrown in another run is that run's own error.
     */
    readonly branded: WeakSet<object>;
};
export declare const isBranded: (run: Live, value: unknown) => boolean;
export declare const isThenable: (value: unknown) => boolean;
/** A fresh run handle bound to `run`. */
export declare const handleOf: (run: Live) => Readonly<{
    clause: <R>(name: string, fn: () => R) => ClauseResult<R>;
    asserting: <R>(fn: () => R) => R;
}>;
/** A fresh record for a run of `claim`'s body. */
export declare const liveRun: (claim: ClaimRecord) => Live;
