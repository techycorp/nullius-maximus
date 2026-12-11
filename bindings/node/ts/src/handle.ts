// The run handle (writer's calls 1 and 2), bound to its claim and run:
// `t.clause` and `t.asserting` append events (clause, site, passed or failed
// with cause and place) and errors to the run's record, which the core folds
// in `judge`. Its frames are skipped in a run's backtrace (thrown.ts), so
// this file holds the handle and nothing that calls a consumer's body.
import type * as Binding from "../native/binding.js";
import type { ClaimRecord } from "./records.js";
import { causeOf, placeOf, siteHere, thrownOf } from "./thrown.js";
import type { ClauseResult } from "./types.js";

/** The implicit clause of a claim declared with `statement` (the core's ID). */
const IMPLICIT = "statement";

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

const isObject = (value: unknown): value is object =>
  (typeof value === "object" && value !== null) || typeof value === "function";

export const isBranded = (run: Live, value: unknown): boolean => isObject(value) && run.branded.has(value);

/** `value`, branded in `run`; a primitive first wrapped in a carrier Error holding it. */
const brand = (run: Live, value: unknown): object => {
  const carried = isObject(value) ? value : Object.assign(new Error(causeOf(value)), { thrown: value });
  run.branded.add(carried);
  return carried;
};

/** A refused call's error: its cause is in the run's record already. */
const refused = (run: Live, what: string): object =>
  brand(run, new Error(`nmax: ${what}: the run is errored (its cause is in the claim's report)`));

export const isThenable = (value: unknown): boolean => {
  try {
    return isObject(value) && typeof (value as { then?: unknown }).then === "function";
  } catch {
    return false;
  }
};

/** Handles a refused thenable's rejection, so it can't add an unhandled one. */
const swallow = (thenable: unknown): void => {
  try {
    (thenable as PromiseLike<unknown>).then(undefined, () => undefined);
  } catch {
    // a `then` that throws has no rejection to handle
  }
};

const shownName = (name: unknown): string => (typeof name === "string" ? name : causeOf(name));

const passed = (clause: string, site: string | undefined): Binding.Event => ({
  clause,
  ...(site === undefined ? {} : { site }),
  outcome: { kind: "passed" },
});

const failed = (clause: string, site: string | undefined, thrown: unknown, cause: string): Binding.Event => {
  const at = placeOf(thrown);
  return {
    clause,
    ...(site === undefined ? {} : { site }),
    outcome: { kind: "failed", cause, ...(at === undefined ? {} : { at }) },
  };
};

/** A sync assertion's result, refused when it is a thenable. */
const settled = <R>(run: Live, value: R, who: string, before: string): R => {
  if (!isThenable(value)) return value;
  swallow(value);
  run.errors.push({ kind: "cause", text: `${who} returned a promise: await the probe before ${before}` });
  throw refused(run, who);
};

/** `t.clause(name, fn)`: a throw named AssertionError fails the clause and the run goes on. */
const clause = <R>(run: Live, name: unknown, fn: () => R): ClauseResult<R> => {
  const k = shownName(name);
  if (run.sealed) throw new Error(`nmax: clause ${k} asserted after its run ended`);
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
  let value: R;
  try {
    value = fn();
  } catch (e) {
    if (isBranded(run, e)) throw e;
    const thrown = thrownOf(e);
    if (thrown.assertion) {
      run.events.push(failed(k, site, e, thrown.cause));
      return { passed: false };
    }
    run.errors.push({ kind: "cause", text: `clause ${k}: the assertion threw ${thrown.cause}, not an AssertionError` });
    throw brand(run, e);
  } finally {
    run.depth -= 1;
  }
  const result = settled(run, value, `clause ${k}'s assertion`, "the clause");
  run.events.push(passed(k, site));
  return { passed: true, value: result };
};

/** `t.asserting(fn)`: the implicit clause; a failure is recorded and passed on, ending the run. */
const asserting = <R>(run: Live, fn: () => R): R => {
  if (run.sealed) throw new Error("nmax: t.asserting asserted after its run ended");
  const site = siteHere();
  const implicit = run.named === undefined;
  if (!implicit) run.errors.push({ kind: "unnamedAsserting" });
  let value: R;
  try {
    value = fn();
  } catch (e) {
    if (isBranded(run, e)) throw e;
    const thrown = thrownOf(e);
    if (thrown.assertion) {
      if (implicit) run.events.push(failed(IMPLICIT, site, e, thrown.cause));
    } else {
      run.errors.push({ kind: "cause", text: `t.asserting: the assertion threw ${thrown.cause}, not an AssertionError` });
    }
    throw brand(run, e);
  }
  const result = settled(run, value, "t.asserting's assertion", "t.asserting");
  if (implicit) run.events.push(passed(IMPLICIT, site));
  return result;
};

/** A fresh run handle bound to `run`. */
export const handleOf = (run: Live) =>
  Object.freeze({
    clause: <R>(name: string, fn: () => R): ClauseResult<R> => clause(run, name, fn),
    asserting: <R>(fn: () => R): R => asserting(run, fn),
  });

/** A fresh record for a run of `claim`'s body. */
export const liveRun = (claim: ClaimRecord): Live => ({
  claim: claim.id,
  named: claim.form.kind === "named" ? claim.form.clauses.map((c) => c.name) : undefined,
  events: [],
  errors: [],
  depth: 0,
  sealed: false,
  branded: new WeakSet(),
});
