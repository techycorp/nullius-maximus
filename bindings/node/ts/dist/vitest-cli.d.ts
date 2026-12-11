import { type Entry, type Outcome } from "./listing.js";
/**
 * On SIGINT or SIGTERM: pass the signal to the vitest running and wait
 * for it to end, remove the temp directories, say so, and exit 128 + the
 * signal's number, as a shell reports a process the signal ended. A
 * second signal gets Node's default: the bin ends at once.
 */
export declare const cleanUpOnSignals: (bin: string) => void;
/** The nearest directory from `cwd` up holding a package.json: the consumer's package. */
export declare const packageRoot: (cwd: string) => Outcome<string>;
/** The vitest CLI the package at `root` installed, so the bin runs the consumer's pinned vitest. */
export declare const vitestBin: (root: string) => Outcome<string>;
export type Exit = {
    readonly code: number | null;
    readonly signal: NodeJS.Signals | null;
    readonly stderr: string;
    readonly error: string | undefined;
};
/**
 * Runs vitest's CLI `bin` under this Node in `root` with `args`, its
 * environment ours plus `extra`. Piped: its stdout is dropped and its
 * stderr returned; inherited: both shown as they come.
 */
export declare const runVitest: (bin: string, root: string, args: readonly string[], stdio: "pipe" | "inherit", extra?: Readonly<Record<string, string>>) => Promise<Exit>;
/** The last `n` lines of `text`. */
export declare const tail: (text: string, n: number) => string;
/** Calls `use` with a path named `name` in a fresh temp directory, removed after, or on a signal. */
export declare const withTempFile: <T>(name: string, use: (path: string) => Promise<T>) => Promise<T>;
/** The text at `path`, undefined when there is no file there. */
export declare const readIfThere: (path: string) => Outcome<string | undefined>;
/**
 * Why a bin refuses when vitest can't list the tests. A `.only` under
 * `allowOnly: false` also fails the listing, with no message of vitest's
 * (trusted/list-failures.claim.test.ts).
 */
export declare const LIST_FAILED = "vitest list failed (does every test file collect, with no .only under allowOnly: false?)";
/** The tests vitest lists in `root` with `args`; on a failed listing, the tail of vitest's stderr goes to ours. */
export declare const listTests: (bin: string, root: string, args: readonly string[]) => Promise<Outcome<Entry[]>>;
