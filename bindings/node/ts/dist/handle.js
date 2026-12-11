import { causeOf, placeOf, siteHere, thrownOf } from "./thrown.js";
/** The implicit clause of a claim declared with `statement` (the core's ID). */
const IMPLICIT = "statement";
const isObject = (value) => (typeof value === "object" && value !== null) || typeof value === "function";
export const isBranded = (run, value) => isObject(value) && run.branded.has(value);
/** `value`, branded in `run`; a primitive first wrapped in a carrier Error holding it. */
const brand = (run, value) => {
    const carried = isObject(value) ? value : Object.assign(new Error(causeOf(value)), { thrown: value });
    run.branded.add(carried);
    return carried;
};
/** A refused call's error: its cause is in the run's record already. */
const refused = (run, what) => brand(run, new Error(`nmax: ${what}: the run is errored (its cause is in the claim's report)`));
export const isThenable = (value) => {
    try {
        return isObject(value) && typeof value.then === "function";
    }
    catch {
        return false;
    }
};
/** Handles a refused thenable's rejection, so it can't add an unhandled one. */
const swallow = (thenable) => {
    try {
        thenable.then(undefined, () => undefined);
    }
    catch {
        // a `then` that throws has no rejection to handle
    }
};
const shownName = (name) => (typeof name === "string" ? name : causeOf(name));
const passed = (clause, site) => ({
    clause,
    ...(site === undefined ? {} : { site }),
    outcome: { kind: "passed" },
});
const failed = (clause, site, thrown, cause) => {
    const at = placeOf(thrown);
    return {
        clause,
        ...(site === undefined ? {} : { site }),
        outcome: { kind: "failed", cause, ...(at === undefined ? {} : { at }) },
    };
};
/** A sync assertion's result, refused when it is a thenable. */
const settled = (run, value, who, before) => {
    if (!isThenable(value))
        return value;
    swallow(value);
    run.errors.push({ kind: "cause", text: `${who} returned a promise: await the probe before ${before}` });
    throw refused(run, who);
};
/** `t.clause(name, fn)`: a throw named AssertionError fails the clause and the run goes on. */
const clause = (run, name, fn) => {
    const k = shownName(name);
    if (run.sealed)
        throw new Error(`nmax: clause ${k} asserted after its run ended`);
    const site = siteHere();
    if (typeof name !== "string" || run.named === undefined || !run.named.includes(name)) {
        run.errors.push({ kind: "undeclaredClause", claim: run.claim, clause: k });
        throw refused(run, `t.clause(${k})`);
    }
    if (run.depth > 0) {
        run.errors.push({ kind: "nestedClause", clause: k });
        return { passed: true, value: fn() };
    }
    run.depth += 1;
    let value;
    try {
        value = fn();
    }
    catch (e) {
        if (isBranded(run, e))
            throw e;
        const thrown = thrownOf(e);
        if (thrown.assertion) {
            run.events.push(failed(k, site, e, thrown.cause));
            return { passed: false };
        }
        run.errors.push({ kind: "cause", text: `clause ${k}: the assertion threw ${thrown.cause}, not an AssertionError` });
        throw brand(run, e);
    }
    finally {
        run.depth -= 1;
    }
    const result = settled(run, value, `clause ${k}'s assertion`, "the clause");
    run.events.push(passed(k, site));
    return { passed: true, value: result };
};
/** `t.asserting(fn)`: the implicit clause; a failure is recorded and passed on, ending the run. */
const asserting = (run, fn) => {
    if (run.sealed)
        throw new Error("nmax: t.asserting asserted after its run ended");
    const site = siteHere();
    const implicit = run.named === undefined;
    if (!implicit)
        run.errors.push({ kind: "unnamedAsserting" });
    let value;
    try {
        value = fn();
    }
    catch (e) {
        if (isBranded(run, e))
            throw e;
        const thrown = thrownOf(e);
        if (thrown.assertion) {
            if (implicit)
                run.events.push(failed(IMPLICIT, site, e, thrown.cause));
        }
        else {
            run.errors.push({ kind: "cause", text: `t.asserting: the assertion threw ${thrown.cause}, not an AssertionError` });
        }
        throw brand(run, e);
    }
    const result = settled(run, value, "t.asserting's assertion", "t.asserting");
    if (implicit)
        run.events.push(passed(IMPLICIT, site));
    return result;
};
/** A fresh run handle bound to `run`. */
export const handleOf = (run) => Object.freeze({
    clause: (name, fn) => clause(run, name, fn),
    asserting: (fn) => asserting(run, fn),
});
/** A fresh record for a run of `claim`'s body. */
export const liveRun = (claim) => ({
    claim: claim.id,
    named: claim.form.kind === "named" ? claim.form.clauses.map((c) => c.name) : undefined,
    events: [],
    errors: [],
    depth: 0,
    sealed: false,
    branded: new WeakSet(),
});
