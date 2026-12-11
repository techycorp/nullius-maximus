import { handleOf, isBranded, isThenable, liveRun } from "./handle.js";
import { backtraceOf, causeOf, placeOf } from "./thrown.js";
/**
 * Runs `claim`'s body on `value` with a fresh handle; resolves, once the
 * body settles, with what the run recorded. A throw or rejection that the
 * handle hasn't recorded already errors the run.
 */
export const runBody = (claim, value) => {
    const run = liveRun(claim);
    return new Promise((resolve) => {
        const end = (thrown) => {
            if (run.sealed)
                return;
            run.sealed = true;
            if (thrown !== undefined && !isBranded(run, thrown.value))
                run.errors.push({ kind: "threw", message: causeOf(thrown.value) });
            resolve({
                events: run.events,
                errors: run.errors,
                at: thrown === undefined ? undefined : placeOf(thrown.value),
                backtrace: thrown === undefined ? undefined : backtraceOf(thrown.value),
            });
        };
        let returned;
        try {
            returned = claim.body(value, handleOf(run));
        }
        catch (e) {
            end({ value: e });
            return;
        }
        if (!isThenable(returned)) {
            end();
            return;
        }
        try {
            returned.then(() => end(), (e) => end({ value: e }));
        }
        catch (e) {
            end({ value: e });
        }
    });
};
