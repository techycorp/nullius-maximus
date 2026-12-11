import { defineConfig, mergeConfig } from "vitest/config";

import { BUN_EXCLUDED, notExcluded } from "./ts/tests/support/bun-exclusions.js";
import base from "./vitest.config.js";

// The whole suite under Bun (T11): `bun --bun vitest run --config
// vitest.bun.config.ts`. The tests ts/tests/support/bun-exclusions.ts names
// are skipped, each with its reason; its reporter fails the run unless the
// skips are exactly those (and the assumptions). A `-t` on the command line
// replaces this pattern, so the excluded tests then run and the reporter
// leaves its check out, saying so. NMAX_TEST_RUNTIME names the
// runtime this config expects (toolchain.test.ts).
export default mergeConfig(
  base,
  defineConfig({
    test: {
      env: { NMAX_TEST_RUNTIME: "bun" },
      testNamePattern: notExcluded(BUN_EXCLUDED),
      reporters: ["default", "./ts/tests/support/bun-exclusions-reporter.ts"],
    },
  }),
);
