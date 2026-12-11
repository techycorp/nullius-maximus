// `@techycorp/nmax`, the vitest entry (writer's call 17): the runner
// entry's declarations, with `claim` and `assumption` registering their
// tests in the file that declares them (writer's call 19).
import { dirname } from "node:path";

import { type TestContext, describe, test } from "vitest";

import { realTier } from "./config.js";
import * as declare from "./declare.js";
import { binding } from "./native.js";
import { claimRecord } from "./plain.js";
import type { Tier } from "./run-claim.js";
import { runSource, sourceRecord } from "./run-source.js";
import { place } from "./site.js";
import { NmaxRed, tierTest } from "./tier-test.js";
import type {
  Assumption,
  AssumptionOptions,
  Claim,
  ClausesBody,
  ClausesOptions,
  SourceClaim,
  SourceOptions,
  StatementBody,
  StatementOptions,
  Subject,
} from "./types.js";

export { exact, standIn, perturbation, subject } from "./declare.js";
export { NmaxRed };
export type * from "./types.js";

/** A claim with one implicit clause, `statement`; registers `<name> > nmax_fast`, and `<name> > nmax_real` under `NMAX_REAL=1`. */
export function claim<T>(subject: Subject<T>, name: string, options: StatementOptions<T>, body: StatementBody<T>): Claim<T>;
/** A claim with named clauses; registers `<name> > nmax_fast`, and `<name> > nmax_real` under `NMAX_REAL=1`. */
export function claim<T, const C extends string>(
  subject: Subject<T>,
  name: string,
  options: ClausesOptions<T, C>,
  body: ClausesBody<T, C>,
): Claim<T>;
export function claim(subject: unknown, name: unknown, options: unknown, body: unknown): unknown {
  const made = (declare.claim as (...args: unknown[]) => Claim<unknown>)(subject, name, options, body);
  const { timeout } = claimRecord(made);
  const testOptions = { retry: 0, ...(timeout === undefined ? {} : { timeout }) };
  place("nmax.claim", made.name, () => {
    const real = realTier();
    describe(made.name, () => {
      test("nmax_fast", testOptions, tierTest(made, "fast"));
      if (real) test("nmax_real", testOptions, tierTest(made, "real"));
    });
  });
  return made;
}

/**
 * The generated `nmax_assumption` test: skipped, never passed (Q61 a), with
 * the assumption's report as its skip note. vitest's default reporter
 * doesn't show a skip note, only the verbose one does, so the report also
 * goes to stderr, which the default reporter shows for a skipped test.
 */
const assumptionTest =
  ({ about, statement, context }: Assumption) =>
  ({ skip }: TestContext): void => {
    const report = binding.assumptionReport(about, statement, context);
    console.error(report);
    skip(report);
  };

/** An assumption; registers `<name> > nmax_assumption`. */
export function assumption(name: string, options: AssumptionOptions): Assumption {
  const made = declare.assumption(name, options);
  place("nmax.assumption", made.name, () => describe(made.name, () => test("nmax_assumption", assumptionTest(made))));
  return made;
}

/**
 * A source claim's generated `nmax_fast` and `nmax_real` tests (writer's
 * call 11): the own repo is asked of git in the running test file's
 * directory, the declaring file's (a tested claim of vitest's,
 * trusted/test-path). The real tier's block goes to stderr whether green
 * or red, as Rust's `eprintln!` does; a red throws `NmaxRed` with the
 * header and the failure.
 */
const sourceTest =
  (made: SourceClaim, tier: Tier) =>
  async ({ task }: Pick<TestContext, "task">): Promise<void> => {
    const report = await runSource(made, tier, { dir: dirname(task.file.filepath) });
    if (report.block !== undefined) console.error(report.block);
    if (!report.green)
      throw new NmaxRed(report.message ?? `nmax: ${made.name}: red with no red text (a bug in nmax)`);
  };

/** A source claim; registers `<name> > nmax_fast`, and `<name> > nmax_real` under `NMAX_REAL=1`. */
export function source(name: string, options: SourceOptions): SourceClaim {
  const made = declare.source(name, options);
  const { timeout } = sourceRecord(made);
  const testOptions = { retry: 0, ...(timeout === undefined ? {} : { timeout }) };
  place("nmax.source", made.name, () => {
    const real = realTier();
    describe(made.name, () => {
      test("nmax_fast", testOptions, sourceTest(made, "fast"));
      if (real) test("nmax_real", testOptions, sourceTest(made, "real"));
    });
  });
  return made;
}
