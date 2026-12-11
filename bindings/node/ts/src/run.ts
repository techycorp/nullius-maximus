// One run of a claim's body (writer's calls 1 and 2) with a fresh run
// handle (handle.ts). The record is sealed in the first reaction to the
// body's settlement: an assertion after that throws in its own continuation
// and records nothing.
import type * as Binding from "../native/binding.js";
import { handleOf, isBranded, isThenable, liveRun } from "./handle.js";
import type { ClaimRecord } from "./records.js";
import { backtraceOf, causeOf, placeOf } from "./thrown.js";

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
export const runBody = (claim: ClaimRecord, value: unknown): Promise<BodyRun> => {
  const run = liveRun(claim);
  return new Promise<BodyRun>((resolve) => {
    const end = (thrown?: { readonly value: unknown }): void => {
      if (run.sealed) return;
      run.sealed = true;
      if (thrown !== undefined && !isBranded(run, thrown.value)) run.errors.push({ kind: "threw", message: causeOf(thrown.value) });
      resolve({
        events: run.events,
        errors: run.errors,
        at: thrown === undefined ? undefined : placeOf(thrown.value),
        backtrace: thrown === undefined ? undefined : backtraceOf(thrown.value),
      });
    };
    let returned: unknown;
    try {
      returned = claim.body(value, handleOf(run));
    } catch (e) {
      end({ value: e });
      return;
    }
    if (!isThenable(returned)) {
      end();
      return;
    }
    try {
      (returned as PromiseLike<unknown>).then(
        () => end(),
        (e: unknown) => end({ value: e }),
      );
    } catch (e) {
      end({ value: e });
    }
  });
};
