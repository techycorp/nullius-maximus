// Claim:    Node, and Bun under `bun --bun vitest`, load the release build of bindings/node, copied to a
//           `.node` file, as a module whose exports are exactly its twenty-two
//           `#[napi]` functions and an object per string enum (`DeclKind`,
//           `Outcome`, `Tier`, which binding.d.ts declares as type-only
//           unions).
// Scope:    Node 26.13.0, and Bun 1.4.4 in the Bun suite
//           (vitest.bun.config.ts), vitest 5.1.0's default `forks` pool;
//           napi 3.17.0, napi-derive 3.8.0, napi-build 2.7.0; the addon
//           scripts/build-addon.mjs builds; darwin-arm64 (macOS 15), and
//           linux-x64 and linux-arm64 (ubuntu-24.04, glibc 2.39), the load
//           and exports reds seen under Node and Bun on each (Linux in CI run
//           48912661476, 2026-12-12), the `local-network` red on
//           darwin-arm64 only.
// Relied on by: ts/src/native.ts (every call into the core goes through it).
// Fails if: the library isn't a loadable N-API module: Node's load throws
//           (a shared library that registers no module), and the load
//           assertion shows Node's message; or an export is missing or extra
//           (seen red with `table_of_runs`'s `#[napi]` removed: the list
//           lacked tableOfRuns, under Node and Bun, on each OS above);
//           in particular, a shipped addon built with bindings/node's
//           `local-network` feature exports `sourceRealLocal` (seen red
//           2026-12-08 on darwin-arm64: the test addon copied over the
//           shipped one; the list had sourceRealLocal extra).
// Control:  a positive claim. Seen red (2026-12-08): the same test loading a
//           copy of a non-addon dylib (a proc-macro crate's) renamed `.node`
//           failed on the load assertion with "Module did not self-register".
//           Under Bun (2026-12-08), the same copy failed on the load
//           assertion with "TypeError: symbol 'napi_register_module_v1' not
//           found in native module. Is this a Node API (napi) module?". On
//           Linux, in CI run 48912661476, the same with napi-derive's
//           proc-macro `.so` renamed `.node`: Node's "Module did not
//           self-register" too, and Bun's "symbol 'napi_register_module_v1'
//           not found".
import { describe, expect, it } from "vitest";

import { loadAddon } from "../../src/native.js";
import { ADDON_PATH } from "../support/test-addon.js";

describe("the addon", () => {
  it("the addon must load under Node and Bun as a module exporting exactly its #[napi] functions and string enums", () => {
    let loaded: unknown;
    let thrown: unknown;
    try {
      loaded = loadAddon(ADDON_PATH);
    } catch (e) {
      thrown = e;
    }
    expect(thrown === undefined ? "loaded" : String(thrown)).toBe("loaded");
    const exports = Object.entries(loaded as object).map(([name, value]) => [name, typeof value]);
    expect(exports.sort()).toStrictEqual([
      ["DeclKind", "object"],
      ["Outcome", "object"],
      ["Tier", "object"],
      ["announce", "function"],
      ["assumptionReport", "function"],
      ["checkAssumption", "function"],
      ["checkClaim", "function"],
      ["checkPerturbation", "function"],
      ["checkSource", "function"],
      ["checkStandIn", "function"],
      ["checkSubject", "function"],
      ["judge", "function"],
      ["judgeReal", "function"],
      ["plan", "function"],
      ["ratchetCount", "function"],
      ["ratchetJudge", "function"],
      ["realSkip", "function"],
      ["redText", "function"],
      ["sourceFast", "function"],
      ["sourceReal", "function"],
      ["tableOfRuns", "function"],
      ["validate", "function"],
      ["validateModel", "function"],
      ["verdictTable", "function"],
      ["version", "function"],
    ]);
  });
});
