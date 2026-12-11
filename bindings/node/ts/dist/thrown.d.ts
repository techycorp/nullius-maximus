/** A thrown value as a clause sees it (Q79 b), with its cause. */
export type Thrown = {
    readonly assertion: boolean;
    readonly cause: string;
};
/**
 * Q79 b: an assertion failure is a thrown non-null object whose `name` is
 * "AssertionError" (vitest's `expect`, chai, `node:assert`), from any realm.
 * Never `instanceof Error`. Anything else thrown inside a clause errors the run.
 * The cause is `<name>: <message>` for an Error or an AssertionError look-alike
 * (its message shown only when a string), `String(value)` otherwise. `name`
 * is read once, so a getter can't answer the two questions differently.
 */
export declare const thrownOf: (value: unknown) => Thrown;
/** A thrown value's cause (see `thrownOf`). */
export declare const causeOf: (value: unknown) => string;
/** Whether a thrown value is an assertion failure (see `thrownOf`). */
export declare const isAssertionError: (value: unknown) => boolean;
/** Where a thrown value was made: `<file>:<line>:<column>` of its stack's first frame outside nmax. */
export declare const placeOf: (value: unknown) => string | undefined;
/**
 * A thrown value's backtrace: its stack's frames from the top down to the
 * first of nmax's runner frames (the code that called the factory, the
 * body or the dispose), the run handle's frames skipped. Undefined when
 * no frame is left.
 */
export declare const backtraceOf: (value: unknown) => string | undefined;
/** An assertion's site: `<file>:<line>` of the first frame outside nmax that called into it. */
export declare const siteHere: () => string | undefined;
