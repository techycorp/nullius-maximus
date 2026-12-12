import type * as Binding from "../native/binding.js";
import { type Libc } from "./platform.js";
export type { Binding };
/** What the loader reads; parameters so the fast suite can inject them. */
export type LoadInputs = {
    readonly platform: string;
    readonly arch: string;
    /** Linux's libc; none refuses Linux. */
    readonly libc?: Libc | undefined;
    /** The repo's own build, used when its build.json exists. */
    readonly nativeDir: string;
    readonly packageJson: string;
    /** The directory of the installed package `name`; undefined when it isn't installed. */
    readonly resolvePlatform: (name: string) => string | undefined;
    readonly load: (path: string) => typeof Binding;
};
/**
 * The installed package `name`'s directory, by `resolve`; undefined when it
 * isn't installed. Any other resolution error is thrown, not taken for absence.
 */
export declare const resolveInstalledWith: (resolve: (id: string) => string) => (name: string) => string | undefined;
/** The installed package `name`'s directory, by Node's resolution from this file. */
export declare const resolveInstalled: (name: string) => string | undefined;
/** Loads the addon at `path`, with no checks. */
export declare function loadAddon(path: string): typeof Binding;
/**
 * Loads the addon, refusing a build for another platform, a platform nmax
 * doesn't build for, or a mismatched build. A missing or unreadable dev
 * build.json skips the record check, and the platform's is checked first.
 */
export declare function loadNative(inputs: LoadInputs): typeof Binding;
export declare const binding: typeof Binding;
