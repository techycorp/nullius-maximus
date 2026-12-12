#!/usr/bin/env node
// Usage: node scripts/npm-assemble.mjs <out-package.json>
//
// Writes the main package's package.json for the release's node-pack (P2's
// plan, 2.3): bindings/node/package.json with an optional dependency on each
// platform package, @techycorp/nmax-<key>, at exactly the main package's
// version. npm installs the one whose os, cpu and libc match. The committed
// package.json carries none: a dependency on an unpublished version breaks
// `bun install --frozen-lockfile`. The keys come from ts/src/platform.ts's
// TARGETS, through the committed ts/dist (ts-fresh-check keeps it current).
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { TARGETS } from "../bindings/node/ts/dist/platform.js";

const out = process.argv[2];
if (out === undefined) {
  console.error("usage: node scripts/npm-assemble.mjs <out-package.json>");
  process.exit(2);
}
const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const main = JSON.parse(readFileSync(join(root, "bindings", "node", "package.json"), "utf8"));
const optionalDependencies = Object.fromEntries(TARGETS.map((target) => [`@techycorp/nmax-${target.key}`, main.version]));
writeFileSync(out, `${JSON.stringify({ ...main, optionalDependencies }, null, 2)}\n`);
