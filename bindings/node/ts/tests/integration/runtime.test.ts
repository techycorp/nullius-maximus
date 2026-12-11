// nmax reads thrown values with `Error.isError`, which Node ships from 24
// (MDN browser-compat-data, javascript/builtins/Error.json at
// a008d7a68d9e14449c852596de8bfe2ad647e6ee: `"version_added": "24.0.0",`).
// On an older Node every cause would silently read "a thrown value that
// can't be shown", so loading nmax refuses instead. Each case loads the
// committed ts/dist in a child Node, with `Error.isError` deleted or kept.
import { spawnSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { describe, expect, it } from "vitest";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../../..");

const ENTRIES = ["ts/dist/runner.js", "ts/dist/index.js"];

/** Imports `entry` in a child Node, first deleting `Error.isError` when `absent`; prints "loaded" or the refusal. */
const load = (entry: string, absent: boolean): string => {
  const script = [
    absent ? "delete Error.isError;" : "",
    `try { await import(${JSON.stringify(pathToFileURL(join(ROOT, entry)).href)}); console.log("loaded"); }`,
    "catch (e) { console.log(String(e)); }",
  ].join("\n");
  const r = spawnSync(process.execPath, ["--input-type=module", "-e", script], { encoding: "utf8" });
  expect(r.status).toBe(0);
  return r.stdout.trim();
};

describe("the Node runtime", () => {
  it.each(ENTRIES)("loading %s must refuse when Error.isError is absent, naming Node 24", (entry) => {
    expect(load(entry, true)).toBe(
      `Error: nmax needs Node 24 or later: it reads thrown values with Error.isError, which this Node (${process.version}) lacks`,
    );
  });

  it.each(ENTRIES)("loading %s must succeed when Error.isError is present", (entry) => {
    expect(load(entry, false)).toBe("loaded");
  });
});
