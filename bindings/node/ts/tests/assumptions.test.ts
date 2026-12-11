// nmax's own TypeScript assumptions (Decision 32): beliefs no test checks,
// each listed as `<name> > nmax_assumption` and counted by the gate's
// `nmax-ratchet --file ts/nmax-assumptions`.
import { assumption } from "../src/index.js";

/**
 * A consumer whose vitest config uses the `threads` pool names this in the
 * `dependsOn` of its claims' stand-ins (declared again in its own test
 * file, since a declaration registers only where it is made).
 */
export const ADDON_UNDER_THREADS = assumption("addon_loads_under_vitest_threads", {
  about: "napi-rs addon under vitest's threads pool",
  statement: "nmax's addon loads and runs in vitest's threads pool as in its forks pool",
  context:
    "napi-rs registers the module per environment, and a worker thread is one (napi 3.17.0, read 2026-12-08); not tested: " +
    "the wrong world, an addon that can't load twice in one process, isn't reachable with napi-rs (the TS plan's T2, re-review 8); " +
    "nmax's gate runs vitest 5.1.0's default forks pool on Node 26.13.0",
});
