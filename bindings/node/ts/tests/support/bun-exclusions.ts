// The tests the Bun suite (vitest.bun.config.ts) leaves out, by file and
// full name, each with its reason; product.md §8's Bun rows record them.
// The config skips exactly these through `testNamePattern`, and
// bun-exclusions-reporter.ts fails the run unless each matched exactly one
// test in its file and nothing else was skipped but an assumption.

export type Exclusion = { readonly file: string; readonly name: string; readonly reason: string };

// None today: every test runs under Bun. Kept for one that can't, with its reason.
export const BUN_EXCLUDED: readonly Exclusion[] = [];

const escaped = (s: string): string => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/** A `testNamePattern` matching every full test name except the excluded ones. */
export const notExcluded = (excluded: readonly Exclusion[]): RegExp =>
  new RegExp(`^(?!(?:${excluded.map((e) => escaped(e.name)).join("|")})$)`);
