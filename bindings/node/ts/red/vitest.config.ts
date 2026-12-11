// The red corpus's own project (scripts/ts-red-check.mjs runs each of its
// tests alone, from the package root, bindings/node, so places read `ts/red/<file>:…`). Both
// tiers are registered, as `--features red,real` does for red.rs.
import { dirname } from "node:path";
import { fileURLToPath } from "node:url";

import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    root: dirname(fileURLToPath(import.meta.url)),
    include: ["*.test.ts"],
    env: { NMAX_REAL: "1" },
  },
});
