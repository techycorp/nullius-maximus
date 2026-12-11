import { defineConfig } from "vitest/config";

// nmax's own TypeScript claims, both tiers (`just real`, under
// nmax-real-guard): the real tier fetches from the network. `allowOnly:
// false`, so a stray `.only` fails the guard's listing.
export default defineConfig({
  test: {
    include: ["ts/tests/claims/**/*.test.ts"],
    env: { NMAX_REAL: "1" },
    allowOnly: false,
  },
});
