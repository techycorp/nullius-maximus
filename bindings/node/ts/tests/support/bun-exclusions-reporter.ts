// The Bun suite's check on its exclusions (bun-exclusions.ts): once the run
// ends, each exclusion's file must exist, each excluded name in a file the
// run ran must have skipped exactly one test there (a run of other files
// alone checks none), and every skipped test must be excluded or an
// assumption (`> nmax_assumption`, which skips by design). Otherwise it
// prints why and sets the exit code to 1, so an exclusion can't go stale and
// the name pattern can't skip anything else. Only under the config's own name
// pattern: `-t` replaces it, so it skips by design and is left unchecked.
// vitest instantiates the default export (trusted/custom-reporter), hence a class.
import { existsSync } from "node:fs";
import { relative } from "node:path";

import type { Reporter, TestModule, Vitest } from "vitest/node";

import { BUN_EXCLUDED, type Exclusion, notExcluded } from "./bun-exclusions.js";

type Skipped = { readonly file: string; readonly name: string };

const skippedOf = (modules: readonly TestModule[], root: string): Skipped[] =>
  modules.flatMap((m) =>
    [...m.children.allTests()]
      .filter((t) => t.result().state === "skipped")
      .map((t) => ({ file: relative(root, t.module.moduleId), name: t.fullName })),
  );

const same = (a: Skipped, b: Skipped): boolean => a.file === b.file && a.name === b.name;

/** What is wrong with the run's skips against the exclusions, one line each; empty when nothing is. */
export const exclusionProblems = (
  excluded: readonly Exclusion[],
  ran: readonly string[],
  skipped: readonly Skipped[],
  fileExists: (file: string) => boolean,
): string[] => [
  ...excluded.filter((e) => !fileExists(e.file)).map((e) => `excluded, but its file doesn't exist: ${e.file}`),
  ...excluded
    .filter((e) => ran.includes(e.file) && skipped.filter((s) => same(s, e)).length !== 1)
    .map((e) => `excluded but not skipped exactly once: ${e.file} > ${e.name}`),
  ...skipped
    .filter((s) => !s.name.endsWith(" > nmax_assumption") && !excluded.some((e) => same(s, e)))
    .map((s) => `skipped but not excluded: ${s.file} > ${s.name}`),
];

/** Whether the run's name pattern is the config's own, the one the exclusions make. */
export const checksExclusions = (pattern: RegExp | string | undefined, excluded: readonly Exclusion[]): boolean =>
  pattern instanceof RegExp && pattern.source === notExcluded(excluded).source;

export default class BunExclusionsReporter implements Reporter {
  private pattern: RegExp | undefined;

  onInit(vitest: Vitest): void {
    this.pattern = vitest.config.testNamePattern;
  }

  onTestRunEnd(modules: readonly TestModule[]): void {
    if (!checksExclusions(this.pattern, BUN_EXCLUDED)) {
      process.stderr.write(`bun suite: a -t name pattern replaced the exclusions' own; they weren't checked\n`);
      return;
    }
    const ran = modules.map((m) => relative(process.cwd(), m.moduleId));
    const problems = exclusionProblems(BUN_EXCLUDED, ran, skippedOf(modules, process.cwd()), existsSync);
    if (problems.length === 0) {
      process.stderr.write(`bun suite: ${BUN_EXCLUDED.length} tests excluded by name (ts/tests/support/bun-exclusions.ts)\n`);
      return;
    }
    process.stderr.write(`bun suite: the exclusions don't hold:\n${problems.map((p) => `  ${p}`).join("\n")}\n`);
    process.exitCode = 1;
  }
}
