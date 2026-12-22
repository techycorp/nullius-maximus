import { defineConfig } from "vitest/config";

// The gate runs vitest's default pool, `forks`; the addon under `threads`
// is an assumption (the archive's ts-wrapper plan, T2). This is the
// Node suite; vitest.bun.config.ts runs the same tests under Bun.
// NMAX_TEST_RUNTIME names the runtime this config expects (toolchain.test.ts).
// `allowOnly: false`, so a stray `.only` fails the run locally too, not only
// in CI.
export default defineConfig({
  test: {
    include: ["ts/tests/**/*.test.ts"],
    sequence: { shuffle: true },
    env: { NMAX_TEST_RUNTIME: "node" },
    allowOnly: false,
  },
});
