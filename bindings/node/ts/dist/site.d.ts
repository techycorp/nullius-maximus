export { strippedPath } from "./paths.js";
export type FileId = {
    readonly dev: number;
    readonly ino: number;
};
/**
 * The file a declaration was made in: its path, its identity and whether it
 * is vitest's own code, or the frame that has none.
 */
export type Caller = {
    readonly kind: "file";
    readonly path: string;
    readonly id: FileId;
    readonly vitest: boolean;
} | {
    readonly kind: "none";
    readonly frame: string;
};
/** A stack frame: its file name, if any, and whether the engine marks it native. */
export type Frame = {
    readonly name: string | undefined;
    readonly native: boolean;
};
/**
 * What follows the declaring file's outermost frame, native and task-queue frames skipped: the
 * module loader, nothing, or the file that called into it (`id` when it is a file that can be
 * found; `vitest` when it is vitest's own).
 */
export type Below = {
    readonly kind: "file";
    readonly path: string;
    readonly id: FileId | undefined;
    readonly vitest: boolean;
} | {
    readonly kind: "loader";
} | {
    readonly kind: "none";
};
/** The current suite's file: being collected, collected already, or none. */
export type Suite = {
    readonly kind: "collecting";
    readonly id: FileId | undefined;
} | {
    readonly kind: "collected";
    readonly path: string;
} | {
    readonly kind: "none";
};
export type Placement = {
    readonly kind: "register";
} | {
    readonly kind: "elsewhere";
} | {
    readonly kind: "refused";
    readonly message: string;
};
/** Where a declaration registers its tests, given where it was made and what vitest is doing. */
export declare const placement: (who: string, name: string, caller: Caller, below: Below, suite: Suite, runningTest: string | undefined) => Placement;
/** Each frame's `getFileName()` and `isNative()`, innermost first: the whole stack, so its outermost frames are there. */
export declare const stackFrames: () => readonly Frame[];
/** The first frame outside nmax: the file the declaration was made in. */
export declare const callerOf: (names: readonly (string | undefined)[]) => Caller;
/** What follows `caller`'s outermost frame (`caller` is the first frame outside nmax). */
export declare const belowCaller: (frames: readonly Frame[], caller: Caller) => Below;
/** The current suite's file and whether its collection has ended. */
export declare const currentSuite: () => Suite;
/**
 * Registers a declaration's tests with `register` when it is made at the
 * top level of the test file vitest is collecting; nothing when it is
 * imported elsewhere; throws when it can't be placed.
 */
export declare const place: (who: string, name: string, register: () => void) => void;
