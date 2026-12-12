/** The C library on Linux: glibc (`gnu`) or musl. */
export type Libc = "gnu" | "musl";
/** Where the code runs: `process.platform`, `process.arch` and, on Linux, the libc. */
export type Here = {
    readonly platform: string;
    readonly arch: string;
    readonly libc?: Libc | undefined;
};
/** A platform nmax builds for, and its files. */
export type Target = {
    /** The platform's key in the addon's name, chosen to match napi-rs's naming. */
    readonly key: string;
    /** `<platform>-<arch>`, which build.json's `platform` records. */
    readonly record: string;
    /** The shipped addon's file name in ts/native. */
    readonly addon: string;
    /** The test addon's file name in ts/native. */
    readonly testAddon: string;
    /** The library cargo builds for bindings/node, in target/remapped/release (scripts/build-addon.mjs). */
    readonly library: string;
};
export type Picked = {
    readonly ok: true;
    readonly value: Target;
} | {
    readonly ok: false;
    readonly message: string;
};
/** Every platform nmax builds for, in key order. */
export declare const TARGETS: readonly Target[];
/** The target nmax builds for `here`, or the refusal naming it. */
export declare const targetFor: (here: Here) => Picked;
/** Linux's libc from Node's diagnostic report: glibc when its header names a glibc runtime. */
export declare const libcFrom: (report: unknown) => Libc | undefined;
/** Where the code runs, with `report` asked for the libc on Linux only. */
export declare const hereFrom: (inputs: {
    readonly platform: string;
    readonly arch: string;
    readonly report: () => unknown;
}) => Here;
/** The part of `process.report` the libc read uses. */
export type Reporter = {
    excludeNetwork?: boolean;
    readonly getReport: () => unknown;
};
/**
 * `reporter`'s report, without the network section (no DNS lookups), its
 * setting restored after: the consumer's own reports keep theirs.
 */
export declare const reportWithoutNetwork: (reporter: Reporter) => unknown;
/** Where this process runs. */
export declare const hereNow: () => Here;
