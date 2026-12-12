// nmax's test addon, ts/native/nmax-test.<key>.node (src/platform.ts names
// it for this platform): the shipped addon's exports plus `sourceRealLocal`,
// built with bindings/node's `local-network` feature by
// scripts/build-addon.mjs beside the shipped one. Never committed, never in the package's files: `sourceRealLocal`
// moves GitHub raw fetches to any host, so a stand-in quote could pass.
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

import type * as Binding from "../../native/binding.js";
import { hereNow, targetFor } from "../../src/platform.js";

export type TestAddon = typeof Binding & {
  /** `sourceReal` against a local server: `http` allowed, no proxy, its own fetcher, GitHub raw files from `rawBase`. */
  readonly sourceRealLocal: (claim: Binding.SourceClaim, dir: string, rawBase: string) => Promise<Binding.SourceJudged>;
};

const picked = targetFor(hereNow());
if (!picked.ok) throw new Error(picked.message);

/** This platform's shipped addon, which addon.claim.test.ts loads. */
export const ADDON_PATH = fileURLToPath(new URL(`../../native/${picked.value.addon}`, import.meta.url));
export const TEST_ADDON_PATH = fileURLToPath(new URL(`../../native/${picked.value.testAddon}`, import.meta.url));
export const BUILD_JSON_PATH = fileURLToPath(new URL("../../native/build.json", import.meta.url));

type Build = { readonly version: unknown; readonly commit: unknown };

/** Throws when the test addon's compiled-in `field` isn't build.json's: it is left from another build. */
const refuseStale = (path: string, built: Binding.Version, recorded: Build, field: keyof Build): void => {
  if (built[field] !== recorded[field])
    throw new Error(
      `nmax's test addon ${path} has ${field} ${built[field]}, but build.json records ${String(recorded[field])}: a stale test addon; run scripts/build-addon.mjs`,
    );
};

/**
 * Loads the test addon at `path`, refusing one whose compiled-in version or
 * commit differs from the build.json at `buildJson`, as the shipped loader
 * does: scripts/build-addon.mjs builds it second, so a failed build there
 * would otherwise leave an old one.
 */
export const loadTestAddon = (path: string, buildJson: string): TestAddon => {
  const recorded = JSON.parse(readFileSync(buildJson, "utf8")) as Build;
  // A .node file loads only through require.
  const addon = createRequire(import.meta.url)(path) as TestAddon;
  const built = addon.version();
  refuseStale(path, built, recorded, "version");
  refuseStale(path, built, recorded, "commit");
  return addon;
};

export const testAddon = loadTestAddon(TEST_ADDON_PATH, BUILD_JSON_PATH);
