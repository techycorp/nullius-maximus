import type * as Binding from "../native/binding.js";
import { type Libc } from "./platform.js";
export type { Binding };
/** What the loader reads; parameters so the fast suite can inject them. */
export type LoadInputs = {
    readonly platform: string;
    readonly arch: string;
    /** Linux's libc; the production loader passes none yet, so Linux is refused (plan F2, H11). */
    readonly libc?: Libc | undefined;
    readonly nativeDir: string;
    readonly packageJson: string;
    readonly load: (path: string) => typeof Binding;
};
/** The darwin-arm64 addon, which addon.claim.test.ts loads; that claim's scope is darwin-arm64. */
export declare const ADDON_PATH: string;
/** Loads the addon at `path`, with no checks. */
export declare function loadAddon(path: string): typeof Binding;
/**
 * Loads the shipped addon, refusing a build for another platform, a platform
 * nmax doesn't build for, or a mismatched build. A missing or unreadable
 * build.json skips the record check, and is refused after the platform's.
 */
export declare function loadNative(inputs: LoadInputs): typeof Binding;
export declare const binding: typeof Binding;
