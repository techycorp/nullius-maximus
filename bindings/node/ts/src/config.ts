// The wrapper's one config module: the environment variables nmax reads.

/**
 * Whether the real tier's `nmax_real` tests are registered (writer's call
 * 3): `NMAX_REAL` unset or "" is the fast tier only, "1" the real tier
 * too; any other value is refused, so a typo can't silently drop the real
 * tier. Read while the claims' files are collected.
 */
export const realTier = (env: Readonly<Record<string, string | undefined>> = process.env): boolean => {
  const value = env.NMAX_REAL;
  if (value === undefined || value === "") return false;
  if (value === "1") return true;
  throw new Error(`nmax: NMAX_REAL is ${JSON.stringify(value)}; it must be unset, "" (the fast tier only) or "1" (the real tier too)`);
};

/** The variable through which `nmax-real-guard` tells its reporter where to write. */
export const GUARD_REPORT = "NMAX_GUARD_REPORT";

/** The path the guard's reporter writes its records to; refused outside a guarded run. */
export const guardReportPath = (env: Readonly<Record<string, string | undefined>> = process.env): string => {
  const path = env[GUARD_REPORT];
  if (path === undefined || path === "")
    throw new Error(`nmax: the real-tier guard's reporter needs ${GUARD_REPORT}; run the real tier through nmax-real-guard`);
  return path;
};

/** This process's environment with `extra` set, for a child process. */
export const childEnvironment = (extra: Readonly<Record<string, string>>): Record<string, string | undefined> => ({ ...process.env, ...extra });
