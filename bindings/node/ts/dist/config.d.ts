/**
 * Whether the real tier's `nmax_real` tests are registered (writer's call
 * 3): `NMAX_REAL` unset or "" is the fast tier only, "1" the real tier
 * too; any other value is refused, so a typo can't silently drop the real
 * tier. Read while the claims' files are collected.
 */
export declare const realTier: (env?: Readonly<Record<string, string | undefined>>) => boolean;
/** The variable through which `nmax-real-guard` tells its reporter where to write. */
export declare const GUARD_REPORT = "NMAX_GUARD_REPORT";
/** The path the guard's reporter writes its records to; refused outside a guarded run. */
export declare const guardReportPath: (env?: Readonly<Record<string, string | undefined>>) => string;
/** This process's environment with `extra` set, for a child process. */
export declare const childEnvironment: (extra: Readonly<Record<string, string>>) => Record<string, string | undefined>;
