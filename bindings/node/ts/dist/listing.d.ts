/** A fallible step's outcome. */
export type Outcome<T> = {
    readonly ok: true;
    readonly value: T;
} | {
    readonly ok: false;
    readonly message: string;
};
/** One entry of `vitest list --json`'s listing. */
export type Entry = {
    readonly name: string;
    readonly file: string;
    readonly projectName?: string;
};
/** One test's outcome as nmax's guard reporter records it (ts/src/guard-reporter.ts). */
export type TestOutcome = {
    readonly file: string;
    readonly fullName: string;
    readonly project: string;
    readonly state: string;
};
/** A bin's arguments: the count file, if given, and vitest's own. */
export type Args = {
    readonly file: string | undefined;
    readonly vitest: readonly string[];
};
/** `f` on the value, or the refusal as it is. */
export declare const andThen: <A, B>(r: Outcome<A>, f: (value: A) => Outcome<B>) => Outcome<B>;
/** `andThen` for steps that may be async. */
export declare const andThenAsync: <A, B>(r: Outcome<A> | Promise<Outcome<A>>, f: (value: A) => Outcome<B> | Promise<Outcome<B>>) => Promise<Outcome<B>>;
/** `vitest list --json=<path>`'s file: a list of entries, each with its name and file. */
export declare const readListing: (text: string) => Outcome<Entry[]>;
/**
 * One name per test: a test file included by several projects is listed
 * once per project, and counts once (keyed by file and name), while the
 * same name in two files is two tests.
 */
export declare const uniqueNames: (entries: readonly Entry[]) => string[];
/** A real-tier test the listing names: its project ("" with none), file and name. */
export type RealTest = {
    readonly project: string;
    readonly file: string;
    readonly name: string;
};
/**
 * The listed `<claim> > nmax_real` tests, once each by project, file and
 * name: the same test under two projects is two runs, each of which must
 * happen.
 */
export declare const realTests: (entries: readonly Entry[]) => RealTest[];
/** The guard reporter's file: one record per test. */
export declare const readResults: (text: string) => Outcome<TestOutcome[]>;
/**
 * The real tier's verdict on its run: every listed real-tier test must
 * have passed or failed in its own project, so a skipped one can't hide
 * behind another that ran; the count is of distinct tests by file and
 * name, a test run in two projects once.
 */
export declare const judgeRealRun: (listed: readonly RealTest[], results: readonly TestOutcome[]) => Outcome<number>;
/** Whether vitest's arguments ask for a shard. */
export declare const shardGiven: (args: readonly string[]) => boolean;
/**
 * `[--file F] [--] [vitest args]`, `--file` only where `file` is true: the
 * bin's own leading options, then vitest's, from the first argument that
 * isn't the bin's own; a `--` there is dropped. The `--` is optional because
 * bun drops one that directly follows the script (`bun guard.js -- --project
 * real` gives the guard `--project real`).
 */
export declare const parseArgs: (argv: readonly string[], file: boolean) => Outcome<Args>;
