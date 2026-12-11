// `nmax-real-guard`'s vitest reporter, given to `vitest run` by its path:
// once the run ends, it writes each test's file, full name, project and
// state to the path the guard gives in NMAX_GUARD_REPORT. It takes no
// `outputFile`, so a consumer's can't divert it. The API is vitest's
// custom-reporter one (trusted/custom-reporter.claim.test.ts): vitest
// instantiates the default export, hence a class.
import { writeFileSync } from "node:fs";

import type { Reporter, TestModule } from "vitest/node";

import { guardReportPath } from "./config.js";
import type { TestOutcome } from "./listing.js";

const outcomes = (modules: readonly TestModule[]): TestOutcome[] =>
  modules.flatMap((m) =>
    [...m.children.allTests()].map((t) => ({ file: t.module.moduleId, fullName: t.fullName, project: t.project.name, state: t.result().state })),
  );

export default class GuardReporter implements Reporter {
  onTestRunEnd(modules: readonly TestModule[]): void {
    writeFileSync(guardReportPath(), JSON.stringify(outcomes(modules)));
  }
}
